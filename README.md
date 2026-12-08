# Dev App

Dev App is a desktop application built with [**Tauri**](https://v2.tauri.app/) that allows managing development tools in a single place. It provides a simple interface to toggle [**Cloudflared Tunnel**](https://developers.cloudflare.com/cloudflare-one/networks/connectors/cloudflare-tunnel/) and find your dev websites.

Runs on **Windows**, **macOS** (Apple Silicon) and **Linux**.

# Features

- Start and stop a Cloudflare Tunnel: the app runs `cloudflared` itself and shows two statuses, the **process** (running or not) and the **tunnel** (connected to Cloudflare, with the number of connections)
- Fetch DNS to find dev websites origins, then copy them to the clipboard or open them in a browser (Edge, Opera, Chrome, Firefox or Safari, normal or private mode)
- Lives in the tray: closing the window keeps the app and the tunnel running; **Quit** from the tray menu stops everything
- Settings page to change the application theme (Light or Dark) and language (English or French) on the fly
- Config page to set up the tunnel token, the Cloudflare API token and zone ID

# Setup

1. Install `cloudflared`:
    - **Windows:** `winget install --id Cloudflare.cloudflared`
    - **macOS:** `brew install cloudflared`
    - **Linux:** see [Cloudflare's downloads](https://developers.cloudflare.com/cloudflare-one/connections/connect-networks/downloads/)

    The app finds it automatically (PATH and the usual install folders). Otherwise, set its path in the Config page.

2. Get your **tunnel token**: Cloudflare dashboard → Zero Trust → Networks → Tunnels → your tunnel → install a connector. The token is the long string after `--token` in the command shown there. Paste it in the Config page.

3. **Windows, if you used an older version of Dev App:** the tunnel used to run as a Windows service. Remove it once from an administrator terminal, otherwise it keeps a second connection running outside the app:

    ```bash
    cloudflared service uninstall
    ```

4. **macOS:** the app isn't signed by Apple. The first time, open it, then go to System Settings → Privacy & Security and click **Open Anyway**.

5. **Linux:** on desktops without a tray (e.g. stock GNOME without the AppIndicator extension), a closed window can be brought back by launching the app again.

# Requirements

- [**Node.js**](https://nodejs.org/) (version 22 or later) and [**pnpm**](https://pnpm.io/)
- [**Rust**](https://www.rust-lang.org/) (version 1.78 or later) and the Tauri CLI (`cargo install tauri-cli`)
- **Linux** only: the [Tauri system dependencies](https://v2.tauri.app/start/prerequisites/#linux)

# Installation

Simply run the installer available in the [**Releases**](https://github.com/Darco2903/dev-app/releases) section.

# Build

Install the dependencies:

```bash
pnpm install
```

Then, to build the application:

```bash
cargo tauri build
```

# Run in Development Mode

To run the application in development mode, use:

```bash
cargo tauri dev
```
