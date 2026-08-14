<script setup lang="ts">
import { computed } from 'vue';
import { useI18n } from 'vue-i18n';
import {
  Eraser,
  Loader2,
  Play,
  Settings2,
  Square,
} from 'lucide-vue-next';
import {
  type HudModuleDefinition,
  type HudModuleId,
} from '../../modules/hudModules';

const props = defineProps<{
  module: HudModuleDefinition;
}>();

const emit = defineEmits<{
  open: [id: HudModuleId];
  toggle: [module: HudModuleDefinition];
  clear: [module: HudModuleDefinition];
}>();

const { t } = useI18n();

const hasData = computed(() => props.module.data?.hasData.value ?? false);
const dataBusy = computed(() => props.module.data?.busy.value ?? false);
const isListening = computed(() => props.module.controller.listening.value);
const isBusy = computed(() => props.module.controller.busy.value);
const errorMsg = computed(() => props.module.controller.error.value);

const primaryLabel = computed(() => {
  if (props.module.controller.status.value === 'starting') return t('home.start');
  if (props.module.controller.status.value === 'stopping') return t('home.stop');
  if (isListening.value) return t('home.stop');
  return t('home.start');
});
</script>

<template>
  <article
    class="hud-module-card flex w-full flex-col overflow-hidden rounded-xl border border-black/6 bg-surface p-3.5 shadow-[0_1px_3px_rgb(0_0_0/0.03),0_4px_12px_rgb(0_0_0/0.02)] transition-all duration-200 hover:border-accent/30 sm:w-89"
  >
    <!-- 卡片头部：图标 + 标题 + 分类与运行状态 -->
    <div class="flex items-center justify-between gap-2.5 pb-3">
      <div class="flex min-w-0 items-center gap-2.5">
        <div
          class="flex size-8 shrink-0 items-center justify-center rounded-lg transition-colors"
          :class="
            isListening
              ? 'bg-emerald-500/12 text-emerald-600 shadow-[inset_0_0_0_1px_rgb(16_185_129/0.25)]'
              : 'bg-accent/10 text-accent shadow-[inset_0_0_0_1px_rgb(59_130_246/0.15)]'
          "
        >
          <component :is="module.icon" class="size-4" aria-hidden="true" />
        </div>

        <div class="min-w-0">
          <div class="flex items-center gap-1.5">
            <h2 class="truncate text-[14px] font-bold text-fg">{{ t(module.titleKey) }}</h2>
            <span
              v-if="isListening"
              class="inline-flex shrink-0 items-center rounded-md bg-emerald-500/12 px-1.5 py-0.5 text-[9px] font-semibold tracking-wide text-emerald-700"
            >
              {{ t('home.status.running') }}
            </span>
          </div>
          <p
            class="truncate text-[10px] leading-tight"
            :class="errorMsg ? 'font-medium text-danger' : 'text-fg-muted'"
            :title="errorMsg ?? t(module.descriptionKey)"
          >
            {{ errorMsg ?? t(module.descriptionKey) }}
          </p>
        </div>
      </div>

      <!-- 运行状态微光指示点 -->
      <div class="flex shrink-0 items-center pr-0.5">
        <span
          class="size-2 rounded-full transition-colors"
          :class="isListening ? 'animate-pulse bg-emerald-500 shadow-[0_0_8px_rgb(16_185_129/0.6)]' : 'bg-fg-muted/40'"
          :title="isListening ? t('home.status.running') : t('home.status.idle')"
        />
      </div>
    </div>

    <!-- 战术预览视窗 (点击直接直达 HUD 详情配置) -->
    <div
      role="button"
      tabindex="0"
      class="group/stage relative h-40 w-full min-h-0 min-w-0 cursor-pointer overflow-hidden rounded-lg bg-base shadow-[inset_0_0_0_1px_rgb(0_0_0/0.08)] transition-all duration-150 hover:ring-2 hover:ring-accent/40 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent/60"
      :title="t('home.openHud')"
      :aria-label="t('home.openHud')"
      @click="emit('open', module.id)"
      @keydown.enter.space.prevent="emit('open', module.id)"
    >
      <component
        :is="module.preview"
        v-if="module.preview"
        class="h-full w-full pointer-events-none"
        v-bind="module.previewAdapter?.props.value ?? {}"
      />
      <div v-else class="flex h-full w-full items-center justify-center bg-base text-fg-muted">
        <component :is="module.icon" class="size-8 opacity-30" aria-hidden="true" />
      </div>

      <!-- 悬浮设置提示标签 -->
      <div
        class="pointer-events-none absolute bottom-2 right-2 z-20 flex items-center gap-1 rounded-md bg-black/55 px-2 py-0.5 text-[10px] font-medium text-white opacity-0 shadow-sm backdrop-blur-xs transition-opacity duration-150 group-hover/stage:opacity-100"
      >
        <Settings2 class="size-3" aria-hidden="true" />
        <span>{{ t('home.openHud') }}</span>
      </div>
    </div>

    <!-- 底部操作栏：主操作略宽，设置与清除等宽成组 -->
    <div class="mt-3 grid grid-cols-[minmax(0,7fr)_minmax(0,3fr)_minmax(0,3fr)] gap-1.5 pt-0.5">
      <button
        type="button"
        class="inline-flex h-8 min-w-0 cursor-pointer items-center justify-center gap-1.5 rounded-lg px-2 text-[11px] font-semibold whitespace-nowrap transition-[background-color,color,box-shadow,scale] duration-150 active:enabled:scale-[0.96] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent/35 disabled:cursor-not-allowed disabled:opacity-50"
        :class="
          isListening
            ? 'border border-danger/25 bg-danger/10 text-danger shadow-xs hover:bg-danger/18'
            : 'bg-accent text-white shadow-sm shadow-accent/20 hover:bg-accent-hover'
        "
        :disabled="isBusy"
        @click="emit('toggle', module)"
      >
        <Loader2 v-if="isBusy" class="size-3 shrink-0 animate-spin" aria-hidden="true" />
        <Square v-else-if="isListening" class="size-2.5 shrink-0 fill-current" aria-hidden="true" />
        <Play v-else class="size-3 shrink-0 translate-x-px fill-current" aria-hidden="true" />
        <span class="truncate">{{ primaryLabel }}</span>
      </button>

      <button
        type="button"
        class="inline-flex h-8 min-w-0 cursor-pointer items-center justify-center gap-1 rounded-lg border border-border/70 bg-base px-2 text-[11px] font-medium text-fg-secondary whitespace-nowrap transition-[background-color,color,border-color,scale] duration-150 hover:border-accent/30 hover:bg-surface hover:text-fg active:scale-[0.96] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent/35"
        @click="emit('open', module.id)"
      >
        <Settings2 class="size-3 shrink-0" aria-hidden="true" />
        <span class="truncate">{{ t('home.openHud') }}</span>
      </button>

      <button
        type="button"
        class="inline-flex h-8 min-w-0 cursor-pointer items-center justify-center gap-1 rounded-lg border border-border/70 bg-base px-2 text-[11px] font-medium text-fg-secondary whitespace-nowrap transition-[background-color,color,border-color,scale] duration-150 hover:border-danger/30 hover:bg-danger/8 hover:text-danger active:enabled:scale-[0.96] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-danger/25 disabled:cursor-not-allowed disabled:opacity-40"
        :disabled="!hasData || dataBusy || !module.data"
        :aria-label="t('home.clearData')"
        :title="t('home.clearData')"
        @click="emit('clear', module)"
      >
        <Loader2 v-if="dataBusy" class="size-3 shrink-0 animate-spin" aria-hidden="true" />
        <Eraser v-else class="size-3 shrink-0" aria-hidden="true" />
        <span class="truncate">{{ t('home.clear') }}</span>
      </button>
    </div>
  </article>
</template>
