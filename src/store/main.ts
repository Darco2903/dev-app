import { readonly, ref, watch } from "vue";
import { defineStore } from "pinia";
import type { UnlistenFn } from "@tauri-apps/api/event";
import { getLocale, Locale } from "@loc";
import type { DnsRecordType } from "@/types/bindings/DnsRecordType";
import type { TunnelStatus } from "@/types/bindings/TunnelStatus";
import { dns_list_dev } from "@mod/tauri/cloudflare";
import * as tunnelApi from "@mod/tauri/tunnel";
import { getTheme, setTheme, Theme } from "@mod/themes";
import { useConfigStore } from "./config";

export const useMainStore = defineStore("main", () => {
    const preloading = ref<boolean>(true);
    const theme = ref<Theme>(Theme.SYSTEM);
    const language = ref<Locale>(Locale.EN);
    const tunnel = ref<TunnelStatus>({
        process: { state: "stopped" },
        tunnel: { state: "none" },
        last_error: null,
    });
    const dnsRecords = ref<DnsRecordType[]>([]);

    const configStore = useConfigStore();
    let unlistenTunnel: UnlistenFn | null = null;

    watch(
        () => configStore.isDnsOk,
        (isDnsOk) => {
            if (!isDnsOk) {
                dnsRecords.value = [];
            }
        },
    );

    async function preload() {
        language.value = getLocale();
        const t = await getTheme();
        setTheme(t);
        theme.value = t;
        preloading.value = false;
    }

    /** Follows the tunnel status pushed by Rust. */
    async function initTunnel() {
        if (!unlistenTunnel) {
            unlistenTunnel = await tunnelApi.onStatus((status) => {
                tunnel.value = status;
            });
        }
        tunnel.value = await tunnelApi.status();
    }

    /** Starts cloudflared with the saved tunnel settings. */
    async function startTunnel() {
        await tunnelApi.start(configStore.saved.tunnelToken, configStore.saved.cloudflaredPath);
    }

    async function stopTunnel() {
        await tunnelApi.stop();
    }

    async function updateDnsRecords() {
        dnsRecords.value = await dns_list_dev().catch(() => []);
    }

    return {
        // state
        preloading: readonly(preloading),
        theme,
        language,
        tunnel: readonly(tunnel),
        dnsRecords: readonly(dnsRecords),

        // actions
        preload,
        initTunnel,
        startTunnel,
        stopTunnel,
        updateDnsRecords,
    };
});
