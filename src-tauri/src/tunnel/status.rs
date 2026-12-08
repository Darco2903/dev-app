use serde::Serialize;
use ts_rs::TS;

/// State of the cloudflared process started by the app.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(tag = "state", rename_all = "snake_case")]
#[ts(export)]
pub enum ProcessState {
    Stopped,
    Starting,
    Running,
    Stopping,
    NotFound,
    Error { message: String },
}

/// State of the tunnel itself, as reported by cloudflared's `/ready` endpoint.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(tag = "state", rename_all = "snake_case")]
#[ts(export)]
pub enum TunnelState {
    None,
    Connecting,
    Connected { connections: u32 },
    Disconnected,
}

#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct TunnelStatus {
    pub process: ProcessState,
    pub tunnel: TunnelState,
    /// cloudflared's latest error while the tunnel isn't connected (e.g. a wrong token makes it
    /// retry forever instead of exiting). Cleared once connected or when the process ends.
    pub last_error: Option<String>,
}

/// Result of one call to cloudflared's `/ready` endpoint.
#[derive(Clone, Debug, PartialEq)]
pub enum ReadyCheck {
    Ready(u32),
    NotReady,
    Unreachable,
}

/// `code` is `None` when the endpoint didn't answer at all.
pub fn parse_ready(code: Option<u16>, body: &str) -> ReadyCheck {
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Body {
        ready_connections: u32,
    }

    match code {
        None => ReadyCheck::Unreachable,
        Some(200) => match serde_json::from_str::<Body>(body) {
            Ok(b) if b.ready_connections > 0 => ReadyCheck::Ready(b.ready_connections),
            _ => ReadyCheck::NotReady,
        },
        Some(_) => ReadyCheck::NotReady,
    }
}

pub fn next_tunnel_state(prev: &TunnelState, check: &ReadyCheck) -> TunnelState {
    match check {
        ReadyCheck::Ready(n) => TunnelState::Connected { connections: *n },
        ReadyCheck::NotReady | ReadyCheck::Unreachable => match prev {
            TunnelState::Connected { .. } | TunnelState::Disconnected => TunnelState::Disconnected,
            TunnelState::None | TunnelState::Connecting => TunnelState::Connecting,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ready_with_connections() {
        let body = r#"{"status":200,"readyConnections":4,"connectorId":"x"}"#;
        assert_eq!(parse_ready(Some(200), body), ReadyCheck::Ready(4));
    }

    #[test]
    fn not_ready_on_503() {
        let body = r#"{"status":503,"readyConnections":0}"#;
        assert_eq!(parse_ready(Some(503), body), ReadyCheck::NotReady);
    }

    #[test]
    fn not_ready_on_unparsable_body() {
        assert_eq!(parse_ready(Some(200), "garbage"), ReadyCheck::NotReady);
    }

    #[test]
    fn unreachable_without_answer() {
        assert_eq!(parse_ready(None, ""), ReadyCheck::Unreachable);
    }

    #[test]
    fn tunnel_transitions() {
        use TunnelState::*;
        let connected = |n| Connected { connections: n };
        assert_eq!(next_tunnel_state(&None, &ReadyCheck::NotReady), Connecting);
        assert_eq!(next_tunnel_state(&Connecting, &ReadyCheck::Ready(2)), connected(2));
        assert_eq!(next_tunnel_state(&connected(4), &ReadyCheck::NotReady), Disconnected);
        assert_eq!(next_tunnel_state(&connected(4), &ReadyCheck::Unreachable), Disconnected);
        assert_eq!(next_tunnel_state(&Disconnected, &ReadyCheck::Ready(4)), connected(4));
        assert_eq!(next_tunnel_state(&Connecting, &ReadyCheck::Unreachable), Connecting);
    }

    #[test]
    fn serializes_with_state_tag() {
        let error = ProcessState::Error { message: "x".into() };
        assert_eq!(serde_json::to_string(&error).unwrap(), r#"{"state":"error","message":"x"}"#);
        let connected = TunnelState::Connected { connections: 4 };
        assert_eq!(
            serde_json::to_string(&connected).unwrap(),
            r#"{"state":"connected","connections":4}"#
        );
    }
}
