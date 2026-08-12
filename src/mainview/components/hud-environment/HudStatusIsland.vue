<script setup lang="ts">
import {
  AlertCircle,
  CircleCheck,
  Download,
  LoaderCircle,
  Wrench,
} from 'lucide-vue-next';
import { computed } from 'vue';
import { useI18n } from 'vue-i18n';
import type { HudEnvironmentIslandState } from '../../composables/useHudEnvironment';

const props = defineProps<{ state: HudEnvironmentIslandState | null }>();
const emit = defineEmits<{ openSettings: [] }>();
const { t } = useI18n();

const meta = computed(() => {
  if (!props.state) return null;
  switch (props.state.kind) {
    case 'checking':
      return { icon: LoaderCircle, label: t('hudEnvironment.island.checking'), width: 142, tone: 'neutral' };
    case 'installRequired':
      return { icon: Download, label: t('hudEnvironment.island.installRequired'), width: 170, tone: 'warning' };
    case 'repairRequired':
      return { icon: Wrench, label: t('hudEnvironment.island.repairRequired'), width: 170, tone: 'warning' };
    case 'installing':
      return {
        icon: LoaderCircle,
        label: props.state.progressPercent == null
          ? t('hudEnvironment.island.installing')
          : t('hudEnvironment.island.installingProgress', { percent: props.state.progressPercent }),
        width: 154,
        tone: 'neutral',
      };
    case 'unknown':
      return { icon: AlertCircle, label: t('hudEnvironment.island.unknown'), width: 164, tone: 'warning' };
    case 'ready':
      return { icon: CircleCheck, label: t('hudEnvironment.island.ready'), width: 146, tone: 'success' };
  }
});

function activate() {
  if (props.state?.actionable) emit('openSettings');
}
</script>

<template>
  <Transition name="hud-island" appear>
    <button
      v-if="state && meta"
      type="button"
      class="hud-status-island no-drag absolute left-1/2 top-1/2 z-20 flex h-10 -translate-x-1/2 -translate-y-1/2 items-center justify-center overflow-hidden rounded-full text-white transition-[width,filter,scale] duration-250 ease-out"
      :class="[
        state.actionable ? 'cursor-pointer hover:brightness-[0.94] active:scale-[0.96]' : 'cursor-default',
        meta.tone === 'warning' ? 'hud-status-island--warning' : '',
        meta.tone === 'success' ? 'hud-status-island--success' : '',
      ]"
      :style="{ '--hud-island-width': `${meta.width}px` }"
      :disabled="!state.actionable"
      :aria-label="meta.label"
      :title="state.actionable ? t('hudEnvironment.openHudDisplaySettings') : undefined"
      @click="activate"
    >
      <span class="hud-status-island__surface flex h-8 w-full items-center justify-center overflow-hidden rounded-full px-3">
        <Transition name="hud-island-content" mode="out-in">
          <span :key="state.kind" class="hud-status-island__content flex shrink-0 items-center gap-2 whitespace-nowrap">
            <component
              :is="meta.icon"
              class="h-3.5 w-3.5 shrink-0"
              :class="state.kind === 'checking' || state.kind === 'installing' ? 'animate-spin' : ''"
              aria-hidden="true"
            />
            <span class="shrink-0 text-[11px] font-semibold tabular-nums">{{ meta.label }}</span>
          </span>
        </Transition>
      </span>
    </button>
  </Transition>
</template>

<style scoped>
.hud-status-island {
  --hud-island-color: #2f72dc;
  --hud-island-shadow: 0 4px 14px rgb(47 114 220 / 0.24);
  width: var(--hud-island-width);
}

.hud-status-island__surface {
  min-width: 32px;
  background-color: var(--hud-island-color);
  box-shadow: var(--hud-island-shadow);
}

.hud-status-island--warning {
  --hud-island-color: #d97706;
  --hud-island-shadow: 0 4px 14px rgb(180 83 9 / 0.32);
}

.hud-status-island--success {
  --hud-island-color: #059669;
  --hud-island-shadow: 0 4px 14px rgb(5 150 105 / 0.3);
}

.hud-island-enter-active {
  transform-origin: center;
  transition:
    width 260ms cubic-bezier(0.2, 0, 0, 1),
    opacity 130ms 35ms ease-out;
}

.hud-island-leave-active {
  transform-origin: center;
  transition:
    width 250ms cubic-bezier(0.4, 0, 0.2, 1),
    opacity 120ms 90ms ease-in;
}

.hud-island-enter-from,
.hud-island-leave-to {
  width: 0;
  opacity: 0;
}

.hud-island-enter-active .hud-status-island__content {
  transition: opacity 100ms 120ms ease-out;
}

.hud-island-leave-active .hud-status-island__content {
  transition: opacity 70ms ease-in;
}

.hud-island-enter-from .hud-status-island__content,
.hud-island-leave-to .hud-status-island__content {
  opacity: 0;
}

.hud-island-content-enter-active {
  transition: opacity 100ms 40ms ease-out;
}

.hud-island-content-leave-active {
  transition: opacity 70ms ease-in;
}

.hud-island-content-enter-from,
.hud-island-content-leave-to {
  opacity: 0;
}

@media (prefers-reduced-motion: reduce) {
  .hud-status-island,
  .hud-island-enter-active,
  .hud-island-leave-active,
  .hud-island-enter-active .hud-status-island__content,
  .hud-island-leave-active .hud-status-island__content,
  .hud-island-content-enter-active,
  .hud-island-content-leave-active {
    animation: none;
    transition-duration: 0ms;
  }

  .hud-status-island .animate-spin {
    animation: none;
  }
}
</style>
