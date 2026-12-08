import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { TunnelStatus } from "@/types/bindings/TunnelStatus";

export async function start(token: string, cloudflaredPath?: string): Promise<void> {
    return invoke("tunnel_start", { token, cloudflaredPath: cloudflaredPath || null });
}

export async function stop(): Promise<void> {
    return invoke("tunnel_stop");
}

export async function status(): Promise<TunnelStatus> {
    return invoke<TunnelStatus>("tunnel_status");
}

/** cloudflared path found automatically, or null. */
export async function detectPath(): Promise<string | null> {
    return invoke<string | null>("tunnel_detect_path");
}

export async function onStatus(callback: (status: TunnelStatus) => void): Promise<UnlistenFn> {
    return listen<TunnelStatus>("tunnel-status", (event) => callback(event.payload));
}
