//! Small, bounded UDP samples, independent from the regular HTTP latency cache.
use std::{
    net::SocketAddr,
    time::{Duration, Instant},
};
use tokio::net::UdpSocket;

const N: usize = 10;
const COOKIE: [u8; 4] = [0x21, 0x12, 0xa4, 0x42];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sample {
    pub rtt: Vec<Option<u32>>,
}
impl Sample {
    pub fn median(&self) -> Option<u32> {
        let mut v = self.rtt.iter().copied().flatten().collect::<Vec<_>>();
        v.sort_unstable();
        let n = v.len();
        if n == 0 {
            return None;
        }
        Some(((u64::from(v[n / 2]) + u64::from(v[(n - 1) / 2])) / 2) as u32)
    }
    pub fn jitter(&self) -> Option<u32> {
        let mut it = self.rtt.iter().flatten().copied();
        let mut last = it.next()?;
        let mut sum = 0u64;
        let mut n = 0;
        for v in it {
            sum += u64::from(last.abs_diff(v));
            last = v;
            n += 1;
        }
        sum.checked_div(n).map(|v| v as u32)
    }
    pub fn loss(&self) -> u32 {
        if self.rtt.is_empty() {
            return 100;
        }
        (self.rtt.iter().filter(|v| v.is_none()).count() * 100 / self.rtt.len()) as u32
    }
    pub fn score(&self) -> Option<u32> {
        if self.loss() > 30 || self.rtt.len() < N {
            return None;
        }
        Some(
            self.median()?
                .saturating_add(self.jitter()?.saturating_mul(2))
                .saturating_add(self.loss() * 5),
        )
    }
}

// RFC 8489 Binding requests. Ignore returned addresses, unrelated transactions,
// error responses and late packets. No traffic is sent to arbitrary game ports.
fn request() -> [u8; 20] {
    let mut b = [0; 20];
    b[1] = 1;
    b[4..8].copy_from_slice(&COOKIE);
    b[8..].copy_from_slice(&uuid::Uuid::new_v4().as_bytes()[..12]);
    b
}
fn reply(b: &[u8]) -> Option<&[u8]> {
    if b.len() < 20
        || b[..2] != [1, 1]
        || b[4..8] != COOKIE
        || b.len() != 20 + usize::from(u16::from_be_bytes([b[2], b[3]]))
        || b.len() % 4 != 0
    {
        return None;
    }
    Some(&b[8..20])
}
pub(crate) async fn target() -> Result<SocketAddr, String> {
    let lookup = tokio::net::lookup_host(("stun.cloudflare.com", 3478));
    let mut ips = tokio::time::timeout(Duration::from_secs(3), lookup)
        .await
        .ok()
        .and_then(Result::ok)
        .ok_or("STUN DNS unavailable")?;
    ips.find(|a| match a.ip() {
        std::net::IpAddr::V4(ip) => {
            !(ip.is_private()
                || ip.is_loopback()
                || ip.is_unspecified()
                || ip.is_link_local()
                || ip.is_multicast()
                || ip.is_broadcast())
        }
        _ => false,
    })
    .ok_or_else(|| "STUN DNS unavailable".into())
}
/// One lightweight STUN exchange on the current system route. A missing reply
/// is distinct from an unavailable resolver or local socket.
pub async fn live_probe() -> Result<Option<u32>, String> {
    let addr = target().await?;
    let socket = UdpSocket::bind("0.0.0.0:0")
        .await
        .map_err(|e| e.to_string())?;
    socket.connect(addr).await.map_err(|e| e.to_string())?;
    let msg = request();
    let mut buffer = [0; 1500];
    let start = Instant::now();
    socket.send(&msg).await.map_err(|e| e.to_string())?;
    let result = tokio::time::timeout(Duration::from_secs(1), async {
        loop {
            let n = socket.recv(&mut buffer).await.map_err(|e| e.to_string())?;
            if reply(&buffer[..n]) == Some(&msg[8..]) {
                return Ok(Some(start.elapsed().as_millis().max(1) as u32));
            }
        }
    })
    .await;
    result.unwrap_or(Ok(None))
}

pub(crate) async fn sample(addr: SocketAddr) -> std::io::Result<Sample> {
    let s = UdpSocket::bind("0.0.0.0:0").await?;
    s.connect(addr).await?;
    let mut buf = [0; 1500];
    // Warm up the VPN transport before measuring jitter.
    s.send(&request()).await?;
    let _ = tokio::time::timeout(Duration::from_millis(900), s.recv(&mut buf)).await;
    let mut sent = Vec::with_capacity(N);
    let mut rtt = vec![None; N];
    let mut tick = tokio::time::interval(Duration::from_millis(125));
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    let end = tokio::time::sleep(Duration::from_millis(2250));
    tokio::pin!(end);
    loop {
        tokio::select! {
            _=&mut end=>break,
            _=tick.tick(), if sent.len()<N=>{
                let packet=request();
                sent.push((packet,Instant::now()));
                s.send(&packet).await?;
            }
            n=s.recv(&mut buf)=>{
                if let Some(id)=reply(&buf[..n?]){
                    if let Some((i,(_,start)))=sent.iter().enumerate().find(|(_, (msg,_))| &msg[8..]==id){
                        let ms=start.elapsed().as_millis();
                        if ms<=1000 {rtt[i].get_or_insert(ms.max(1) as u32);}
                        if rtt.iter().all(Option::is_some){break}
                    }
                }
            }
        }
    }
    Ok(Sample { rtt })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stable_routes_win() {
        let stable = Sample {
            rtt: vec![Some(40); 10],
        };
        let jitter = Sample {
            rtt: [Some(5), Some(36)].repeat(5),
        };
        let mut loss = Sample {
            rtt: vec![Some(15); 10],
        };
        loss.rtt[6] = None;
        assert!(stable.score() < jitter.score());
        assert!(stable.score() < loss.score());
        assert_eq!(loss.loss(), 10);
        loss.rtt[..4].fill(None);
        assert!(loss.score().is_none());
    }
    #[tokio::test]
    async fn rejects_late_foreign_and_duplicate_replies() {
        let s = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let a = s.local_addr().unwrap();
        tokio::spawn(async move {
            let mut msg = [0; 20];
            for i in 0..=N {
                let (_, peer) = s.recv_from(&mut msg).await.unwrap();
                assert!(reply(&msg).is_none());
                msg[0] = 1;
                if i == 3 {
                    msg[12] ^= 1;
                }
                if i == 4 {
                    continue;
                }
                s.send_to(&msg, peer).await.unwrap();
                s.send_to(&msg, peer).await.unwrap();
            }
        });
        let result = sample(a).await.unwrap();
        assert_eq!(result.loss(), 20);
        assert!(result.rtt[2].is_none() && result.rtt[3].is_none());
    }
}
