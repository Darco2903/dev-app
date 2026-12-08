use crate::{cloudflare::cloudflare::Cloudflare, tunnel::runner::TunnelRunner};
use tokio::sync::Mutex;

pub struct AppState {
    pub cloudflare: Mutex<Option<Cloudflare>>,
    pub tunnel: TunnelRunner,
}

impl AppState {
    pub fn new(tunnel: TunnelRunner) -> Self {
        AppState {
            cloudflare: Mutex::new(None),
            tunnel,
        }
    }
}
