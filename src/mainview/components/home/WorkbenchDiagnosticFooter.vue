<script setup lang="ts">
import { computed, ref } from 'vue';
import { useI18n } from 'vue-i18n';
import {
  AppWindow,
  ChevronRight,
  Filter,
  Keyboard,
  Monitor,
  ShieldAlert,
  SlidersHorizontal,
} from 'lucide-vue-next';
import type { GameDisplayMode } from '../../composables/useHudEnvironmentState';
import {
  counterStrafingRuntimeSettings,
  toggleGsiEnhancementEnabled,
} from '../../composables/useCounterStrafingRuntimeState';

const props = defineProps<{
  gameDisplayMode: GameDisplayMode | null;
  inputListenNeedsAdmin?: boolean;
}>();

const emit = defineEmits<{
  openDisplaySettings: [];
}>();

const { t } = useI18n();
const toggleBusy = ref(false);

const filterEnabled = computed(() => {
  return counterStrafingRuntimeSettings.value.gsiEnhancementEnabled;
});

const displayModeText = computed(() => {
  if (props.gameDisplayMode === 'exclusiveFullscreen') return t('hudEnvironment.fullscreen');
  if (props.gameDisplayMode === 'windowed') return t('hudEnvironment.windowed');
  return t('home.displayModeUnset');
});

const displayModeIcon = computed(() => {
  if (props.gameDisplayMode === 'exclusiveFullscreen') return Monitor;
  if (props.gameDisplayMode === 'windowed') return AppWindow;
  return SlidersHorizontal;
});

async function handleToggleFilter() {
  if (toggleBusy.value) return;
  toggleBusy.value = true;
  try {
    await toggleGsiEnhancementEnabled();
  } finally {
    toggleBusy.value = false;
  }
}

</script>

<template>
  <footer
    class="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-black/6 bg-surface px-3.5 py-2 text-[12px] shadow-[0_1px_3px_rgb(0_0_0/0.03),0_4px_12px_rgb(0_0_0/0.02)] sm:px-4.5"
  >
    <!-- 左侧快捷交互与通道状态群 -->
    <div class="flex flex-wrap items-center gap-2 sm:gap-3">
      <!-- 过滤无效数据快捷开关 -->
      <button
        type="button"
        class="group inline-flex h-7.5 cursor-pointer items-center gap-2 rounded-lg border border-border/70 bg-base/75 px-2.5 transition-[background-color,border-color,box-shadow,scale] duration-150 hover:border-accent/40 hover:bg-surface hover:shadow-xs active:scale-[0.96] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent/35"
        :title="t('home.filterInvalidData')"
        :aria-pressed="filterEnabled"
        :disabled="toggleBusy"
        @click="handleToggleFilter"
      >
        <Filter
          class="size-3.5 shrink-0 transition-colors"
          :class="filterEnabled ? 'text-emerald-600' : 'text-fg-muted'"
          aria-hidden="true"
        />
        <span class="text-[11px] font-medium text-fg-secondary">
          {{ t('home.filterInvalidData') }}
        </span>

        <span
          class="relative inline-flex h-3.5 w-6.5 shrink-0 rounded-full p-0.5 transition-colors duration-200 ease-out"
          :class="filterEnabled ? 'bg-emerald-500 shadow-[0_0_8px_rgb(16_185_129/0.25)]' : 'bg-border'"
          aria-hidden="true"
        >
          <span
            class="pointer-events-none inline-block size-2.5 rounded-full bg-white shadow-xs transition-transform duration-200 ease-out"
            :class="filterEnabled ? 'translate-x-3' : 'translate-x-0'"
          />
        </span>
      </button>

      <!-- 分隔细线 -->
      <div class="hidden h-3.5 w-px bg-border/70 sm:block" aria-hidden="true" />

      <!-- 按键捕获状态指示 -->
      <div
        class="inline-flex h-7.5 items-center gap-2 rounded-lg border border-border/50 bg-base/50 px-2.5 text-[11px] text-fg-secondary"
        :title="t('home.inputHook')"
      >
        <ShieldAlert
          v-if="inputListenNeedsAdmin"
          class="size-3.5 shrink-0 text-amber-500"
          aria-hidden="true"
        />
        <Keyboard
          v-else
          class="size-3.5 shrink-0 text-fg-muted"
          aria-hidden="true"
        />
        <span class="text-fg-muted">{{ t('home.inputHook') }}</span>
        <div class="flex items-center gap-1.5 font-medium">
          <span
            class="size-1.5 rounded-full"
            :class="inputListenNeedsAdmin ? 'bg-amber-500' : 'bg-emerald-500 shadow-[0_0_6px_rgb(16_185_129/0.4)]'"
            aria-hidden="true"
          />
          <span
            class="text-[11px] font-semibold"
            :class="inputListenNeedsAdmin ? 'text-amber-600' : 'text-emerald-700'"
          >
            {{ inputListenNeedsAdmin ? t('home.inputHookAdmin') : t('home.inputHookReady') }}
          </span>
        </div>
      </div>
    </div>

    <!-- 右侧显示模式入口 -->
    <div class="flex items-center">
      <button
        type="button"
        class="group inline-flex h-7.5 cursor-pointer items-center gap-1.5 rounded-lg border border-border/70 bg-base/75 px-2.5 text-[11px] text-fg-secondary transition-[background-color,border-color,box-shadow,color,scale] duration-150 hover:border-accent/40 hover:bg-surface hover:text-fg hover:shadow-xs active:scale-[0.96] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent/35"
        :title="t('hudEnvironment.openHudDisplaySettings')"
        @click="emit('openDisplaySettings')"
      >
        <component
          :is="displayModeIcon"
          class="size-3 text-fg-muted transition-colors group-hover:text-accent"
          aria-hidden="true"
        />
        <span class="text-fg-muted">{{ t('home.displayMode') }}</span>
        <span class="font-semibold text-fg">{{ displayModeText }}</span>
        <ChevronRight class="size-3 text-fg-muted transition-transform duration-150 group-hover:translate-x-0.5 group-hover:text-fg" aria-hidden="true" />
      </button>
    </div>
  </footer>
</template>
