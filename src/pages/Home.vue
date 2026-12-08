<script setup lang="ts">
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import { useConfigStore } from "@store/config";
import { useMainStore } from "@store/main";

import CloudflaredComp from "@comp/CloudflaredComp.vue";

const { t } = useI18n();
const configStore = useConfigStore();
const mainStore = useMainStore();

// Greyed out without a token, except while cloudflared still runs: it must stay stoppable.
const locked = computed<boolean>(
    () =>
        !configStore.isTunnelConfigured &&
        !["starting", "running", "stopping"].includes(mainStore.tunnel.process.state),
);
</script>

<template>
    <div class="components max flex column align-center">
        <RouterLink v-if="!configStore.isTunnelConfigured" to="/config" class="setup-hint">
            {{ t("cloudflared.setupHint") }}
        </RouterLink>
        <CloudflaredComp ref="cloudflared" :disabled="locked" />
    </div>
</template>

<style scoped>
.components {
    & > *:not(:last-child):not(.setup-hint) {
        /* margin-bottom: 20px; */
        padding-bottom: 20px;
        border-bottom: 1px solid #aaa8;
    }

    & > [disabled="true"] {
        pointer-events: none;
        filter: opacity(0.6);
    }
}
</style>
