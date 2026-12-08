import type { Config } from "../types/Config";

export default {
    title: "Configuration",
    saveButton: "Save",
    cancelButton: "Cancel",
    saveSuccess: "Configuration saved",
    saveError: "Failed to save configuration",
    tunnelSection: "Tunnel",
    tunnelToken: "Tunnel token",
    cloudflaredPath: "cloudflared path",
    pathAuto: "Auto: {path}",
    pathNotFound: "Not found",
    autoStart: "Start the tunnel when the app opens",
    appliesOnRestart: "Applies the next time the tunnel starts",
    apiSection: "Cloudflare API (DNS)",
} satisfies Config;
