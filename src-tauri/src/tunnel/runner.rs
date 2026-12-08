use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;

use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};
use tokio::process::Command;
use tokio::sync::{oneshot, watch, Mutex};

use super::locate::find_cloudflared;
use super::logs::error_message;
use super::status::{next_tunnel_state, parse_ready, ProcessState, TunnelState, TunnelStatus};

const POLL_INTERVAL: Duration = Duration::from_secs(3);
const FIRST_POLL_DELAY: Duration = Duration::from_secs(1);
const POLL_TIMEOUT: Duration = Duration::from_secs(2);
const STOP_TIMEOUT: Duration = Duration::from_secs(10);
const KILL_TIMEOUT: Duration = Duration::from_secs(5);

type OnChange = Arc<dyn Fn(TunnelStatus) + Send + Sync>;
type LastError = Arc<std::sync::Mutex<Option<String>>>;

struct Inner {
    status: TunnelStatus,
    /// Bumped on every start, so tasks from a previous run stop touching the state.
    generation: u64,
    pid: Option<u32>,
    kill: Option<oneshot::Sender<()>>,
    exited: Option<watch::Receiver<bool>>,
}

/// Owns the cloudflared process started by the app and tracks its status.
#[derive(Clone)]
pub struct TunnelRunner {
    inner: Arc<Mutex<Inner>>,
    on_change: OnChange,
}

impl TunnelRunner {
    pub fn new(on_change: impl Fn(TunnelStatus) + Send + Sync + 'static) -> Self {
        TunnelRunner {
            inner: Arc::new(Mutex::new(Inner {
                status: TunnelStatus {
                    process: ProcessState::Stopped,
                    tunnel: TunnelState::None,
                    last_error: None,
                },
                generation: 0,
                pid: None,
                kill: None,
                exited: None,
            })),
            on_change: Arc::new(on_change),
        }
    }

    pub async fn start(&self, token: String, cloudflared_path: Option<String>) -> Result<(), String> {
        let token = token.trim().to_string();
        if token.is_empty() {
            return Err("Tunnel token is empty".to_string());
        }

        let mut inner = self.inner.lock().await;
        if matches!(
            inner.status.process,
            ProcessState::Starting | ProcessState::Running | ProcessState::Stopping
        ) {
            return Err("cloudflared is already running".to_string());
        }

        let Some(exe) = find_cloudflared(cloudflared_path.as_deref()) else {
            self.set(&mut inner, ProcessState::NotFound, TunnelState::None);
            return Ok(());
        };

        let port = match free_port() {
            Ok(port) => port,
            Err(e) => {
                let message = format!("No free port for cloudflared metrics: {e}");
                self.set(&mut inner, ProcessState::Error { message }, TunnelState::None);
                return Ok(());
            }
        };

        let mut command = Command::new(&exe);
        command
            .args(["tunnel", "--no-autoupdate", "--output", "json", "--grace-period", "5s", "--metrics"])
            .arg(format!("127.0.0.1:{port}"))
            .arg("run")
            .env("TUNNEL_TOKEN", &token)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        #[cfg(windows)]
        command.creation_flags(0x08000000); // CREATE_NO_WINDOW

        let mut child = match command.spawn() {
            Ok(child) => child,
            Err(e) => {
                let message = format!("Failed to start cloudflared: {e}");
                self.set(&mut inner, ProcessState::Error { message }, TunnelState::None);
                return Ok(());
            }
        };

        inner.generation += 1;
        let generation = inner.generation;
        let (kill_tx, mut kill_rx) = oneshot::channel();
        let (exited_tx, exited_rx) = watch::channel(false);
        inner.pid = child.id();
        inner.kill = Some(kill_tx);
        inner.exited = Some(exited_rx);
        self.set(&mut inner, ProcessState::Starting, TunnelState::Connecting);

        let last_error: LastError = Arc::default();
        let readers = [
            child
                .stdout
                .take()
                .map(|out| tokio::spawn(read_errors(out, last_error.clone(), self.clone(), generation))),
            child
                .stderr
                .take()
                .map(|err| tokio::spawn(read_errors(err, last_error.clone(), self.clone(), generation))),
        ];

        let runner = self.clone();
        tokio::spawn(async move {
            let status = tokio::select! {
                status = child.wait() => status,
                Ok(()) = &mut kill_rx => {
                    let _ = child.start_kill();
                    child.wait().await
                }
            };
            // Let the readers pick up the last lines cloudflared printed.
            let _ = tokio::time::timeout(Duration::from_secs(1), async {
                for reader in readers.into_iter().flatten() {
                    let _ = reader.await;
                }
            })
            .await;
            let last_error = last_error.lock().unwrap().take();
            runner.on_exit(generation, status, last_error).await;
            let _ = exited_tx.send(true);
        });

        let runner = self.clone();
        tokio::spawn(async move { runner.poll_ready(generation, port).await });

        Ok(())
    }

    pub async fn stop(&self) -> Result<(), String> {
        let (pid, kill, exited) = {
            let mut inner = self.inner.lock().await;
            if !matches!(inner.status.process, ProcessState::Starting | ProcessState::Running) {
                return Ok(());
            }
            let tunnel = inner.status.tunnel.clone();
            self.set(&mut inner, ProcessState::Stopping, tunnel);
            (inner.pid, inner.kill.take(), inner.exited.clone())
        };
        let Some(mut exited) = exited else {
            return Ok(());
        };

        #[cfg(unix)]
        let graceful = match pid {
            Some(pid) => {
                // SAFETY: plain syscall; `pid` is our own child, which hasn't been reaped while
                // `exited` is still false.
                unsafe { libc::kill(pid as libc::pid_t, libc::SIGTERM) };
                wait_exited(&mut exited, STOP_TIMEOUT).await
            }
            None => false,
        };
        #[cfg(not(unix))]
        let graceful = {
            let _ = pid;
            false
        };

        if !graceful {
            if let Some(kill) = kill {
                let _ = kill.send(());
            }
            if !wait_exited(&mut exited, KILL_TIMEOUT).await {
                return Err("cloudflared didn't stop".to_string());
            }
        }
        Ok(())
    }

    pub async fn status(&self) -> TunnelStatus {
        self.inner.lock().await.status.clone()
    }

    #[allow(dead_code)]
    pub(crate) async fn pid(&self) -> Option<u32> {
        self.inner.lock().await.pid
    }

    fn set(&self, inner: &mut Inner, process: ProcessState, tunnel: TunnelState) {
        // The latest error only matters while cloudflared runs without a connected tunnel.
        let keep_error = matches!(
            process,
            ProcessState::Starting | ProcessState::Running | ProcessState::Stopping
        ) && !matches!(tunnel, TunnelState::Connected { .. });
        let last_error = if keep_error { inner.status.last_error.clone() } else { None };
        self.update(inner, TunnelStatus { process, tunnel, last_error });
    }

    fn update(&self, inner: &mut Inner, status: TunnelStatus) {
        if inner.status != status {
            inner.status = status.clone();
            (self.on_change)(status);
        }
    }

    /// Publishes an error cloudflared printed while it runs without a connected tunnel.
    async fn report_error(&self, generation: u64, message: String) {
        let mut inner = self.inner.lock().await;
        if inner.generation != generation
            || !matches!(inner.status.process, ProcessState::Starting | ProcessState::Running)
            || matches!(inner.status.tunnel, TunnelState::Connected { .. })
        {
            return;
        }
        let status = TunnelStatus { last_error: Some(message), ..inner.status.clone() };
        self.update(&mut inner, status);
    }

    async fn on_exit(
        &self,
        generation: u64,
        status: std::io::Result<std::process::ExitStatus>,
        last_error: Option<String>,
    ) {
        let mut inner = self.inner.lock().await;
        if inner.generation != generation {
            return;
        }
        inner.pid = None;
        inner.kill = None;
        inner.exited = None;

        let process = if inner.status.process == ProcessState::Stopping {
            ProcessState::Stopped
        } else {
            let message = last_error.unwrap_or_else(|| match status {
                Ok(status) => match status.code() {
                    Some(code) => format!("cloudflared exited with code {code}"),
                    None => "cloudflared was terminated".to_string(),
                },
                Err(e) => format!("cloudflared stopped: {e}"),
            });
            ProcessState::Error { message }
        };
        self.set(&mut inner, process, TunnelState::None);
    }

    async fn poll_ready(&self, generation: u64, port: u16) {
        // Local endpoint: never go through a proxy set in the environment (HTTP_PROXY, ALL_PROXY).
        let Ok(client) = reqwest::Client::builder().no_proxy().timeout(POLL_TIMEOUT).build() else {
            return;
        };
        let url = format!("http://127.0.0.1:{port}/ready");
        tokio::time::sleep(FIRST_POLL_DELAY).await;

        loop {
            let (code, body) = match client.get(&url).send().await {
                Ok(response) => {
                    let code = response.status().as_u16();
                    (Some(code), response.text().await.unwrap_or_default())
                }
                Err(_) => (None, String::new()),
            };

            {
                let mut inner = self.inner.lock().await;
                let process = inner.status.process.clone();
                if inner.generation != generation
                    || !matches!(process, ProcessState::Starting | ProcessState::Running)
                {
                    return;
                }
                let process = match (process, code) {
                    (ProcessState::Starting, Some(_)) => ProcessState::Running,
                    (process, _) => process,
                };
                let tunnel = next_tunnel_state(&inner.status.tunnel, &parse_ready(code, &body));
                self.set(&mut inner, process, tunnel);
            }

            tokio::time::sleep(POLL_INTERVAL).await;
        }
    }
}

fn free_port() -> std::io::Result<u16> {
    Ok(std::net::TcpListener::bind("127.0.0.1:0")?.local_addr()?.port())
}

async fn read_errors(
    stream: impl AsyncRead + Unpin,
    last_error: LastError,
    runner: TunnelRunner,
    generation: u64,
) {
    let mut lines = BufReader::new(stream).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        if let Some(message) = error_message(&line) {
            *last_error.lock().unwrap() = Some(message.clone());
            runner.report_error(generation, message).await;
        }
    }
}

async fn wait_exited(exited: &mut watch::Receiver<bool>, timeout: Duration) -> bool {
    matches!(tokio::time::timeout(timeout, exited.wait_for(|done| *done)).await, Ok(Ok(_)))
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;
    use std::time::Duration;

    /// Writes a fake `cloudflared` shell script and returns its path.
    fn fake_cloudflared(dir: &Path, body: &str) -> String {
        let path = dir.join("cloudflared");
        fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        path.to_string_lossy().into_owned()
    }

    fn runner() -> TunnelRunner {
        TunnelRunner::new(|_| {})
    }

    async fn wait_for(runner: &TunnelRunner, what: &str, pred: impl Fn(&TunnelStatus) -> bool) -> TunnelStatus {
        for _ in 0..200 {
            let status = runner.status().await;
            if pred(&status) {
                return status;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("timed out waiting for {what}: {:?}", runner.status().await);
    }

    /// Reads the metrics port the runner gave the fake cloudflared (which writes "$*" to `args`).
    async fn metrics_port(args: &Path) -> u16 {
        for _ in 0..100 {
            let content = fs::read_to_string(args).unwrap_or_default();
            if let Some(port) = content.split_whitespace().find_map(|a| a.strip_prefix("127.0.0.1:")) {
                return port.parse().unwrap();
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("fake cloudflared never wrote its arguments");
    }

    /// Answers every request on `port` the way cloudflared's `/ready` does with `connections`.
    fn serve_ready(port: u16, connections: u32) {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind(("127.0.0.1", port)).unwrap();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                let _ = stream.read(&mut [0u8; 1024]);
                let body = format!(r#"{{"status":200,"readyConnections":{connections}}}"#);
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(response.as_bytes());
            }
        });
    }

    /// Fake cloudflared that writes its arguments to `args`, prints `stderr`, then keeps running.
    fn long_running_cloudflared(dir: &Path, args: &Path, stderr: &str) -> String {
        fake_cloudflared(
            dir,
            &format!("echo \"$*\" > '{}'\necho '{stderr}' >&2\nexec sleep 30", args.display()),
        )
    }

    #[tokio::test]
    async fn error_while_connecting_is_reported() {
        // A well-formed but wrong token: cloudflared retries forever instead of exiting.
        let dir = tempfile::tempdir().unwrap();
        let exe = long_running_cloudflared(
            dir.path(),
            &dir.path().join("args.txt"),
            r#"{"level":"error","error":"Failed to get tunnel","message":"Register tunnel error from server side"}"#,
        );
        let runner = runner();
        runner.start("tok".into(), Some(exe)).await.unwrap();
        let status = wait_for(&runner, "last error", |s| s.last_error.is_some()).await;
        assert_eq!(
            status.last_error.as_deref(),
            Some("Register tunnel error from server side: Failed to get tunnel")
        );
        assert!(matches!(status.process, ProcessState::Starting | ProcessState::Running), "{status:?}");
        runner.stop().await.unwrap();
        assert_eq!(runner.status().await.last_error, None);
    }

    #[tokio::test]
    async fn connecting_error_clears_once_connected() {
        let dir = tempfile::tempdir().unwrap();
        let args = dir.path().join("args.txt");
        let exe = long_running_cloudflared(
            dir.path(),
            &args,
            r#"{"level":"error","message":"Connection terminated"}"#,
        );
        let runner = runner();
        runner.start("tok".into(), Some(exe)).await.unwrap();
        wait_for(&runner, "last error", |s| s.last_error.is_some()).await;
        serve_ready(metrics_port(&args).await, 2);
        let status = wait_for(&runner, "connected", |s| matches!(s.tunnel, TunnelState::Connected { .. })).await;
        assert_eq!(status.process, ProcessState::Running);
        assert_eq!(status.tunnel, TunnelState::Connected { connections: 2 });
        assert_eq!(status.last_error, None);
        runner.stop().await.unwrap();
    }

    #[tokio::test]
    async fn ready_poll_ignores_proxy_env() {
        // A proxy set for the user's other tools must not break the local status check.
        std::env::set_var("HTTP_PROXY", "http://127.0.0.1:9");
        std::env::set_var("ALL_PROXY", "http://127.0.0.1:9");
        let dir = tempfile::tempdir().unwrap();
        let args = dir.path().join("args.txt");
        let exe = long_running_cloudflared(dir.path(), &args, "");
        let runner = runner();
        runner.start("tok".into(), Some(exe)).await.unwrap();
        serve_ready(metrics_port(&args).await, 4);
        let status = wait_for(&runner, "connected", |s| matches!(s.tunnel, TunnelState::Connected { .. })).await;
        assert_eq!(status.tunnel, TunnelState::Connected { connections: 4 });
        runner.stop().await.unwrap();
    }

    #[tokio::test]
    async fn missing_binary_is_not_found() {
        let runner = runner();
        let result = runner.start("tok".into(), Some("/nonexistent/cloudflared".into())).await;
        assert_eq!(result, Ok(()));
        assert_eq!(runner.status().await.process, ProcessState::NotFound);
    }

    #[tokio::test]
    async fn empty_token_is_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let exe = fake_cloudflared(dir.path(), "exec sleep 30");
        let runner = runner();
        let result = runner.start("  \n".into(), Some(exe)).await;
        assert_eq!(result, Err("Tunnel token is empty".to_string()));
        assert_eq!(runner.status().await.process, ProcessState::Stopped);
    }

    #[tokio::test]
    async fn token_in_env_not_args() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("out.txt");
        let exe = fake_cloudflared(
            dir.path(),
            &format!("echo \"$TUNNEL_TOKEN|$*\" > '{}'\nexec sleep 30", out.display()),
        );
        let runner = runner();
        runner.start("  secret\n".into(), Some(exe)).await.unwrap();
        let mut content = String::new();
        for _ in 0..100 {
            content = fs::read_to_string(&out).unwrap_or_default();
            if !content.is_empty() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        let content = content.trim_end();
        assert!(
            content.starts_with("secret|tunnel --no-autoupdate --output json --grace-period 5s --metrics 127.0.0.1:"),
            "{content}"
        );
        assert!(content.ends_with(" run"), "{content}");
        runner.stop().await.unwrap();
    }

    #[tokio::test]
    async fn second_start_is_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let exe = fake_cloudflared(dir.path(), "exec sleep 30");
        let runner = runner();
        runner.start("tok".into(), Some(exe.clone())).await.unwrap();
        let second = runner.start("tok".into(), Some(exe)).await;
        assert_eq!(second, Err("cloudflared is already running".to_string()));
        runner.stop().await.unwrap();
    }

    #[tokio::test]
    async fn exit_reports_last_error() {
        let dir = tempfile::tempdir().unwrap();
        let exe = fake_cloudflared(
            dir.path(),
            r#"echo '{"level":"error","message":"Unauthorized: Invalid tunnel secret"}' >&2
exit 1"#,
        );
        let runner = runner();
        runner.start("tok".into(), Some(exe)).await.unwrap();
        let status = wait_for(&runner, "error", |s| matches!(s.process, ProcessState::Error { .. })).await;
        assert_eq!(
            status.process,
            ProcessState::Error { message: "Unauthorized: Invalid tunnel secret".into() }
        );
        assert_eq!(status.tunnel, TunnelState::None);
    }

    #[tokio::test]
    async fn exit_reports_error_not_help_hint() {
        // What real cloudflared prints for a malformed token.
        let dir = tempfile::tempdir().unwrap();
        let exe = fake_cloudflared(
            dir.path(),
            "echo 'Provided Tunnel token is not valid.' >&2\necho \"See 'cloudflared tunnel run --help'.\" >&2\nexit 255",
        );
        let runner = runner();
        runner.start("tok".into(), Some(exe)).await.unwrap();
        let status = wait_for(&runner, "error", |s| matches!(s.process, ProcessState::Error { .. })).await;
        assert_eq!(
            status.process,
            ProcessState::Error { message: "Provided Tunnel token is not valid.".into() }
        );
    }

    #[tokio::test]
    async fn exit_without_output_reports_code() {
        let dir = tempfile::tempdir().unwrap();
        let exe = fake_cloudflared(dir.path(), "exit 3");
        let runner = runner();
        runner.start("tok".into(), Some(exe)).await.unwrap();
        let status = wait_for(&runner, "error", |s| matches!(s.process, ProcessState::Error { .. })).await;
        match status.process {
            ProcessState::Error { message } => assert!(message.contains('3'), "{message}"),
            other => panic!("{other:?}"),
        }
    }

    #[tokio::test]
    async fn stop_terminates_process() {
        let dir = tempfile::tempdir().unwrap();
        let exe = fake_cloudflared(dir.path(), "exec sleep 30");
        let runner = runner();
        runner.start("tok".into(), Some(exe)).await.unwrap();
        let pid = runner.pid().await.expect("pid while running");
        runner.stop().await.unwrap();
        let status = runner.status().await;
        assert_eq!(status.process, ProcessState::Stopped);
        assert_eq!(status.tunnel, TunnelState::None);
        assert_ne!(unsafe { libc::kill(pid as i32, 0) }, 0, "process {pid} still alive");
    }

    #[tokio::test]
    async fn status_changes_are_reported() {
        let (tx, rx) = std::sync::mpsc::channel();
        let runner = TunnelRunner::new(move |status| tx.send(status).unwrap());
        runner.start("tok".into(), Some("/nonexistent/cloudflared".into())).await.unwrap();
        let reported = rx.recv_timeout(Duration::from_secs(1)).unwrap();
        assert_eq!(reported.process, ProcessState::NotFound);
    }
}
