import type { Cloudflared } from "../types/Cloudflared";

export default {
    title: "Cloudflared Tunnel",
    startTunnel: "Start Tunnel",
    stopTunnel: "Stop Tunnel",
    process: "Process",
    tunnel: "Tunnel",
    processState: {
        stopped: "Stopped",
        starting: "Starting…",
        running: "Running",
        stopping: "Stopping…",
        not_found: "cloudflared not found: install it or set its path in Config",
        error: "Error",
    },
    tunnelState: {
        none: "",
        connecting: "Connecting…",
        connected: "Connected ({n})",
        disconnected: "Disconnected",
    },
    errorToast: "Tunnel error: {message}",
    setupHint: "Add your tunnel token in Config to start the tunnel",
} satisfies Cloudflared;
