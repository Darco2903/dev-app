import { computed, readonly, ref } from "vue";
import { defineStore } from "pinia";
import { settings } from "@mod/settings";
import { init_cloudflare, unset_cloudflare } from "@mod/tauri/cloudflare";
import { useMainStore } from "./main";
import {
    CLOUDFLARE_API_TOKEN,
    CLOUDFLARE_ZONE_ID,
    TUNNEL_AUTO_START,
    TUNNEL_CLOUDFLARED_PATH,
    TUNNEL_TOKEN,
} from "@mod/consts";

type SavedConfig = {
    cloudflareApiToken: string;
    cloudflareZoneId: string;
    tunnelToken: string;
    cloudflaredPath: string;
    tunnelAutoStart: boolean;
};

async function setOrDelete(key: string, value: string): Promise<void> {
    if (value.length > 0) {
        await settings.set(key, value);
    } else {
        await settings.delete(key);
    }
}

export const useConfigStore = defineStore("config", () => {
    const configLoaded = ref<boolean>(false);
    const configError = ref<boolean>(false);

    // Values being edited on the Config page.
    const cloudflareApiToken = ref<string>("");
    const cloudflareZoneId = ref<string>("");
    const tunnelToken = ref<string>("");
    const cloudflaredPath = ref<string>("");
    const tunnelAutoStart = ref<boolean>(false);

    // Values as last loaded or saved; the rest of the app uses these.
    const saved = ref<SavedConfig>({
        cloudflareApiToken: "",
        cloudflareZoneId: "",
        tunnelToken: "",
        cloudflaredPath: "",
        tunnelAutoStart: false,
    });

    const mainStore = useMainStore();

    const tunnelFieldsDirty = computed<boolean>(
        () =>
            tunnelToken.value !== saved.value.tunnelToken ||
            cloudflaredPath.value !== saved.value.cloudflaredPath,
    );

    const dnsFieldsDirty = computed<boolean>(
        () =>
            cloudflareApiToken.value !== saved.value.cloudflareApiToken ||
            cloudflareZoneId.value !== saved.value.cloudflareZoneId,
    );

    const isDirty = computed<boolean>(
        () =>
            tunnelFieldsDirty.value ||
            dnsFieldsDirty.value ||
            tunnelAutoStart.value !== saved.value.tunnelAutoStart,
    );

    const isTunnelConfigured = computed<boolean>(() => saved.value.tunnelToken.length > 0);

    const isDnsConfigured = computed<boolean>(
        () => saved.value.cloudflareApiToken.length > 0 && saved.value.cloudflareZoneId.length > 0,
    );

    const isDnsOk = computed<boolean>(
        () => configLoaded.value && !configError.value && isDnsConfigured.value,
    );

    /** Applies the saved DNS settings to the Rust side. Throws if Cloudflare can't be set up. */
    async function loadConfig(): Promise<void> {
        configLoaded.value = false;
        configError.value = false;

        if (!isDnsConfigured.value) {
            await unset_cloudflare();
            return;
        }

        try {
            await init_cloudflare(saved.value.cloudflareApiToken, saved.value.cloudflareZoneId);
        } catch (err) {
            configError.value = true;
            throw err;
        }

        configLoaded.value = true;
        await mainStore.updateDnsRecords();
    }

    function updateSaved() {
        saved.value = {
            cloudflareApiToken: cloudflareApiToken.value,
            cloudflareZoneId: cloudflareZoneId.value,
            tunnelToken: tunnelToken.value,
            cloudflaredPath: cloudflaredPath.value,
            tunnelAutoStart: tunnelAutoStart.value,
        };
    }

    function resetToSaved() {
        cloudflareApiToken.value = saved.value.cloudflareApiToken;
        cloudflareZoneId.value = saved.value.cloudflareZoneId;
        tunnelToken.value = saved.value.tunnelToken;
        cloudflaredPath.value = saved.value.cloudflaredPath;
        tunnelAutoStart.value = saved.value.tunnelAutoStart;
    }

    async function init() {
        const [apiToken, zoneId, token, path, autoStart] = await Promise.all([
            settings.get<string>(CLOUDFLARE_API_TOKEN),
            settings.get<string>(CLOUDFLARE_ZONE_ID),
            settings.get<string>(TUNNEL_TOKEN),
            settings.get<string>(TUNNEL_CLOUDFLARED_PATH),
            settings.get<boolean>(TUNNEL_AUTO_START),
        ]);
        cloudflareApiToken.value = apiToken ?? "";
        cloudflareZoneId.value = zoneId ?? "";
        tunnelToken.value = token ?? "";
        cloudflaredPath.value = path ?? "";
        tunnelAutoStart.value = autoStart ?? false;
        updateSaved();
    }

    /** Saves every field, then re-applies the DNS settings if they changed. Throws if applying fails. */
    async function saveConfig() {
        cloudflareApiToken.value = cloudflareApiToken.value.trim();
        cloudflareZoneId.value = cloudflareZoneId.value.trim();
        tunnelToken.value = tunnelToken.value.trim();
        cloudflaredPath.value = cloudflaredPath.value.trim();

        await Promise.all([
            setOrDelete(CLOUDFLARE_API_TOKEN, cloudflareApiToken.value),
            setOrDelete(CLOUDFLARE_ZONE_ID, cloudflareZoneId.value),
            setOrDelete(TUNNEL_TOKEN, tunnelToken.value),
            setOrDelete(TUNNEL_CLOUDFLARED_PATH, cloudflaredPath.value),
            settings.set(TUNNEL_AUTO_START, tunnelAutoStart.value),
        ]);
        await settings.save();

        const reapplyDns = dnsFieldsDirty.value || !isDnsOk.value;
        updateSaved();
        if (reapplyDns) {
            await loadConfig();
        }
    }

    return {
        // states
        cloudflareApiToken,
        cloudflareZoneId,
        tunnelToken,
        cloudflaredPath,
        tunnelAutoStart,
        saved: readonly(saved),
        isDirty: readonly(isDirty),
        tunnelFieldsDirty: readonly(tunnelFieldsDirty),
        configLoaded: readonly(configLoaded),
        configError: readonly(configError),
        isTunnelConfigured: readonly(isTunnelConfigured),
        isDnsConfigured: readonly(isDnsConfigured),
        isDnsOk: readonly(isDnsOk),

        // actions
        init,
        loadConfig,
        saveConfig,
        resetToSaved,
    };
});
