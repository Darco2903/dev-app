<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { useMainStore } from "@store/main";
import { useNotifyStore } from "@store/ui";

const { t } = useI18n();
const mainStore = useMainStore();
const notifyStore = useNotifyStore();

const busy = ref<boolean>(false);

const process = computed(() => mainStore.tunnel.process);
const tunnel = computed(() => mainStore.tunnel.tunnel);

const canStart = computed<boolean>(
    () => !busy.value && ["stopped", "error", "not_found"].includes(process.value.state),
);
const canStop = computed<boolean>(
    () => !busy.value && ["starting", "running"].includes(process.value.state),
);

// e.g. a wrong token: cloudflared keeps retrying and only logs why.
const tunnelError = computed<string | null>(() => mainStore.tunnel.last_error);

const errorMessage = computed<string | null>(() =>
    process.value.state === "error" ? process.value.message : null,
);

const processLabel = computed<string>(() => t(`cloudflared.processState.${process.value.state}`));
const tunnelLabel = computed<string>(() =>
    tunnel.value.state === "connected"
        ? t("cloudflared.tunnelState.connected", { n: tunnel.value.connections })
        : t(`cloudflared.tunnelState.${tunnel.value.state}`),
);

type Dot = "ok" | "pending" | "bad" | "off";
const processDot = computed<Dot>(() => {
    switch (process.value.state) {
        case "running":
            return "ok";
        case "starting":
        case "stopping":
            return "pending";
        case "error":
        case "not_found":
            return "bad";
        default:
            return "off";
    }
});
const tunnelDot = computed<Dot>(() => {
    switch (tunnel.value.state) {
        case "connected":
            return "ok";
        case "connecting":
            return "pending";
        case "disconnected":
            return "bad";
        default:
            return "off";
    }
});

watch(errorMessage, (message) => {
    if (message) {
        notifyStore.notify({ type: "error", message: t("cloudflared.errorToast", { message }) });
    }
});

async function run(action: () => Promise<void>): Promise<void> {
    busy.value = true;
    try {
        await action();
    } catch (err) {
        console.error("Tunnel action failed:", err);
        notifyStore.notify({ type: "error", message: t("cloudflared.errorToast", { message: String(err) }) });
    } finally {
        busy.value = false;
    }
}
</script>

<template>
    <div class="cloudflared-container">
        <h2 class="text">{{ t("cloudflared.title") }}</h2>

        <div class="content">
            <div class="status-row">
                <span class="status-label text">{{ t("cloudflared.process") }}</span>
                <span class="dot" :class="processDot"></span>
                <span class="status-value text">{{ processLabel }}</span>
                <div class="buttons">
                    <button class="usr-btn" :disabled="!canStop" @click="run(mainStore.stopTunnel)">
                        {{ t("cloudflared.stopTunnel") }}
                    </button>
                    <button class="usr-btn" :disabled="!canStart" @click="run(mainStore.startTunnel)">
                        {{ t("cloudflared.startTunnel") }}
                    </button>
                </div>
            </div>

            <p v-if="errorMessage" class="error-message">{{ errorMessage }}</p>

            <div v-if="tunnel.state !== 'none'" class="status-row">
                <span class="status-label text">{{ t("cloudflared.tunnel") }}</span>
                <span class="dot" :class="tunnelDot"></span>
                <span class="status-value text">{{ tunnelLabel }}</span>
            </div>

            <p v-if="tunnel.state !== 'none' && tunnelError" class="error-message">{{ tunnelError }}</p>
        </div>
    </div>
</template>

<style scoped>
.cloudflared-container {
    width: 100%;
}

.content {
    display: flex;
    flex-direction: column;
    gap: 12px;
}

.status-row {
    display: flex;
    flex-direction: row;
    align-items: center;
    gap: 10px;
    min-height: 36px;
}

.status-label {
    width: 80px;
    font-weight: 600;
}

.status-value {
    flex: 1;
    font-weight: 500;
}

.buttons {
    display: flex;
    gap: 10px;
}

.dot {
    width: 10px;
    height: 10px;
    border-radius: 50%;
    flex-shrink: 0;

    &.ok {
        background-color: var(--color-success);
    }
    &.pending {
        background-color: var(--color-warning);
    }
    &.bad {
        background-color: var(--color-error);
    }
    &.off {
        background-color: var(--text-muted);
    }
}

.error-message {
    margin: 0 0 0 90px;
    color: var(--color-error);
    font-size: 0.9em;
    user-select: text;
    word-break: break-word;
}
</style>
