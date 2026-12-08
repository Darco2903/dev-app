<script setup lang="ts">
import { computed, onBeforeMount, ref } from "vue";
import { useI18n } from "vue-i18n";
import { wait } from "@darco2903/web-common";
import { writeText } from "@tauri-apps/plugin-clipboard-manager";
import { useMainStore } from "@store/main";
import { useConfigStore } from "@store/config";
import { useNotifyStore } from "@store/ui";
import { settings } from "@mod/settings";
import { listBrowsers, openInBrowser } from "@mod/tauri/browser";
import type { BrowserInfo } from "@/types/bindings/BrowserInfo";
import type { BrowserKind } from "@/types/bindings/BrowserKind";

import Copy1 from "@icons/copy-1.svg";

const { t } = useI18n();
const mainStore = useMainStore();
const configStore = useConfigStore();
const notifyStore = useNotifyStore();

const refreshBusy = ref<boolean>(false);
const inPrivate = ref<boolean>(true);
const browsers = ref<BrowserInfo[]>([]);
const browser = ref<BrowserKind | null>(null);

const privateAvailable = computed<boolean>(
    () => browsers.value.find((b) => b.kind === browser.value)?.supports_private ?? true,
);

async function refreshRecordList(): Promise<void> {
    refreshBusy.value = true;
    await Promise.all([
        //
        mainStore.updateDnsRecords(),
        wait(1000),
    ]);
    refreshBusy.value = false;
}

async function saveInPrivate(): Promise<void> {
    await settings.set("inPrivateMode", inPrivate.value);
}

async function saveBrowser(): Promise<void> {
    if (browser.value) {
        await settings.set("preferredBrowser", browser.value);
    }
}

async function onDnsNameClick(name: string): Promise<void> {
    if (!browser.value) return;
    try {
        await openInBrowser(browser.value, inPrivate.value && privateAvailable.value, name);
    } catch (err) {
        notifyStore.notify({ type: "error", message: t("dns.openError", { name, error: String(err) }) });
    }
}

async function onCopy(name: string): Promise<void> {
    try {
        await writeText(name);
        notifyStore.notify({ type: "success", message: t("dns.copied", { name }), duration: 2000 });
    } catch (err) {
        console.error("Failed to copy:", err);
    }
}

onBeforeMount(async () => {
    const [list, savedPrivate, savedBrowser] = await Promise.all([
        listBrowsers().catch(() => [] as BrowserInfo[]),
        settings.get<boolean>("inPrivateMode"),
        settings.get<string>("preferredBrowser"),
    ]);
    browsers.value = list;
    if (savedPrivate !== undefined) inPrivate.value = savedPrivate;
    // The saved browser may not be installed here (e.g. settings from another machine).
    browser.value = list.find((b) => b.kind === savedBrowser)?.kind ?? list[0]?.kind ?? null;
});
</script>

<template>
    <div class="dns-container">
        <h2 class="dns-title text" style="font-weight: 800">{{ t("dns.title") }}</h2>

        <RouterLink v-if="!configStore.isDnsConfigured" to="/config" class="setup-hint">
            {{ t("dns.setupHint") }}
        </RouterLink>

        <div class="content" :disabled="!configStore.isDnsOk">
            <div class="container flex row align-center" style="gap: 20px">
                <button class="usr-btn" @click="refreshRecordList" :disabled="refreshBusy">
                    {{ t("common.refresh.refresh") }}
                </button>

                <select class="settings-select usr-select" v-model="browser" @change="saveBrowser">
                    <option v-for="brw in browsers" :key="brw.kind" :value="brw.kind">
                        {{ brw.kind }}
                    </option>
                </select>

                <label class="flex row" style="gap: 8px" :class="{ unavailable: !privateAvailable }">
                    <input
                        type="checkbox"
                        class="usr-radio"
                        v-model="inPrivate"
                        :disabled="!privateAvailable"
                        @change="saveInPrivate"
                        style="appearance: none"
                    />
                    <div class="text">{{ t("dns.inPrivate") }}</div>
                </label>
            </div>

            <p v-if="!privateAvailable" class="note">{{ t("dns.privateUnavailable") }}</p>

            <div class="container">
                <table class="dns-table usr-table">
                    <thead>
                        <tr>
                            <th>{{ t("dns.table.name") }}</th>
                        </tr>
                    </thead>
                    <tbody>
                        <tr v-for="record in mainStore.dnsRecords" :key="record.id">
                            <td class="dns-record flex row align-center space-between">
                                <div class="dns-record-name" @click="onDnsNameClick(record.name)">
                                    {{ record.name }}
                                </div>
                                <Copy1 class="copy-icon" @click="onCopy(record.name)" />
                            </td>
                        </tr>
                    </tbody>
                </table>
            </div>
        </div>
    </div>
</template>

<style scoped>
.unavailable {
    opacity: 0.5;
}

.note {
    margin: 8px 0 0;
    font-size: 0.85em;
    color: var(--text-muted);
}

.content {
    &[disabled="true"] {
        pointer-events: none;
        filter: opacity(0.6);
    }
}

.container {
    margin-top: 16px;
    max-height: 340px;
    overflow-y: auto;
}

.dns-table {
    td {
        padding: 8px 8px;
    }
}

.dns-record {
    &:hover {
        background-color: var(--hover);
    }
}

.dns-record-name {
    cursor: pointer;

    &:hover {
        color: var(--color-primary);
        text-decoration: underline;
    }

    &:active {
        filter: brightness(0.8);
    }
}

.copy-icon {
    width: 20px;
    height: 20px;
    padding: 6px;
    background-color: var(--bg-card);
    border-radius: 8px;
    cursor: pointer;
    transition: all 0.1s ease-in-out;

    &:hover {
        color: var(--color-primary);
        transform: translateY(-1px);
        box-shadow: 0 4px 10px var(--box-shadow);
    }

    &:active {
        transform: translateY(1px);
    }
}
</style>
