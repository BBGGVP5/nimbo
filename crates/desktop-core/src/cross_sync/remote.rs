//! Short, opt-in access for a single already paired phone. Never persist a grant.
use super::{lock_inner, CrossSyncManager, ManagerInner, PairedDevice};
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq)]
pub enum RemoteCommand {
    Connect(String),
    Disconnect,
}

#[derive(Deserialize)]
struct Request {
    request_id: String,
    #[serde(default)]
    ticket: Option<String>,
    #[serde(default)]
    server: Option<usize>,
    #[serde(default)]
    command: Option<String>,
}

#[derive(Serialize)]
struct Reply {
    state: &'static str,
    request_id: String,
    ticket: Option<String>,
    remaining: u64,
    connected: bool,
    busy: bool,
    current: Option<usize>,
    servers: Vec<String>,
}

#[derive(Clone, Default, PartialEq)]
pub struct RemoteStatus {
    pub connected: bool,
    pub busy: bool,
    pub current: Option<String>,
    pub servers: Vec<(String, String)>,
}

pub(super) struct Grant {
    device: String,
    deadline: Instant,
    updated: Instant,
    status: RemoteStatus,
    ticket: Option<(String, Instant)>,
    pending: Option<(RemoteCommand, Instant)>,
}
impl Grant {
    pub(super) fn matches(&self, id: &str) -> bool {
        self.device == id
    }
    fn new(device: String, now: Instant) -> Self {
        Self {
            device,
            deadline: now + Duration::from_secs(900),
            updated: now,
            status: RemoteStatus {
                busy: true,
                ..Default::default()
            },
            ticket: None,
            pending: None,
        }
    }
    fn exchange(&mut self, req: Request, now: Instant) -> Result<Reply, String> {
        let mut state = "remote";
        if let Some(cmd) = req.command {
            let Some((token, issued)) = &self.ticket else {
                return Err("refresh".into());
            };
            if self.pending.is_some()
                || self.status.busy
                || req.ticket.as_ref() != Some(token)
                || now.duration_since(*issued) > Duration::from_secs(20)
            {
                return Err("refresh".into());
            }
            let op = match cmd.as_str() {
                "connect" => RemoteCommand::Connect(
                    self.status
                        .servers
                        .get(req.server.ok_or("no server")?)
                        .ok_or("no server")?
                        .0
                        .clone(),
                ),
                "disconnect" if self.status.connected => RemoteCommand::Disconnect,
                _ => return Err("unsupported".into()),
            };
            self.pending = Some((op, now));
            state = "queued";
        }
        let busy = self.status.busy || self.pending.is_some();
        let ticket = (!busy).then(|| Uuid::new_v4().to_string());
        self.ticket = ticket.clone().map(|t| (t, now));
        Ok(Reply {
            state,
            request_id: req.request_id,
            ticket,
            remaining: self.deadline.saturating_duration_since(now).as_secs(),
            connected: self.status.connected,
            busy,
            current: self
                .status
                .current
                .as_ref()
                .and_then(|id| self.status.servers.iter().position(|s| &s.0 == id)),
            servers: self
                .status
                .servers
                .iter()
                .map(|(_, label)| label.clone())
                .collect(),
        })
    }
}

pub(super) fn exchange(
    inner: &mut ManagerInner,
    device: &PairedDevice,
    data: &[u8],
) -> Result<Vec<u8>, String> {
    let now = Instant::now();
    let req: Request = serde_json::from_slice(data).map_err(|_| "invalid request")?;
    if Uuid::parse_str(&req.request_id).is_err() {
        return Err("invalid request".into());
    }
    let grant = inner.remote.as_mut().filter(|g| {
        g.device == device.device_id
            && now < g.deadline
            && now.duration_since(g.updated) < Duration::from_secs(5)
    });
    let reply = match grant {
        Some(g) => g.exchange(req, now)?,
        None => Reply {
            state: "locked",
            request_id: req.request_id,
            ticket: None,
            remaining: 0,
            connected: false,
            busy: false,
            current: None,
            servers: vec![],
        },
    };
    serde_json::to_vec(&reply).map_err(|e| e.to_string())
}

impl CrossSyncManager {
    pub fn set_remote(&self, device: Option<String>) {
        lock_inner(&self.inner).remote = device.map(|id| Grant::new(id, Instant::now()));
    }
    pub fn remote_active(&self) -> Option<(String, u64)> {
        let mut inner = lock_inner(&self.inner);
        let g = inner.remote.as_ref()?;
        let left = g
            .deadline
            .saturating_duration_since(Instant::now())
            .as_secs();
        if left == 0 {
            inner.remote = None;
            return None;
        }
        Some((g.device.clone(), left))
    }
    pub fn remote_tick(&self, status: RemoteStatus) -> Option<RemoteCommand> {
        let now = Instant::now();
        let mut inner = lock_inner(&self.inner);
        let g = inner.remote.as_mut()?;
        if now >= g.deadline {
            inner.remote = None;
            return None;
        }
        let changed = g.status != status;
        g.updated = now;
        if changed {
            g.ticket = None;
            g.status = status
        }
        let (cmd, t) = g.pending.take()?;
        if changed || g.status.busy || now.duration_since(t) > Duration::from_secs(3) {
            return None;
        }
        g.status.busy = true;
        Some(cmd)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn request(ticket: Option<String>) -> Request {
        Request {
            request_id: Uuid::new_v4().to_string(),
            command: ticket.as_ref().map(|_| "connect".into()),
            ticket,
            server: Some(0),
        }
    }
    #[test]
    fn one_shot_and_expiry() {
        let now = Instant::now();
        let mut g = Grant::new("phone".into(), now);
        g.status.busy = false;
        g.status.servers.push(("secret-id".into(), "PL".into()));
        let status = g.exchange(request(None), now).unwrap();
        assert!(!serde_json::to_string(&status)
            .unwrap()
            .contains("secret-id"));
        assert!(g
            .exchange(
                request(status.ticket.clone()),
                now + Duration::from_secs(21)
            )
            .is_err());
        let ticket = g.exchange(request(None), now).unwrap().ticket;
        assert!(g.exchange(request(ticket.clone()), now).unwrap().busy);
        assert!(g.exchange(request(ticket), now).is_err());
        assert_eq!(
            g.pending.unwrap().0,
            RemoteCommand::Connect("secret-id".into())
        );
    }
    #[test]
    fn revoke_drops_pending_requests() {
        let m = CrossSyncManager::default();
        m.set_remote(Some("phone".into()));
        assert!(m.remote_active().is_some());
        m.set_remote(None);
        assert!(m.remote_active().is_none());
        assert!(m.remote_tick(RemoteStatus::default()).is_none());
    }
}
