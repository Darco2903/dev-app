import { computed, readonly, ref, watch } from "vue";
import { defineStore } from "pinia";
import { settings } from "@mod/settings";
import { init_cloudflare, unset_cloudflare } from "@mod/tauri/cloudflare";
import { useMainStore } from "./main";
import { CLOUDFLARE_API_TOKEN, CLOUDFLARE_ZONE_ID } from "@mod/consts";

export const useConfigStore = defineStore("config", () => {
    const configLoaded = ref<boolean>(false);
    const configError = ref<boolean>(false);

    const cloudflareApiToken = ref<string>("");
    const cloudflareZoneId = ref<string>("");

    const cloudflareApiTokenOld = ref<string>("");
    const cloudflareZoneIdOld = ref<string>("");

    const mainStore = useMainStore();

    const isDirty = computed<boolean>(() => {
        return (
            cloudflareApiToken.value !== cloudflareApiTokenOld.value ||
            cloudflareZoneId.value !== cloudflareZoneIdOld.value
        );
    });

    const isConfigured = computed<boolean>(() => {
        return cloudflareApiToken.value.length > 0 && cloudflareZoneId.value.length > 0;
    });

    const isOk = computed<boolean>(() => {
        return configLoaded.value && !configError.value && isConfigured.value;
    });

    async function loadConfig(): Promise<void> {
        if (!isConfigured.value) {
            throw new Error("Configuration is incomplete.");
        }

        console.log("Loading config...");
        configLoaded.value = false;
        configError.value = false;

        await init_cloudflare(cloudflareApiToken.value, cloudflareZoneId.value);

        configLoaded.value = true;
        console.log("Config loaded.");

        await mainStore.preload2();
        console.log("Preload complete.");
    }

    async function unsetConfig(): Promise<void> {
        console.log("Unsetting config...");
        configLoaded.value = false;
        configError.value = false;

        await unset_cloudflare();
        console.log("Config unset.");
    }

    function updateOlds() {
        cloudflareApiTokenOld.value = cloudflareApiToken.value;
        cloudflareZoneIdOld.value = cloudflareZoneId.value;
    }

    function resetToOlds() {
        cloudflareApiToken.value = cloudflareApiTokenOld.value;
        cloudflareZoneId.value = cloudflareZoneIdOld.value;
    }

    async function init() {
        await Promise.all([
            settings.get<string>(CLOUDFLARE_API_TOKEN).then((res) => {
                if (res !== undefined) {
                    cloudflareApiToken.value = res;
                }
            }),

            settings.get<string>(CLOUDFLARE_ZONE_ID).then((res) => {
                if (res !== undefined) {
                    cloudflareZoneId.value = res;
                }
            }),
        ]);

        updateOlds();
    }

    async function saveConfig() {
        const ps: Promise<void>[] = [];

        if (cloudflareApiToken.value.length > 0) {
            ps.push(settings.set(CLOUDFLARE_API_TOKEN, cloudflareApiToken.value));
        } else {
            ps.push(settings.delete(CLOUDFLARE_API_TOKEN).then(() => undefined));
        }

        if (cloudflareZoneId.value.length > 0) {
            ps.push(settings.set(CLOUDFLARE_ZONE_ID, cloudflareZoneId.value));
        } else {
            ps.push(settings.delete(CLOUDFLARE_ZONE_ID).then(() => undefined));
        }

        await Promise.all(ps);
        await Promise.all([
            settings.save(),
            (isConfigured.value ? loadConfig() : unsetConfig()).catch((err) => {
                console.error("Error applying configuration:", err);
                configError.value = true;
            }),
        ]);

        updateOlds();
    }

    return {
        // states
        cloudflareApiToken,
        cloudflareZoneId,
        isDirty: readonly(isDirty),
        configLoaded: readonly(configLoaded),
        configError,
        isConfigured: readonly(isConfigured),
        isOk: readonly(isOk),

        // actions
        init,
        loadConfig,
        saveConfig,
        unsetConfig,
        
        resetToOlds,
    };
});
