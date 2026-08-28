<script setup lang="ts">
import { useI18n } from 'vue-i18n';
import {
  CircleStop,
  LayoutDashboard,
  Loader2,
  Zap,
} from 'lucide-vue-next';
import type { HudModuleDefinition } from '../../modules/hudModules';

defineProps<{
  modules: readonly HudModuleDefinition[];
  runningCount: number;
  busyBatch: boolean;
}>();

const emit = defineEmits<{
  batchStart: [];
  batchStop: [];
  openHudLayout: [];
}>();

const { t } = useI18n();
</script>

<template>
  <header
    class="workbench-enter workbench-enter--header flex flex-wrap items-center justify-between gap-4 rounded-xl border border-border/70 bg-surface px-5 py-4 shadow-[0_1px_3px_rgb(0_0_0/0.03),0_4px_12px_rgb(0_0_0/0.02)]"
  >
    <!-- 左侧标题与描述 -->
    <div class="min-w-0">
      <h1 class="text-[19px] font-bold tracking-tight text-fg sm:text-[20px]">
        {{ t('home.title') }}
      </h1>
      <p class="mt-0.5 text-[12px] text-fg-secondary">
        {{ t('home.description') }}
      </p>
    </div>

    <!-- 右侧全部启动/全部停止主按钮 -->
    <div class="flex shrink-0 items-center gap-2">
      <button
        type="button"
        class="inline-flex h-9 cursor-pointer items-center gap-2 rounded-lg border border-border bg-base px-3 text-[11px] font-medium text-fg-secondary transition-[background-color,color,scale] duration-150 hover:bg-elevated hover:text-fg active:scale-[0.96]"
        @click="emit('openHudLayout')"
      >
        <LayoutDashboard class="size-3.5" aria-hidden="true" />
        <span>{{ t('home.hudLayout') }}</span>
      </button>

      <button
        v-if="runningCount > 0"
        type="button"
        class="inline-flex h-9 cursor-pointer items-center gap-2 rounded-lg border border-danger/25 bg-danger/10 px-4 text-[12px] font-semibold text-danger shadow-xs transition-[background-color,scale] duration-150 hover:bg-danger/18 active:scale-[0.96] disabled:cursor-not-allowed disabled:opacity-50"
        :disabled="busyBatch"
        @click="emit('batchStop')"
      >
        <Loader2 v-if="busyBatch" class="size-3.5 animate-spin" aria-hidden="true" />
        <CircleStop v-else class="size-3.5" aria-hidden="true" />
        <span>{{ t('home.batchStop') }}</span>
      </button>

      <button
        v-else
        type="button"
        class="inline-flex h-9 cursor-pointer items-center gap-2 rounded-lg bg-accent px-4 text-[12px] font-semibold text-white shadow-sm shadow-accent/25 transition-[background-color,scale] duration-150 hover:bg-accent-hover active:scale-[0.96] disabled:cursor-not-allowed disabled:opacity-50"
        :disabled="busyBatch"
        @click="emit('batchStart')"
      >
        <Loader2 v-if="busyBatch" class="size-3.5 animate-spin" aria-hidden="true" />
        <Zap v-else class="size-3.5" aria-hidden="true" />
        <span>{{ t('home.batchStart') }}</span>
      </button>
    </div>
  </header>
</template>
