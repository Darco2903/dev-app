<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { useI18n } from "vue-i18n";
import { wait } from "@darco2903/web-common";
import { useConfigStore } from "@store/config";
import { useMainStore } from "@store/main";
import { useNotifyStore } from "@store/ui";
import { detectPath } from "@mod/tauri/tunnel";

const { t } = useI18n();
const configStore = useConfigStore();
const mainStore = useMainStore();
const notifyStore = useNotifyStore();

const saving = ref<boolean>(false);
const detectedPath = ref<string | null>(null);

const pathPlaceholder = computed<string>(() =>
    detectedPath.value
        ? t("config.pathAuto", { path: detectedPath.value })
        : t("config.pathNotFound"),
);

const showRestartNote = computed<boolean>(
    () =>
        configStore.tunnelFieldsDirty &&
        ["starting", "running"].includes(mainStore.tunnel.process.state),
);

onMounted(async () => {
    detectedPath.value = await detectPath().catch(() => null);
});

async function onSave() {
    saving.value = true;
    const p1 = configStore
        .saveConfig()
        .then(() => {
            notifyStore.notify({
                type: "success",
                message: t("config.saveSuccess"),
                duration: 2000,
            });
        })
        .catch((err) => {
            console.error("Failed to save config:", err);
            notifyStore.notify({
                type: "error",
                message: t("config.saveError"),
                duration: 4000,
            });
        });
    await Promise.all([p1, wait(1500)]);
    saving.value = false;
}
</script>

<template>
    <div class="servers-content max">
        <h2 class="servers-title text" style="font-weight: 800">{{ t("config.title") }}</h2>

        <div class="flex col" style="gap: 20px">
            <div class="settings-container">
                <div class="settings-content flex column">
                    <div class="settings-sub setting-tunnel flex col">
                        <div class="settings-sub-title text" style="font-weight: 600">
                            {{ t("config.tunnelSection") }}
                        </div>

                        <div class="settings-sub-content">
                            <div class="flex col" style="gap: 10px">
                                <div class="flex row align-center" style="gap: 8px">
                                    <span class="input-span">{{ t("config.tunnelToken") }}</span>
                                    <input
                                        type="password"
                                        class="usr-input"
                                        v-model="configStore.tunnelToken"
                                    />
                                </div>

                                <div class="flex row align-center" style="gap: 8px">
                                    <span class="input-span">{{ t("config.cloudflaredPath") }}</span>
                                    <input
                                        type="text"
                                        class="usr-input"
                                        :placeholder="pathPlaceholder"
                                        v-model="configStore.cloudflaredPath"
                                    />
                                </div>

                                <label class="flex row align-center" style="gap: 8px">
                                    <input
                                        type="checkbox"
                                        class="usr-radio"
                                        style="appearance: none"
                                        v-model="configStore.tunnelAutoStart"
                                    />
                                    <span class="text">{{ t("config.autoStart") }}</span>
                                </label>

                                <p v-if="showRestartNote" class="note">
                                    {{ t("config.appliesOnRestart") }}
                                </p>
                            </div>
                        </div>
                    </div>
                </div>

                <div class="settings-content flex column">
                    <div class="settings-sub setting-cloudflare flex col">
                        <div class="settings-sub-title text" style="font-weight: 600">
                            {{ t("config.apiSection") }}
                        </div>

                        <div class="settings-sub-content">
                            <div class="flex col" style="gap: 10px">
                                <div class="flex row align-center" style="gap: 8px">
                                    <span class="input-span">Api Token</span>
                                    <input
                                        type="password"
                                        class="usr-input"
                                        v-model="configStore.cloudflareApiToken"
                                    />
                                </div>

                                <div class="flex row align-center" style="gap: 8px">
                                    <span class="input-span">Zone ID</span>
                                    <input
                                        type="password"
                                        class="usr-input"
                                        v-model="configStore.cloudflareZoneId"
                                    />
                                </div>
                            </div>
                        </div>
                    </div>
                </div>
            </div>

            <div class="flex row" style="gap: 14px; padding-left: 20px">
                <button
                    class="usr-btn"
                    :disabled="saving || !configStore.isDirty"
                    @click="configStore.resetToSaved"
                >
                    {{ t("config.cancelButton") }}
                </button>

                <button class="usr-btn" :disabled="saving || !configStore.isDirty" @click="onSave">
                    {{ t("config.saveButton") }}
                </button>
            </div>
        </div>
    </div>
</template>

<style scoped>
.settings-content {
    gap: 30px;
    margin-top: 20px;
    padding: 10px 20px;
}

.settings-sub {
    gap: 10px;
}

.input-span {
    width: 110px;
}

.note {
    margin: 0;
    font-size: 0.85em;
    color: var(--text-muted);
}
</style>
