//! Local TCP-only SOCKS5 endpoint for Telegram Desktop. The listener and all
//! client tasks share the lifetime of the standalone Zapret 2 session.
use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::OnceLock;
use std::time::Duration;

use ipnet::IpNet;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::{JoinHandle, JoinSet};
use tokio::time::timeout;

use crate::dpi_bypass::TELEGRAM_PROXY_PORT;

// https://core.telegram.org/resources/cidr.txt
// This single list serves both the SOCKS ACL and the winws2 profile.
pub(super) const NETWORKS: &str = concat!(
    "91.108.56.0/22,91.108.4.0/22,91.108.8.0/22,91.108.16.0/22,91.108.12.0/22,",
    "149.154.160.0/20,91.105.192.0/23,91.108.20.0/22,185.76.151.0/24,",
    "2001:b28:f23d::/48,2001:b28:f23f::/48,2001:67c:4e8::/48,2001:b28:f23c::/48,2a0a:f280::/32"
);
pub(super) const PORTS: &str = "80,443,5222";

fn allowed(addr: SocketAddr) -> bool {
    static NETS: OnceLock<Vec<IpNet>> = OnceLock::new();
    matches!(addr.port(), 80 | 443 | 5222)
        && NETS
            .get_or_init(|| NETWORKS.split(',').map(|s| s.parse().unwrap()).collect())
            .iter()
            .any(|net| net.contains(&addr.ip()))
}

pub(crate) struct TelegramProxy(JoinHandle<()>);

impl TelegramProxy {
    pub(super) async fn start() -> Result<Self, String> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, TELEGRAM_PROXY_PORT))
            .await
            .map_err(|_| "TELEGRAM_BIND_FAILED".to_owned())?;
        Ok(Self::serve(listener))
    }

    fn serve(listener: TcpListener) -> Self {
        Self(tokio::spawn(async move {
            let mut clients = JoinSet::new();
            loop {
                tokio::select! {
                    _ = clients.join_next(), if !clients.is_empty() => {}
                    result = listener.accept() => {
                        let Ok((mut client, _)) = result else { break };
                        if clients.len() >= 128 { continue; }
                        clients.spawn(async move {
                            let _ = relay(&mut client).await;
                        });
                    }
                }
            }
        }))
    }

    pub(crate) fn running(&self) -> bool {
        !self.0.is_finished()
    }
}

impl Drop for TelegramProxy {
    fn drop(&mut self) {
        // Dropping the accept task also drops the JoinSet, aborting all relays.
        self.0.abort();
    }
}

async fn destination(client: &mut TcpStream) -> io::Result<Result<SocketAddr, u8>> {
    let mut greeting = [0; 2];
    client.read_exact(&mut greeting).await?;
    if greeting[0] != 5 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut methods = [0; 255];
    let methods = &mut methods[..greeting[1] as usize];
    client.read_exact(methods).await?;
    if !methods.contains(&0) {
        client.write_all(&[5, 255]).await?;
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    client.write_all(&[5, 0]).await?;
    let mut header = [0; 4];
    client.read_exact(&mut header).await?;
    // Consume the whole request before responding. Closing with unread bytes
    // on Windows can reset the socket before the client sees the refusal.
    let mut host = [0; 255];
    let ip = match header[3] {
        1 => Some(IpAddr::from(client.read_u32().await?.to_be_bytes())),
        4 => Some(IpAddr::from(client.read_u128().await?.to_be_bytes())),
        3 => {
            let len = client.read_u8().await? as usize;
            client.read_exact(&mut host[..len]).await?;
            // Some SOCKS clients send numeric addresses as domain names.
            let name = std::str::from_utf8(&host[..len]).unwrap_or("");
            if name.eq_ignore_ascii_case("web.telegram.org") {
                None
            } else if let Ok(ip) = name.parse::<IpAddr>() {
                Some(ip)
            } else {
                client.read_u16().await?;
                return Ok(Err(2));
            }
        }
        _ => return Ok(Err(8)),
    };
    let port = client.read_u16().await?;
    if header[..3] != [5, 1, 0] {
        return Ok(Err(7));
    }
    let Some(ip) = ip else {
        // Connect to the checked address, never re-resolve the hostname.
        return Ok(tokio::net::lookup_host(("web.telegram.org", port))
            .await?
            .find(|a| allowed(*a))
            .ok_or(2));
    };
    let addr = SocketAddr::new(ip, port);
    Ok(allowed(addr).then_some(addr).ok_or(2))
}

async fn relay(client: &mut TcpStream) -> io::Result<()> {
    let upstream = timeout(Duration::from_secs(10), async {
        let result = match destination(client).await? {
            Ok(addr) => TcpStream::connect(addr).await.map_err(|_| 5),
            Err(code) => Err(code),
        };
        let code = result.as_ref().err().copied().unwrap_or(0);
        client.write_all(&[5, code, 0, 1, 0, 0, 0, 0, 0, 0]).await?;
        Ok::<_, io::Error>(result)
    })
    .await??;
    if let Ok(mut upstream) = upstream {
        tokio::io::copy_bidirectional(client, &mut upstream).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_telegram_endpoints() {
        for addr in [
            "149.154.167.220:443",
            "[2001:b28:f23d::1]:80",
            "91.108.4.1:5222",
        ] {
            assert!(allowed(addr.parse().unwrap()));
        }
        for addr in [
            "127.0.0.1:443",
            "[::1]:443",
            "149.154.167.220:25",
            "8.8.8.8:443",
            "149.154.176.1:443",
        ] {
            assert!(!allowed(addr.parse().unwrap()));
        }
    }

    #[tokio::test]
    async fn rejects_other_networks_udp_and_untrusted_names_then_stops_clients() {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await.unwrap();
        let addr = listener.local_addr().unwrap();
        let proxy = TelegramProxy::serve(listener);
        for (request, code) in [
            (&[5, 1, 0, 1, 127, 0, 0, 1, 1, 187][..], 2),
            (&[5, 3, 0, 1, 149, 154, 167, 220, 1, 187], 7),
            (&[5, 1, 0, 3, 3, b'a', b'.', b'b', 1, 187], 2),
        ] {
            let mut stream = TcpStream::connect(addr).await.unwrap();
            stream.write_all(&[5, 1, 0]).await.unwrap();
            assert_eq!(stream.read_u16().await.unwrap(), 0x0500);
            stream.write_all(request).await.unwrap();
            let mut reply = [0; 10];
            stream.read_exact(&mut reply).await.unwrap();
            assert_eq!(reply[..2], [5, code]);
        }
        let mut stream = TcpStream::connect(addr).await.unwrap();
        stream.write_all(&[5, 1, 0]).await.unwrap();
        assert_eq!(stream.read_u16().await.unwrap(), 0x0500);
        drop(proxy);
        assert!(timeout(Duration::from_secs(2), stream.read_u8())
            .await
            .unwrap()
            .is_err());
        assert!(TcpStream::connect(addr).await.is_err());
    }
}
