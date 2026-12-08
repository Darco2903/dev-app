<script setup lang="ts">
import { ref, onMounted, watch, onBeforeMount } from "vue";
import { RouterView, useRouter } from "vue-router";
import { useI18n } from "vue-i18n";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { wait } from "@darco2903/web-common";
import { useMainStore } from "@store/main";
import { useConfigStore } from "@store/config";
import { useUIStore } from "@store/ui";
import { settings } from "@mod/settings";
import { setTrayLabels } from "@mod/tauri/tray";

import SpinnerLoader from "@comp/SpinnerLoader.vue";
import Confirm from "@comp/ui/Confirm.vue";
import NotifyContainer from "@comp/ui/NotifyContainer.vue";

const router = useRouter();
const mainStore = useMainStore();
const configStore = useConfigStore();
const ui = useUIStore();
const { t, locale } = useI18n();

const preLoad = ref<boolean>(false);

watch(
    () => router.currentRoute.value.path,
    async (newPath) => {
        await settings.set("lastPage", newPath);
    },
);

onBeforeMount(async () => {
    const lastPage = (await settings.get("lastPage")) as string | null;
    if (lastPage && lastPage !== router.currentRoute.value.path) {
        router.replace(lastPage);
    }
});

// Tray menu labels follow the app language.
watch(
    locale,
    () => {
        setTrayLabels(t("common.tray.show"), t("common.tray.quit")).catch((e) =>
            console.error("Failed to set tray labels:", e),
        );
    },
    { immediate: true },
);

async function initConfig(): Promise<void> {
    await configStore.init();
    if (!configStore.isTunnelConfigured && !configStore.isDnsConfigured) {
        router.replace("/config");
    }

    await mainStore.initTunnel();
    if (configStore.saved.tunnelAutoStart && configStore.isTunnelConfigured) {
        await mainStore.startTunnel().catch((e) => console.error("Tunnel auto-start failed:", e));
    }

    await configStore.loadConfig().catch((e) => {
        console.error("Error applying the DNS configuration:", e);
        router.replace("/config");
    });
}

onMounted(async () => {
    const p1 = mainStore.preload();
    const p2 = initConfig().catch((e) => {
        console.error("Error during config initialization:", e);
        router.replace("/config");
    });
    const p3 = wait(1500);
    await Promise.all([p1, p2, p3]);
    preLoad.value = true;
});

// The window starts hidden (no flash of an empty window); show it once the app is mounted.
onMounted(() => {
    getCurrentWindow()
        .show()
        .catch((e) => console.error("Failed to show the window:", e));
});
</script>

<template>
    <div class="drag-strip" data-tauri-drag-region></div>
    <div class="app-container flex col center">
        <div>
            <SpinnerLoader class="loading" size="100px" v-show="!preLoad" />
        </div>

        <Confirm />
        <NotifyContainer />

        <RouterView class="components" :ready="preLoad" :inert="ui.isBodyInert()" />
    </div>
</template>

<style>
/* Lets the window be moved by dragging its top edge. */
.drag-strip {
    position: fixed;
    top: 0;
    left: 0;
    right: 0;
    height: 28px;
    z-index: 10;
}

.app-container {
    -webkit-font-smoothing: antialiased;
    -moz-osx-font-smoothing: grayscale;
    color: #eee;
    /* margin-top: 40px; */
    margin: 40px;
}

.loading {
    position: absolute;
    top: 50%;
    left: 50%;
    transform: translate(-50%, -50%);
    z-index: 1000;
    text-align: center;
}

.components {
    width: 100%;
    filter: none;
    transition: filter 0.3s ease-in-out;
}

.components[ready="false"] {
    filter: blur(2px);
    pointer-events: none;
}
</style>
