# Cross-platform Dev App Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Make Dev App run on Windows, macOS and Linux: the app runs cloudflared itself with Process + Tunnel statuses, opens dev sites in five browsers without a shell, hides to the tray on close, and CI ships all three.

**Architecture:** A Rust `tunnel` module owns the cloudflared child process and polls its local `/ready` endpoint, pushing a `TunnelStatus` to the webview through a `tunnel-status` event. A Rust `browser` module validates hostnames and launches browsers per OS. Platform differences in window look and bundling live in `tauri.<os>.conf.json` files.

**Tech Stack:** Tauri 2.9, tokio 1.48, reqwest 0.12, ts-rs 11, Vue 3 + Pinia + vue-i18n, pnpm, GitHub Actions + tauri-action.

**Spec:** `docs/superpowers/specs/2026-12-08-cross-platform-tunnel-design.md`

## Global Constraints

- **No commits** without the owner's go-ahead (their CLAUDE.md): tasks end with "propose commit name", not `git commit`.
- Every new UI string exists in EN **and** FR (`src/locales/{en,fr}` + type in `src/locales/types`).
- Never build a shell command string from webview data; spawn programs with argument lists.
- Rust → TS types via ts-rs `#[ts(export)]`; bindings land in `src/types/bindings` when `cargo test` runs.
- Rust code must compile on Windows, macOS and Linux: OS-specific code behind `#[cfg(...)]`.
- Settings keys: `tunnel:token`, `tunnel:cloudflared_path`, `tunnel:auto_start` (existing: `cloudflare:api_token`, `cloudflare:zone_id`).
- Event name: `tunnel-status`. Poll interval for `/ready`: 3 s. Stop timeout before kill: 10 s.
- cloudflared argv (exact): `tunnel --no-autoupdate --output json --grace-period 5s --metrics 127.0.0.1:<port> run`, token only in env `TUNNEL_TOKEN`.
- Installing JS deps: `NODE_AUTH_TOKEN=$(gh auth token) pnpm install --frozen-lockfile` (never print the token).

## Review Focus

- Start clicked twice quickly → one process only; second call returns `Err("cloudflared is already running")`. (Task 2 test)
- Token pasted with spaces/newline → trimmed; empty after trim → `Err("Tunnel token is empty")`, no spawn. (Task 2 test)
- Configured cloudflared path that doesn't exist → `NotFound`, no silent fallback to PATH. (Task 1 test)
- cloudflared fails before its JSON logger starts (plain-text stderr) → that text becomes the Error message. (Task 1 test)
- Saved browser preference not installed on this machine (e.g. "Edge" on this Mac) → DNS page falls back to the first installed browser. (Task 6 manual check — no JS test runner in the project)

---

### Task 1: Tunnel building blocks (pure Rust)

**Files:**
- Create: `src-tauri/src/tunnel/mod.rs`, `src-tauri/src/tunnel/status.rs`, `src-tauri/src/tunnel/logs.rs`, `src-tauri/src/tunnel/locate.rs`
- Modify: `src-tauri/src/lib.rs` (add `mod tunnel;`), `src-tauri/Cargo.toml`

**Interfaces:**
- Produces (`tunnel::status`):
  ```rust
  #[derive(Clone, Debug, PartialEq, Serialize, TS)] #[serde(tag = "state", rename_all = "snake_case")] #[ts(export)]
  pub enum ProcessState { Stopped, Starting, Running, Stopping, NotFound, Error { message: String } }
  #[derive(Clone, Debug, PartialEq, Serialize, TS)] #[serde(tag = "state", rename_all = "snake_case")] #[ts(export)]
  pub enum TunnelState { None, Connecting, Connected { connections: u32 }, Disconnected }
  #[derive(Clone, Debug, PartialEq, Serialize, TS)] #[ts(export)]
  pub struct TunnelStatus { pub process: ProcessState, pub tunnel: TunnelState }
  pub enum ReadyCheck { Ready(u32), NotReady, Unreachable }
  pub fn parse_ready(code: Option<u16>, body: &str) -> ReadyCheck
  pub fn next_tunnel_state(prev: &TunnelState, check: &ReadyCheck) -> TunnelState
  ```
- Produces (`tunnel::logs`): `pub fn error_message(line: &str) -> Option<String>`
- Produces (`tunnel::locate`): `pub fn find_cloudflared(configured: Option<&str>) -> Option<PathBuf>` and the testable core `fn find_in(configured: Option<&Path>, path_var: Option<&OsStr>, known: &[PathBuf]) -> Option<PathBuf>`

- [ ] **Step 1: Cargo deps.** In `src-tauri/Cargo.toml`: `tokio = { version = "1.46.1", features = ["process", "time", "io-util", "sync", "macros", "rt-multi-thread"] }`, `reqwest = { version = "0.12", default-features = false, features = ["json"] }`; `[target.'cfg(unix)'.dependencies] libc = "0.2"`; `[target.'cfg(windows)'.dependencies] windows-sys = { version = "0.59", features = ["Win32_Foundation", "Win32_UI_Shell", "Win32_UI_WindowsAndMessaging", "Win32_System_Registry"] }`; `[dev-dependencies] tempfile = "3"`.

- [ ] **Step 2: Write failing tests** (in each file's `#[cfg(test)] mod tests`):
  - `parse_ready`: `(Some(200), r#"{"status":200,"readyConnections":4,"connectorId":"x"}"#)` → `Ready(4)`; `(Some(503), r#"{"status":503,"readyConnections":0}"#)` → `NotReady`; `(Some(200), "garbage")` → `NotReady`; `(None, "")` → `Unreachable`.
  - `next_tunnel_state`: `None`+`NotReady` → `Connecting`; `Connecting`+`Ready(2)` → `Connected{connections:2}`; `Connected{4}`+`NotReady` → `Disconnected`; `Connected{4}`+`Unreachable` → `Disconnected`; `Disconnected`+`Ready(4)` → `Connected{4}`; `Connecting`+`Unreachable` → `Connecting`.
  - `error_message`: `{"level":"error","message":"Unauthorized: Invalid tunnel secret","time":"t"}` → `Some("Unauthorized: Invalid tunnel secret")`; `{"level":"error","error":"dial tcp: timeout","message":"Failed to connect"}` → `Some("Failed to connect: dial tcp: timeout")`; `{"level":"info","message":"Registered tunnel connection"}` → `None`; `{"level":"fatal","message":"boom"}` → `Some("boom")`; plain `Provided Tunnel token is not valid.` → `Some("Provided Tunnel token is not valid.")`; `"   "` → `None`.
  - `find_in` (use `tempfile::tempdir`, create an executable file named `cloudflared` / `cloudflared.exe` per OS): configured path exists → that path; configured path missing → `None` even if PATH has one; no configured, PATH dir contains it → PATH hit; not on PATH, present in a `known` dir → known hit; nowhere → `None`; configured `Some("")` behaves like not configured.
  - Serialization: `serde_json::to_string(&ProcessState::Error{message:"x".into()})` == `{"state":"error","message":"x"}`; `TunnelState::Connected{connections:4}` == `{"state":"connected","connections":4}`.

- [ ] **Step 3: Run** `cd src-tauri && cargo test tunnel::` → FAIL (items not defined).

- [ ] **Step 4: Implement.** `known_locations()` per OS: macOS `/opt/homebrew/bin`, `/usr/local/bin`; Linux `/usr/local/bin`, `/usr/bin`, `$HOME/.local/bin`; Windows `%ProgramFiles(x86)%\cloudflared`, `%ProgramFiles%\cloudflared`. Exe name `cloudflared.exe` on Windows, else `cloudflared`. `Unreachable` and `NotReady` share the same transition rule.

- [ ] **Step 5: Run** `cargo test tunnel::` → PASS; `src/types/bindings/{ProcessState,TunnelState,TunnelStatus}.ts` generated.

### Task 2: Tunnel runner + commands

**Files:**
- Create: `src-tauri/src/tunnel/runner.rs`, `src-tauri/src/commands/tunnel.rs`
- Delete: `src-tauri/src/commands/cloudflared.rs`
- Modify: `src-tauri/src/commands/mod.rs`, `src-tauri/src/state.rs`, `src-tauri/src/lib.rs` (register commands; create runner in `setup`)

**Interfaces:**
- Consumes: Task 1 types, `find_cloudflared`, `error_message`, `parse_ready`, `next_tunnel_state`.
- Produces:
  ```rust
  pub struct TunnelRunner { /* Arc<Mutex<..>> inside; Clone */ }
  impl TunnelRunner {
      pub fn new(on_change: impl Fn(TunnelStatus) + Send + Sync + 'static) -> Self;
      pub async fn start(&self, token: String, cloudflared_path: Option<String>) -> Result<(), String>;
      pub async fn stop(&self) -> Result<(), String>;
      pub async fn status(&self) -> TunnelStatus;
  }
  // AppState gains: pub tunnel: TunnelRunner
  #[tauri::command] async fn tunnel_start(state, token: String, cloudflared_path: Option<String>) -> Result<(), String>
  #[tauri::command] async fn tunnel_stop(state) -> Result<(), String>
  #[tauri::command] async fn tunnel_status(state) -> TunnelStatus
  #[tauri::command] fn tunnel_detect_path() -> Option<String>   // find_cloudflared(None)
  ```
  `on_change` in `setup` = `app_handle.emit("tunnel-status", status)`.

- [ ] **Step 1: Write failing tests** (`#[cfg(all(test, unix))]`, fake cloudflared = `#!/bin/sh` script in a tempdir, chmod 755; collect `on_change` calls through a `std::sync::mpsc` channel; wait with a 5 s timeout helper):
  - `missing_binary_is_not_found`: `start("tok", Some("/nonexistent/cloudflared"))` → `Ok`, `status().process == NotFound`.
  - `empty_token_is_rejected`: `start("  \n", ..)` → `Err("Tunnel token is empty")`, process stays `Stopped`.
  - `token_in_env_not_args`: script `echo "$TUNNEL_TOKEN|$*" > "$OUT"; exec sleep 30` (OUT path baked into the script) → file content starts with `secret|tunnel --no-autoupdate --output json --grace-period 5s --metrics 127.0.0.1:` and ends with ` run`; token passed as `"  secret\n"` (trimmed). Then `stop()`.
  - `second_start_is_rejected`: script `exec sleep 30` → first `start` Ok, second → `Err("cloudflared is already running")`; then `stop()`.
  - `exit_reports_last_error`: script `echo '{"level":"error","message":"Unauthorized: Invalid tunnel secret"}' >&2; exit 1` → eventually `process == Error{message:"Unauthorized: Invalid tunnel secret"}`, `tunnel == None`.
  - `exit_without_output_reports_code`: script `exit 3` → `Error{message}` where message contains `3`.
  - `stop_terminates_process`: script `exec sleep 30` → start, then `stop()` → `process == Stopped`, `tunnel == None`, and `kill(pid, 0)` fails (process gone) — expose `pub(crate) async fn pid(&self) -> Option<u32>` for the test.
- [ ] **Step 2: Run** `cargo test tunnel::runner` → FAIL.
- [ ] **Step 3: Implement.** Free port: bind `std::net::TcpListener` to `127.0.0.1:0`, read port, drop. Spawn with `tokio::process::Command`, `kill_on_drop(true)`, stdout+stderr piped, `CREATE_NO_WINDOW` (`0x08000000`) via `#[cfg(windows)]`. A monitor task owns the `Child`: reads both streams line by line keeping the last `error_message`, `select!`s on `child.wait()` vs a kill request channel. A poll task every 3 s (reqwest, 2 s timeout) updates tunnel state and moves `Starting`→`Running` on any HTTP answer. A generation counter makes stale tasks exit. Stop: state `Stopping`; unix `libc::kill(pid, SIGTERM)`, wait ≤10 s then kill request; Windows kill request immediately; end state `Stopped` + `TunnelState::None`. Exit while not `Stopping` → `Error{ last error or "cloudflared exited with code N" }`. Call `on_change` on every change.
- [ ] **Step 4: Run** `cargo test` → all PASS.
- [ ] **Step 5: Wire** commands into `lib.rs` (`generate_handler!`), remove `cloudflared_status`/`cloudflared_toggle`. `cargo check` passes on macOS (the remaining error is `commands/dns.rs`, removed in Task 3).

### Task 3: Browser module + commands

**Files:**
- Create: `src-tauri/src/browser/mod.rs`, `src-tauri/src/commands/browser.rs`
- Delete: `src-tauri/src/dns/` (mod.rs, browser.rs), `src-tauri/src/commands/dns.rs`, `src/types/bindings/Browser.ts`
- Modify: `src-tauri/src/commands/mod.rs`, `src-tauri/src/lib.rs`

**Interfaces:**
- Produces:
  ```rust
  #[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, TS)] #[ts(export)]
  pub enum BrowserKind { Edge, Opera, Chrome, Firefox, Safari }
  #[derive(Serialize, TS)] #[ts(export)]
  pub struct BrowserInfo { pub kind: BrowserKind, pub supports_private: bool }
  pub fn validate_hostname(name: &str) -> Result<String, String>   // Ok("https://<lowercased>")
  pub struct Launch { pub program: String, pub args: Vec<String> }
  #[cfg(target_os = "macos")] pub fn launch_plan(kind: BrowserKind, private: bool, url: &str) -> Launch
  pub fn installed() -> Vec<BrowserKind>      // all-for-OS if detection finds none
  pub fn open(kind: BrowserKind, private: bool, hostname: &str) -> Result<(), String>
  #[tauri::command] fn browser_list() -> Vec<BrowserInfo>
  #[tauri::command] async fn browser_open(kind: BrowserKind, private: bool, hostname: String) -> Result<(), String>
  ```
  Values from the spec's table: flags Edge `--inprivate`, Opera `--private`, Chrome `--incognito`, Firefox `--private-window`, Safari none; Windows exes `msedge.exe`/`opera.exe`/`chrome.exe`/`firefox.exe`; macOS bundle ids `com.microsoft.edgemac`/`com.operasoftware.Opera`/`com.google.Chrome`/`org.mozilla.firefox`/`com.apple.Safari`; Linux binaries `microsoft-edge-stable`,`microsoft-edge` / `opera` / `google-chrome-stable`,`google-chrome` / `firefox`. Safari only on macOS. Detection: macOS app bundle in `/Applications` or `~/Applications` (`Microsoft Edge.app`, `Opera.app`, `Google Chrome.app`, `Firefox.app`, `Safari.app`); Windows App Paths key in HKCU or HKLM; Linux binary on PATH.

- [ ] **Step 1: Write failing tests:**
  - `validate_hostname`: `"dev-app.example.com"` → `Ok("https://dev-app.example.com")`; `"Dev-App.Example.COM"` → `Ok("https://dev-app.example.com")`; errors for `""`, `"a b.com"`, `"x.com\";calc"`, `"$(calc).com"`, `"*.dev.example.com"`, `"-bad.example.com"`, `"a..b.com"`, a 64-char label, a 254-char name.
  - macOS `launch_plan` (`#[cfg(target_os="macos")]`): `(Chrome,false,"https://x")` → `open ["-b","com.google.Chrome","https://x"]`; `(Chrome,true,..)` → `open ["-n","-b","com.google.Chrome","--args","--incognito","https://x"]`; `(Firefox,true,..)` → `open ["-n","-b","org.mozilla.firefox","--args","--private-window","https://x"]`; `(Safari,true,..)` → same as `(Safari,false,..)`.
  - `BrowserInfo` for Safari has `supports_private == false`, others `true`.
- [ ] **Step 2: Run** `cargo test browser::` → FAIL.
- [ ] **Step 3: Implement.** Windows `open`: `ShellExecuteW(0, "open", exe, "<flag> <url>", null, SW_SHOWNORMAL)`, result ≤ 32 → `Err("<Browser> is not installed")`. Linux: spawn first binary found on PATH with `[flag, url]` (or `[url]`). Errors are user-readable (`"Chrome is not installed"`).
- [ ] **Step 4: Run** `cargo test` → PASS; `cargo check` on macOS has **no** errors now; `cargo clippy` clean of new warnings.
- [ ] **Step 5: Manual (macOS):** from a test or a scratch `cargo run --example`-free check, call `open(Firefox, true, "example.com")` once: Firefox must open a private window even when Firefox is already running. If it refuses, switch Firefox to running `/Applications/Firefox.app/Contents/MacOS/firefox --private-window <url>` and update the test.

### Task 4: App shell — window, tray, lifecycle, platform configs

**Files:**
- Modify: `src-tauri/src/lib.rs`, `src-tauri/src/state.rs`, `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml`, `src-tauri/capabilities/default.json`, `src-tauri/capabilities/desktop.json`
- Create: `src-tauri/tauri.macos.conf.json`, `src-tauri/tauri.linux.conf.json`, `src-tauri/src/commands/tray.rs`

**Interfaces:**
- Produces: `#[tauri::command] fn tray_set_labels(state, show: String, quit: String) -> Result<(), String>`; tray menu item ids `"show"`, `"quit"`.
- Consumes: `AppState.tunnel.stop()` (Task 2).

- [ ] **Step 1: lib.rs.**
  - single-instance plugin registered **first**; its callback shows the window (`show`, `unminimize`, `set_focus`, no `expect` panics).
  - `CloseRequested` → `api.prevent_close()` + `window.hide()` on all OSes; keep the Windows-only 0×0 → hide check under `#[cfg(windows)]`.
  - Tray: `MenuItem::with_id` "show"/"quit" (initial labels "Show"/"Quit"), `.menu(&menu).show_menu_on_left_click(false)`; left click shows the window; menu "show" shows it; "quit" → `app.exit(0)`. Keep the `MenuItem` handles in `AppState` for `tray_set_labels`.
  - Switch to `.build(ctx)?.run(|app, event| …)`: `RunEvent::Exit` → `tauri::async_runtime::block_on(state.tunnel.stop())`; `#[cfg(target_os="macos")] RunEvent::Reopen { .. }` → show the window.
- [ ] **Step 2: Configs.**
  - `tauri.conf.json`: add `"macOSPrivateApi": true` under `app` (base, so the `macos-private-api` feature matches on every OS); `tauri` features in Cargo.toml: `["tray-icon", "macos-private-api"]`.
  - `tauri.macos.conf.json`: full window entry copied from base with `"decorations": true, "titleBarStyle": "Overlay", "hiddenTitle": true, "transparent": true, "windowEffects": { "effects": ["underWindowBackground"] }`; `bundle.targets: ["app", "dmg"]`; `bundle.macOS.signingIdentity: "-"`.
  - `tauri.linux.conf.json`: `"mainBinaryName": "dev-app"`; window entry with `"decorations": true, "transparent": false`, no `windowEffects`; `bundle.targets: ["deb", "appimage"]`.
  - Window title in both files identical to base (`"Dev App - v7.1"`).
  - Capabilities: `default.json` add `"core:window:allow-show"`, `"core:window:allow-start-dragging"`; `desktop.json` dedupe to one `"window-state:default"` and add `"windows": ["main"]`.
- [ ] **Step 3: Verify** `cargo check` + `cargo test` pass; `cargo tauri info` shows no config errors.

### Task 5: Frontend — tunnel and config

**Files:**
- Create: `src/modules/tauri/tunnel.ts`, `src/modules/tauri/tray.ts`
- Delete: `src/modules/tauri/cloudflared.ts`, `src/types/cloudflaredStatus.d.ts`, `src/types/serviceStates.d.ts`
- Modify: `src/store/main.ts`, `src/store/config.ts`, `src/modules/consts.ts`, `src/components/CloudflaredComp.vue`, `src/pages/Home.vue`, `src/pages/Config.vue`, `src/App.vue`, locales `{en,fr,types}/{Cloudflared,Config,common}.ts` + `{en,fr}/index.ts` + `types/index.ts`

**Interfaces:**
- Consumes: commands/event from Tasks 2 and 4; bindings `TunnelStatus`, `ProcessState`, `TunnelState`.
- Produces:
  - `tunnel.ts`: `start(token: string, cloudflaredPath?: string): Promise<void>`, `stop(): Promise<void>`, `status(): Promise<TunnelStatus>`, `detectPath(): Promise<string | null>`, `onStatus(cb: (s: TunnelStatus) => void): Promise<UnlistenFn>`.
  - `tray.ts`: `setTrayLabels(show: string, quit: string): Promise<void>`.
  - main store: `tunnel: Readonly<Ref<TunnelStatus>>` (initial `{process:{state:"stopped"}, tunnel:{state:"none"}}`), `initTunnel(): Promise<void>`, `startTunnel(): Promise<void>` (uses config store values), `stopTunnel(): Promise<void>`; drop `tunnelStatus`, `updateTunnelStatus`, the 500 ms `setInterval` log, and the `isOk` watcher's tunnel part.
  - config store: `tunnelToken`, `cloudflaredPath`, `tunnelAutoStart` (refs + olds + `isDirty`), `isTunnelConfigured`, `isDnsConfigured`, `isDnsOk` (replaces `isOk`), `tunnelFieldsDirty`. `loadConfig()` only calls `init_cloudflare` when `isDnsConfigured`. `saveConfig()` trims token fields, persists, calls `updateOlds()`, then **rethrows** an apply error (fixes the false "saved" toast).
- [ ] **Step 1: Strings** (EN / FR) — Cloudflared: `process` "Process"/"Processus", `tunnel` "Tunnel"/"Tunnel", process states `stopped` "Stopped"/"Arrêté", `starting` "Starting…"/"Démarrage…", `running` "Running"/"En cours", `stopping` "Stopping…"/"Arrêt…", `not_found` "cloudflared not found: install it or set its path in Config"/"cloudflared introuvable : installez-le ou indiquez son chemin dans Configuration", `error` "Error"/"Erreur"; tunnel states `connecting` "Connecting…"/"Connexion…", `connected` "Connected ({n})"/"Connecté ({n})", `disconnected` "Disconnected"/"Déconnecté"; `errorToast` "Tunnel error: {message}"/"Erreur du tunnel : {message}". Config: `tunnelSection` "Tunnel", `tunnelToken` "Tunnel token"/"Jeton du tunnel", `cloudflaredPath` "cloudflared path"/"Chemin de cloudflared", `pathAuto` "Auto: {path}"/"Auto : {path}", `pathNotFound` "Not found"/"Introuvable", `autoStart` "Start the tunnel when the app opens"/"Démarrer le tunnel à l'ouverture", `appliesOnRestart` "Applies the next time the tunnel starts"/"Pris en compte au prochain démarrage du tunnel", `apiSection` "Cloudflare API (DNS)"/"API Cloudflare (DNS)". common.tray: `show` "Show"/"Afficher", `quit` "Quit"/"Quitter".
- [ ] **Step 2: Implement** stores, `tunnel.ts`, `tray.ts`, `CloudflaredComp.vue` (layout from the spec: Process line with dot + Start/Stop; Tunnel line hidden when `none`; error message under Process; error toast on transition into `error`; Start enabled in `stopped|error|not_found`, Stop in `starting|running`; no Refresh), `Home.vue` disabled when `!isTunnelConfigured`, `Config.vue` (Tunnel section: token password field, path field with placeholder from `detectPath()`, auto-start checkbox, `appliesOnRestart` note when tunnel fields dirty and process is `starting|running`; API section unchanged), `App.vue` (redirect to `/config` only when neither configured; `initTunnel()`; auto-start when enabled and token set; `setTrayLabels` now and on locale change).
- [ ] **Step 3: Verify** `cargo test` (regenerates bindings), then `pnpm type-check` → exit 0 and `pnpm exec eslint src` → no errors.

### Task 6: Frontend — browsers, window chrome, platform styling

**Files:**
- Create: `src/modules/tauri/browser.ts`, `src/modules/platform.ts`
- Delete: `src/modules/tauri/dns.ts`, `src/types/browsers.d.ts`
- Modify: `src/pages/DNS.vue`, `src/modules/consts.ts` (drop `BROWSERS`), `src/main.ts`, `src/App.vue`, `src/styles/style.css`, locales `{en,fr,types}/DNS.ts`

**Interfaces:**
- Consumes: `browser_list`, `browser_open` (Task 3); bindings `BrowserKind`, `BrowserInfo`.
- Produces: `listBrowsers(): Promise<BrowserInfo[]>`, `openInBrowser(kind: BrowserKind, isPrivate: boolean, hostname: string): Promise<void>`; `type Platform = "windows" | "macos" | "linux"`, `detectPlatform(): Platform` (from `navigator.userAgent`: "Windows" / "Macintosh" / otherwise linux).
- [ ] **Step 1: Strings** DNS: `privateUnavailable` "Private mode isn't available for Safari"/"Le mode privé n'est pas disponible pour Safari", `copied` "Copied {name}"/"{name} copié", `openError` "Couldn't open {name}: {error}"/"Impossible d'ouvrir {name} : {error}".
- [ ] **Step 2: Implement.** DNS page: dropdown from `listBrowsers()`; saved preference used only if present, else first; private checkbox disabled + note when `!supports_private`; open → `openInBrowser(kind, private, record.name)` with error toast; copy → success toast; disabled when `!isDnsOk`. `main.ts`: `document.documentElement.dataset.platform = detectPlatform()`. `style.css`: `[data-platform="linux"][data-theme="light"] { --bg: #f9fafb; }`, `[data-platform="linux"][data-theme="dark"] { --bg: #0f1115; }`. `App.vue`: top drag strip `<div class="drag-strip" data-tauri-drag-region>` (fixed, full width, 28 px, behind dialogs), and `getCurrentWindow().show()` at the end of `onMounted`.
- [ ] **Step 3: Verify** `pnpm type-check` and `pnpm exec eslint src` pass.
- [ ] **Step 4: Manual run on macOS** (`cargo tauri dev`): spec Verification list — Start/Stop with a real token (owner enters it), wrong token → Error with message, cloudflared path set to a bogus file → not found, close window → hidden while tunnel stays connected, Dock click and tray "Show" bring it back, tray Quit → `pgrep -fl "cloudflared tunnel"` empty; DNS page lists Opera/Chrome/Firefox/Safari (no Edge), saved "Edge" preference falls back to first, Safari disables private, copy toast, drag strip moves the window.

### Task 7: Release workflow and docs

**Files:**
- Modify: `.github/workflows/release.yml`, `check-version.ts`, `README.md`

- [ ] **Step 1: release.yml.** Triggers: existing tag push + `workflow_dispatch`. `check` job unchanged except it only runs on tag pushes. `build` job matrix: `windows-latest`, `macos-latest`, `ubuntu-22.04` (apt: `libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev patchelf`). `GH_PACKAGES_TOKEN` on install for all. `tauri-apps/tauri-action@v0` with `GITHUB_TOKEN`, and only on tag pushes `tagName: ${{ github.ref_name }}`, `releaseName: ${{ github.ref_name }}`, `releaseDraft: false`; on `workflow_dispatch` no release inputs (build only). Remove `softprops/action-gh-release`, `BUNDLE_PATH`, the `steps.version` condition.
- [ ] **Step 2: check-version.ts.** Also read `src-tauri/tauri.macos.conf.json` and `src-tauri/tauri.linux.conf.json` window titles and require them to equal the base title. Verify: `pnpm dlx tsx check-version.ts 0.7.1` → "All versions are consistent."; temporarily changing a platform title makes it fail (revert).
- [ ] **Step 3: README** per spec §7 (supported OSes, installing cloudflared per OS, getting the tunnel token, one-time `cloudflared service uninstall` on Windows, macOS "Open Anyway", close-to-tray + Quit, Linux no-tray note); update Requirements (Rust 1.78, pnpm) and Build/Run commands (`pnpm install`, `cargo tauri dev|build`).
- [ ] **Step 4: Propose commit names** (no commit) covering all uncommitted files, grouped by task, plus one overall name.
