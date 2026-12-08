use crate::cloudflare::cloudflare::Cloudflare;
use tokio::sync::Mutex;

pub struct AppState {
    pub cloudflare: Mutex<Option<Cloudflare>>,
}

impl AppState {
    pub fn new() -> Self {
        AppState {
            cloudflare: Mutex::new(None),
        }
    }
}
