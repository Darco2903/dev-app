# Dev App on Windows, macOS and Linux — design

Status: approved 2026-12-08 (with Chrome, Firefox and Safari added)
Date: 2026-12-08

## Intent

Dev App is a small Tauri 2 + Vue 3 tray app. After the Uniserverz removal (commit `c0f0486`) it does two
things: start/stop a Cloudflare Tunnel, and list the zone's `dev-*` DNS records so they can be opened in a
browser or copied.

Today it only runs on Windows: the tunnel is the `cloudflared` Windows service driven through `sc` and an
elevated PowerShell (UAC prompt on every toggle), and browsers are opened through PowerShell `Start-Process`.

The owner wants the same app on macOS and Linux. On their Mac they currently run the tunnel by hand with
`cloudflared tunnel run --token …` because they didn't know how to set it up as a service; running it in the
background through the app is what they want. They also want two separate statuses: whether the cloudflared
**process** is running (that's what Start/Stop acts on) and whether the **tunnel** is actually working.

## Goals

- One build per OS (Windows, macOS, Linux) with the same features.
- Start/Stop the tunnel from the app on all three, with no admin prompt.
- Show two live statuses: Process and Tunnel (connected or not, with connection count).
- Open `dev-*` sites in Edge, Opera, Chrome, Firefox (all OSes) or Safari (macOS), normal or private, without
  going through a shell.
- Closing the window keeps the app, and the tunnel, running in the tray; only Quit stops everything.
- Release builds for all three from the existing GitHub Actions workflow.

## Non-goals

- Running the tunnel when the app is closed, or at boot (no OS service install). Launch-at-login is a
  possible follow-up.
- Moving secrets to the OS keychain. The new tunnel token is stored like the existing API token
  (plugin-store `settings.json`); moving both to the keychain is a separate follow-up.
- Code signing / notarization (macOS builds will be unsigned).
- Tray actions beyond Show/Quit (tunnel controls in the tray is a separate feature idea).
- Intel macOS builds.

## Anti-goals (would make this a failure even if it works)

- The tunnel keeps running after the app quits with no way to stop it from the app.
- "Running" shown while the tunnel isn't actually reachable (that's what the separate Tunnel status is for).
- Any shell command built by string concatenation from data coming from the webview.
- Windows getting worse than today (e.g. losing hide-to-tray on minimize).

## Constraints

- Tauri 2.9, Vue 3 + Pinia, vue-i18n (EN + FR: every new string needs both).
- Rust ↔ TS types are generated with ts-rs (`TS_RS_EXPORT_DIR=src/types/bindings`).
- `reqwest 0.12` and `tokio` are already in the dependency tree.
- macOS GUI apps launched from Finder do **not** inherit the shell `PATH` (Homebrew's `/opt/homebrew/bin` is
  missing), so `cloudflared` can't be found by name alone.
- Linux tray icons don't emit click events (libayatana-appindicator); a tray menu is required.
- `cloudflared` reads the token from the `TUNNEL_TOKEN` env var, exposes a readiness endpoint on its metrics
  server, can log JSON (`--output json`), and by default auto-updates by restarting itself.
- `@darco2903/web-common` comes from GitHub Packages: CI needs `GH_PACKAGES_TOKEN` on every OS job.

## Approaches considered

**A. The app runs cloudflared as a child process, on all three OSes — chosen.**
Start spawns `cloudflared tunnel run`, Stop terminates it. No admin rights needed anywhere, one code path,
and because the app controls the flags it can point cloudflared's metrics server at a known port and read
the real connection state. Trade-off: the tunnel only runs while the app runs (the app lives in the tray, so
in practice while the user is logged in and has opened it).

**B. Keep the Windows service, child process on macOS/Linux.** Windows unchanged (including UAC prompts);
two code paths, and "Process" means something different per OS. Only worth it if the Windows tunnel must be
up at boot without the app.

**C. OS services everywhere (Windows service, launchd agent, systemd unit), installed by the app.** Tunnel
survives the app and starts at boot, but needs three install/start/stop/status implementations, root on Linux
(polkit), and the metrics port isn't under the app's control, so the Tunnel status would need the Cloudflare
API and an extra token permission.

The owner said service or background are both fine; A was picked for simplicity and because it gives the
Tunnel status for free. Consequence for Windows: the existing `cloudflared` Windows service must be removed
once (`cloudflared service uninstall` in an admin terminal), otherwise it keeps a second, uncontrolled
connector running. This goes in the README.

## Design

### 1. Tunnel runner (Rust)

New module replacing `commands/cloudflared.rs` (the `sc`/PowerShell code goes away entirely).

- **Locating cloudflared.** Use the configured path if set; otherwise search, in order: `PATH`, then
  per-OS known locations — macOS `/opt/homebrew/bin`, `/usr/local/bin`; Linux `/usr/local/bin`, `/usr/bin`,
  `~/.local/bin`; Windows `%ProgramFiles(x86)%\cloudflared\cloudflared.exe`,
  `%ProgramFiles%\cloudflared\cloudflared.exe`. Not found → Process status `not_found`.
- **Starting.** Spawn with `tokio::process::Command`:
  `cloudflared tunnel --no-autoupdate --output json --grace-period 5s --metrics 127.0.0.1:<port> run`
  with `TUNNEL_TOKEN` set in the child's environment (never on the command line, so it doesn't show in the
  process list). `<port>` is a free port the app picks just before spawning. On Windows add
  `CREATE_NO_WINDOW` (behind `#[cfg(windows)]`). Capture stdout/stderr.
- **Process state** (owned by Rust, one instance in `AppState`):
  `stopped | starting | running | stopping | not_found | error { message }`.
  `starting` → `running` as soon as the child is alive and its metrics endpoint answers (any HTTP
  response). If the child exits while not `stopping`, the state becomes `error` with the last error-level
  log line cloudflared printed (e.g. invalid token).
- **Tunnel state:** `none` (process not running) `| connecting | connected { connections } | disconnected`.
  While the process runs, poll `GET http://127.0.0.1:<port>/ready` every 3 s:
  200 → `connected` with `readyConnections` from the JSON body (`{"status":200,"readyConnections":4,…}`);
  503 → `connecting` until the first success, `disconnected` after having been connected; no answer →
  `connecting`.
- **Stopping.** macOS/Linux: send SIGTERM, wait up to 10 s, then kill. Windows: kill. State goes
  `stopping` → `stopped`.
- **App exit.** The app only exits through Quit (tray menu, or Cmd+Q / the app menu on macOS); closing the
  window hides it (see §5). On exit, stop the child before the process ends.
- **Token changed while running.** A new token or path applies on the next Start; the Config page says so
  when the tunnel is running. Crash handling (orphan
  cloudflared after the app is killed) is out of scope; the builder may add a cheap safeguard if one exists
  (e.g. a Windows job object), but it's not required.
- **Commands / events.** Commands: `tunnel_start`, `tunnel_stop`, `tunnel_status` (current snapshot), all
  `async`. On every state change, emit an event (e.g. `tunnel-status`) carrying `{ process, tunnel }`. Export
  the types with ts-rs.
- **Start options.** `tunnel_start` takes the token and optional cloudflared path from the frontend (they live
  in the settings store), mirroring how `init_cloudflare` works today.

### 2. Home page

Replace the current Cloudflared card (refresh button + one status line):

```
Cloudflared
  Process   ● Running              [Stop]  [Start]
  Tunnel    ● Connected (4)
```

- Both lines come from the `tunnel-status` event (plus one `tunnel_status` call on load); no Refresh button,
  no polling in the frontend.
- Start enabled only in `stopped | error | not_found` (the last one will fail again but re-checks the path);
  Stop enabled only in `starting | running`.
- `error` shows the message under the Process line and raises an error toast (existing notify store).
  `not_found` shows "cloudflared not found — install it or set its path in Config".
- Tunnel line hidden/greyed when the tunnel state is `none`.
- Coloured dot per state (green connected/running, amber starting/connecting/stopping, red error/disconnected,
  grey stopped).
- Option **"Start the tunnel when the app opens"** (default off), stored in settings, shown on the Config page
  under Tunnel. This replaces the always-on behaviour the Windows service used to give.

### 3. Config page

Two sections:

- **Tunnel:** tunnel token (password field), cloudflared path (text field; placeholder shows the
  auto-detected path or "not found"; empty = auto-detect), the "start when the app opens" checkbox.
- **Cloudflare API** (DNS list): API token, zone ID — unchanged.

Each page only requires what it uses: Home needs the tunnel token; DNS needs API token + zone ID. The
start-up redirect to Config happens only when neither is configured. Save keeps working as today; also fix the
existing bug where Save shows "success" even when applying the config failed.

### 4. Opening sites in a browser

- The command takes the **record name** (hostname) and the browser choice, not a URL. Rust validates the
  hostname (letters, digits, `-`, `.` only; reject anything else) and builds `https://<hostname>` itself.
- Browsers (owner's request): Edge, Opera, Chrome, Firefox on all OSes; Safari on macOS only.

  | Browser | Private flag | Windows exe | macOS bundle id | Linux binaries (first found on `PATH`) |
  |---------|--------------|-------------|-----------------|-----------------------------------------|
  | Edge    | `--inprivate` | `msedge.exe` | `com.microsoft.edgemac` | `microsoft-edge-stable`, `microsoft-edge` |
  | Opera   | `--private` | `opera.exe` | `com.operasoftware.Opera` | `opera` |
  | Chrome  | `--incognito` | `chrome.exe` | `com.google.Chrome` | `google-chrome-stable`, `google-chrome` |
  | Firefox | `--private-window` | `firefox.exe` | `org.mozilla.firefox` | `firefox` |
  | Safari  | — (not possible) | — | `com.apple.Safari` | — |

- Launch without a shell, per OS:
  - Windows: `ShellExecuteW` with the exe name and the args — same lookup as today's `Start-Process`
    (App Paths registry), no PowerShell.
  - macOS: normal mode `open -b <bundle id> <url>`; private mode `open -n -b <bundle id> --args <flag> <url>`.
    Firefox private mode on macOS must be checked on this Mac during implementation (a second Firefox instance
    may refuse to start); if it doesn't work, run the binary inside the app bundle instead.
  - Linux: the binary found on `PATH`, spawned directly.
- Safari has no private-mode flag: when Safari is selected, the private checkbox is disabled (with a short
  note) and the site opens normally.
- The browser dropdown lists only browsers detected as installed on this machine (Windows: App Paths registry;
  macOS: bundle id lookup; Linux: `PATH`). If the saved preference isn't installed, fall back to the first one
  available. If detection finds nothing, list all browsers for the OS.
- Browser fails to launch → error returned and shown as a toast (currently failures are silent).
- Also add feedback when copying a name ("Copied" toast).

### 5. Window and tray

Platform-specific config files merged by Tauri (`tauri.windows.conf.json`, `tauri.macos.conf.json`,
`tauri.linux.conf.json`; note that JSON merge replaces the whole `app.windows` array, so each file repeats
the full window entry):

- **Windows:** unchanged (no decorations, transparent, `blur`).
- **macOS:** native traffic lights with `titleBarStyle: "Overlay"` + `hiddenTitle`, transparent with a native
  vibrancy effect, `macOSPrivateApi: true` (required for transparency).
- **Linux:** native decorations, not transparent, no window effect. The CSS background colours (`--bg` has
  an alpha channel) need opaque variants on Linux, e.g. via a `data-platform` attribute on `<html>` set at
  start-up.
- A draggable strip along the top of the window (`data-tauri-drag-region`) on all OSes — the window currently
  can't be moved at all — plus the matching window permission in capabilities.
- **Closing the window hides it to the tray, on all OSes** (decided with the owner): handle
  `CloseRequested` with `prevent_close()` + `hide()`. The tunnel keeps running. Quit is the only way to exit.
- **macOS keeps its Dock icon** (decided with the owner): normal app in the Dock and Cmd+Tab; clicking the
  Dock icon while the window is hidden shows it again (`RunEvent::Reopen`); Cmd+Q quits (and stops the
  tunnel).
- **Tray:** add a menu with Show and Quit on all OSes (Linux needs it; Quit stops the tunnel). Left click
  still shows the window where the OS supports clicks (menu on right click only). Menu labels follow the app
  language (EN/FR): the frontend sends the translated labels to Rust at start-up and on language change.
- Hide-to-tray on minimize (the 0×0 resize check) stays, Windows only.
- **Window shown at launch.** The window is created with `visible: false`; make sure it's explicitly shown
  once the frontend has mounted, instead of relying on the window-state plugin (first run has no saved state).
- Fix the second-launch handler: `show()` + `unminimize()` + `set_focus()` (today a window hidden in the tray
  stays hidden), and register the single-instance plugin first, as Tauri's docs require.

### 6. Build and release

- Bundle targets per OS in the platform config files: Windows `nsis` (as today), macOS `app` + `dmg`, Linux
  `deb` + `appimage`.
- macOS: ad-hoc sign the bundle (`bundle.macOS.signingIdentity: "-"`), otherwise Apple Silicon reports a
  downloaded app as "damaged".
- `check-version.ts` reads the window title from `tauri.conf.json`; since the platform files repeat the window
  entry (and its title), extend it to check the titles in those files too.
- `mainBinaryName` is `"Dev App"` (with a space); on Linux override it to `dev-app` in
  `tauri.linux.conf.json` to avoid problems in the `.desktop` entry/packages.
- `release.yml`: matrix `windows-latest`, `macos-latest` (Apple Silicon), `ubuntu-22.04` (with the
  webkit2gtk / appindicator / rsvg / patchelf packages already listed in the commented block). Let
  `tauri-action` create the GitHub release and upload every bundle (`tagName: ${{ github.ref_name }}`), and
  drop the separate `softprops/action-gh-release` step, the NSIS-only `BUNDLE_PATH` and the dangling
  `steps.version` condition. `GH_PACKAGES_TOKEN` on the install step for all three. Releases stay published
  directly, as today.
- Add a manual trigger (`workflow_dispatch`) that builds all three without creating a release, so a branch can
  be checked on Windows and Linux before tagging.

### 7. Docs

README: supported OSes, how to install cloudflared on each, where to get the tunnel token (Cloudflare
dashboard → Zero Trust → Networks → Tunnels → the tunnel → install connector), the one-time
`cloudflared service uninstall` on Windows, the macOS first-launch step for an unsigned app (open it once,
then System Settings → Privacy & Security → "Open Anyway"), that closing the window keeps the app in the tray
(Quit from the tray menu), and that on Linux desktops without a tray (stock GNOME) the hidden window comes back
by launching the app again.

## Decided with the owner

- Run cloudflared from the app (approach A); "service or background are both fine".
- Two statuses on the home page: Process and Tunnel.
- Closing the window hides to the tray on every OS; Quit stops everything.
- macOS keeps a Dock icon.

## Calls made without the owner (to check)

- No OS service, so the Windows `cloudflared` service is removed by hand once.
- Tunnel status from cloudflared's local `/ready` endpoint, not the Cloudflare API.
- New "Start the tunnel when the app opens" option, default off.
- Tunnel token stored like the API token (plugin-store), keychain later.
- Browser dropdown lists only installed browsers; Safari's private checkbox is disabled.
- Draggable strip at the top of the window on all OSes (the window can't be moved today).
- Apple Silicon only for macOS; `deb` + AppImage for Linux.
- Second-launch fix and "Save shows success on failure" fix included because the same code is touched.

## Left to the builder

- Module/file layout in Rust and Vue, names of commands, events and i18n keys.
- How the free metrics port is picked.
- Exact vibrancy effect on macOS and the opaque colour values on Linux.
- Exact dot colours/styling, within the existing CSS variables.
- Whether `ShellExecuteW` comes from `windows-sys` or the `windows` crate.

## Verification

- macOS (this machine): run the app with a real tunnel token; check Start → Process `running`, Tunnel
  `connected (4)`; Stop; a wrong token → `error` with cloudflared's message; cloudflared missing →
  `not_found`; quitting the app leaves no `cloudflared tunnel` process behind (`pgrep -fl "cloudflared tunnel"`).
- Close the window while the tunnel runs → window hidden, tunnel still `connected`; tray / Dock click brings
  it back; Quit stops cloudflared.
- Windows and Linux: CI builds must pass (manual trigger, on a pushed branch); the owner tests the Windows installer (after uninstalling the
  service). Linux runtime testing depends on the owner having a Linux machine.
- `pnpm type-check` and `cargo check` on all three CI runners.
