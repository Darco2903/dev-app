import { invoke } from "@tauri-apps/api/core";
import type { BrowserInfo } from "@/types/bindings/BrowserInfo";
import type { BrowserKind } from "@/types/bindings/BrowserKind";

/** Browsers installed on this machine. */
export async function listBrowsers(): Promise<BrowserInfo[]> {
    return invoke<BrowserInfo[]>("browser_list");
}

/** Opens https://<hostname>; Rust validates the hostname. */
export async function openInBrowser(
    kind: BrowserKind,
    isPrivate: boolean,
    hostname: string,
): Promise<void> {
    return invoke("browser_open", { kind, private: isPrivate, hostname });
}
