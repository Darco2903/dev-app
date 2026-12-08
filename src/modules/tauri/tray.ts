import { invoke } from "@tauri-apps/api/core";

export async function setTrayLabels(show: string, quit: string): Promise<void> {
    return invoke("tray_set_labels", { show, quit });
}
