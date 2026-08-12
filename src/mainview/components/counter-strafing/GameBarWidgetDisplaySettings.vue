<script setup lang="ts">
import { ArrowDownUp, ChartColumn, Eye, LineChart } from 'lucide-vue-next';
import { computed } from 'vue';
import type { useCounterStrafing } from '../../composables/useCounterStrafing';
import HudDisplaySettingsControls from './HudDisplaySettingsControls.vue';
import { localize as l } from '../../i18n';

const props = defineProps<{
  cs: ReturnType<typeof useCounterStrafing>;
}>();

const settings = props.cs.settings;

const switchTrackClass =
  'relative inline-block h-5 w-9 shrink-0 rounded-full bg-slate-300 transition-colors duration-150 after:absolute after:top-0.5 after:left-0.5 after:h-4 after:w-4 after:rounded-full after:bg-white after:shadow-sm after:transition-transform after:duration-150 peer-checked:bg-accent peer-checked:after:translate-x-4 peer-focus-visible:ring-2 peer-focus-visible:ring-accent/40 peer-disabled:opacity-50';

const dualChartMode = computed(
  () => settings.value.gamebarShowAssessmentChart && settings.value.gamebarShowShootingChart,
);

const assessmentRatio = computed(() =>
  Math.round(settings.value.gamebarAssessmentRatio * 100),
);

const shootingRatio = computed(() => 100 - assessmentRatio.value);

function patchShowAssessment(checked: boolean) {
  if (!checked && !settings.value.gamebarShowShootingChart) {
    void props.cs.applySettings({
      gamebarShowAssessmentChart: true,
      gamebarShowShootingChart: true,
    });
    return;
  }
  void props.cs.applySettings({ gamebarShowAssessmentChart: checked });
}

function patchShowShooting(checked: boolean) {
  if (!checked && !settings.value.gamebarShowAssessmentChart) {
    void props.cs.applySettings({
      gamebarShowAssessmentChart: true,
      gamebarShowShootingChart: true,
    });
    return;
  }
  void props.cs.applySettings({ gamebarShowShootingChart: checked });
}

function patchAssessmentOnTop(assessmentOnTop: boolean) {
  void props.cs.applySettings({ gamebarAssessmentOnTop: assessmentOnTop });
}

function patchAssessmentRatio(raw: string) {
  const value = Number(raw);
  if (!Number.isFinite(value)) return;
  const clamped = Math.min(0.95, Math.max(0.05, value));
  void props.cs.applySettings({ gamebarAssessmentRatio: clamped }, { debounceMs: 120 });
}
</script>

<template>
  <div class="grid items-start gap-4 lg:grid-cols-[minmax(0,1.05fr)_minmax(380px,0.95fr)]">
    <section class="order-2 overflow-hidden rounded-lg bg-surface shadow-[0_0_0_1px_rgb(15_23_42/0.06),0_2px_8px_rgb(15_23_42/0.04)]" aria-labelledby="widget-settings-title">
      <header class="border-b border-border-subtle px-4 py-3.5">
        <div class="flex items-center justify-between gap-3">
          <div class="flex min-w-0 items-center gap-2">
            <Eye class="size-4 shrink-0 text-accent" aria-hidden="true" />
            <h4 id="widget-settings-title" class="text-[13px] font-semibold text-fg">
              {{ l('小组件布局', 'Widget layout') }}
            </h4>
          </div>
          <span class="shrink-0 text-[10px] font-medium tabular-nums text-fg-muted">
            {{ dualChartMode ? l('2 个图表', '2 charts') : l('1 个图表', '1 chart') }}
          </span>
        </div>
        <p class="mt-1 text-pretty text-[10px] leading-relaxed text-fg-muted">
          {{ l('选择图表，并设置它们在 Game Bar 中的上下顺序与高度。', 'Choose charts and arrange their order and height in Game Bar.') }}
        </p>
      </header>

      <div class="p-4">
        <div class="grid gap-2 sm:grid-cols-2">
          <label
            class="group/option flex min-h-16 cursor-pointer items-center justify-between gap-3 rounded-lg bg-elevated/45 px-3 py-2.5 shadow-[inset_0_0_0_1px_var(--color-border-subtle)] transition-[background-color,box-shadow] duration-150 hover:bg-elevated/70"
          >
            <span class="flex min-w-0 items-center gap-2.5">
              <LineChart class="size-4 shrink-0 text-accent" aria-hidden="true" />
              <span class="min-w-0">
                <span class="block text-[11px] font-semibold leading-tight text-fg-secondary">{{ l('急停图表', 'Counter-strafe') }}</span>
                <span class="mt-1 block text-[10px] leading-tight text-fg-muted">{{ l('急停时机趋势', 'Timing trend') }}</span>
              </span>
            </span>
            <span class="relative inline-flex shrink-0 items-center">
              <input
                type="checkbox"
                class="peer sr-only"
                :checked="settings.gamebarShowAssessmentChart"
                :aria-label="l('显示急停图表', 'Show counter-strafe chart')"
                @change="patchShowAssessment(($event.target as HTMLInputElement).checked)"
              />
              <span :class="switchTrackClass" aria-hidden="true" />
            </span>
          </label>

          <label
            class="group/option flex min-h-16 cursor-pointer items-center justify-between gap-3 rounded-lg bg-elevated/45 px-3 py-2.5 shadow-[inset_0_0_0_1px_var(--color-border-subtle)] transition-[background-color,box-shadow] duration-150 hover:bg-elevated/70"
          >
            <span class="flex min-w-0 items-center gap-2.5">
              <ChartColumn class="size-4 shrink-0 text-emerald-700" aria-hidden="true" />
              <span class="min-w-0">
                <span class="block text-[11px] font-semibold leading-tight text-fg-secondary">{{ l('开枪稳定', 'Shooting stability') }}</span>
                <span class="mt-1 block text-[10px] leading-tight text-fg-muted">{{ l('稳定程度分布', 'Stability distribution') }}</span>
              </span>
            </span>
            <span class="relative inline-flex shrink-0 items-center">
              <input
                type="checkbox"
                class="peer sr-only"
                :checked="settings.gamebarShowShootingChart"
                :aria-label="l('显示开枪稳定直方图', 'Show shooting stability histogram')"
                @change="patchShowShooting(($event.target as HTMLInputElement).checked)"
              />
              <span :class="switchTrackClass" aria-hidden="true" />
            </span>
          </label>
        </div>

        <fieldset
          class="mt-4 border-t border-border-subtle pt-3 transition-opacity duration-150"
          :disabled="!dualChartMode"
          :class="dualChartMode ? '' : 'opacity-45'"
        >
          <div class="mb-3 flex items-center justify-between gap-3">
            <div class="flex items-center gap-2">
              <ArrowDownUp class="size-3.5 text-fg-muted" aria-hidden="true" />
              <p class="text-[11px] font-medium text-fg-secondary">{{ l('上下排列', 'Vertical arrangement') }}</p>
            </div>
            <span v-if="!dualChartMode" class="text-[10px] text-fg-muted">{{ l('显示两个图表后可调整', 'Show both charts to adjust') }}</span>
          </div>

          <div class="grid gap-3">
            <div
              class="grid grid-cols-2 gap-1 rounded-lg bg-elevated/70 p-1"
              role="group"
              :aria-label="l('图表上下顺序', 'Chart order')"
            >
              <button
                type="button"
                class="inline-flex min-h-10 cursor-pointer items-center justify-center rounded-md px-2 text-[11px] font-medium transition-[background-color,box-shadow,color,scale] duration-150 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent/35 active:not-disabled:scale-[0.96] disabled:cursor-not-allowed"
                :class="settings.gamebarAssessmentOnTop ? 'bg-surface text-accent shadow-[0_1px_3px_rgb(15_23_42/0.10)]' : 'text-fg-muted hover:bg-surface/70 hover:text-fg-secondary'"
                :disabled="!dualChartMode"
                :aria-pressed="settings.gamebarAssessmentOnTop"
                @click="patchAssessmentOnTop(true)"
              >
                {{ l('急停在上', 'Counter-strafing first') }}
              </button>
              <button
                type="button"
                class="inline-flex min-h-10 cursor-pointer items-center justify-center rounded-md px-2 text-[11px] font-medium transition-[background-color,box-shadow,color,scale] duration-150 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent/35 active:not-disabled:scale-[0.96] disabled:cursor-not-allowed"
                :class="!settings.gamebarAssessmentOnTop ? 'bg-surface text-accent shadow-[0_1px_3px_rgb(15_23_42/0.10)]' : 'text-fg-muted hover:bg-surface/70 hover:text-fg-secondary'"
                :disabled="!dualChartMode"
                :aria-pressed="!settings.gamebarAssessmentOnTop"
                @click="patchAssessmentOnTop(false)"
              >
                {{ l('开枪在上', 'Shooting first') }}
              </button>
            </div>

            <div class="min-w-0 rounded-lg bg-elevated/40 px-3 py-2.5 shadow-[inset_0_0_0_1px_var(--color-border-subtle)]">
              <div class="flex min-w-0 items-center justify-between gap-3 text-[10px]">
                <span class="font-medium text-fg-secondary">{{ l('高度占比', 'Height split') }}</span>
                <output class="shrink-0 font-medium tabular-nums text-fg-muted">
                  {{ assessmentRatio }}% / {{ shootingRatio }}%
                </output>
              </div>
              <input
                type="range"
                min="0.05"
                max="0.95"
                step="0.01"
                class="widget-ratio-slider relative top-1 block w-full"
                :disabled="!dualChartMode"
                :value="settings.gamebarAssessmentRatio"
                :style="{ '--ratio-pct': `${((settings.gamebarAssessmentRatio - 0.05) / 0.9) * 100}%` }"
                :aria-label="l('急停图表与开枪图表高度占比', 'Counter-strafing and shooting chart height split')"
                @input="patchAssessmentRatio(($event.target as HTMLInputElement).value)"
                @change="patchAssessmentRatio(($event.target as HTMLInputElement).value)"
              />
              <div class="-mt-0.5 grid min-w-0 grid-cols-2 gap-3 text-[10px] leading-tight text-fg-muted">
                <span class="flex min-w-0 items-center gap-1.5">
                  <span class="size-1.5 shrink-0 rounded-full bg-accent" aria-hidden="true" />
                  <span class="min-w-0 text-pretty">{{ l('急停图表', 'Counter-strafe chart') }}</span>
                </span>
                <span class="flex min-w-0 items-center justify-end gap-1.5 text-right">
                  <span class="min-w-0 text-pretty">{{ l('开枪图表', 'Shooting chart') }}</span>
                  <span class="size-1.5 shrink-0 rounded-full bg-emerald-600" aria-hidden="true" />
                </span>
              </div>
            </div>
          </div>
        </fieldset>
      </div>
    </section>

    <HudDisplaySettingsControls class="order-1" :cs="props.cs" />
  </div>
</template>

<style scoped>
.widget-ratio-slider {
  -webkit-appearance: none;
  appearance: none;
  height: 40px;
  border-radius: 9999px;
  cursor: pointer;
  background: linear-gradient(
    to right,
    var(--color-accent, #4a90e2) 0%,
    var(--color-accent, #4a90e2) var(--ratio-pct, 50%),
    color-mix(in srgb, var(--color-border, #e4e4e7) 88%, transparent) var(--ratio-pct, 50%),
    color-mix(in srgb, var(--color-border, #e4e4e7) 88%, transparent) 100%
  );
  background-position: center;
  background-repeat: no-repeat;
  background-size: 100% 6px;
  transition: opacity 0.15s ease;
}

.widget-ratio-slider:disabled {
  cursor: not-allowed;
}

.widget-ratio-slider::-webkit-slider-runnable-track {
  height: 6px;
  border-radius: 9999px;
  background: transparent;
}

.widget-ratio-slider::-webkit-slider-thumb {
  -webkit-appearance: none;
  appearance: none;
  width: 16px;
  height: 16px;
  margin-top: -5px;
  border: 2px solid color-mix(in srgb, var(--color-accent, #4a90e2) 35%, white);
  border-radius: 9999px;
  background: var(--color-surface, #fff);
  box-shadow: 0 1px 3px rgb(15 23 42 / 0.12);
  cursor: pointer;
  transition: box-shadow 0.15s ease;
}

.widget-ratio-slider:not(:disabled)::-webkit-slider-thumb:hover {
  box-shadow: 0 0 0 4px color-mix(in srgb, var(--color-accent, #4a90e2) 16%, transparent);
}

.widget-ratio-slider::-moz-range-track {
  height: 6px;
  border: none;
  border-radius: 9999px;
  background: color-mix(in srgb, var(--color-border, #e4e4e7) 88%, transparent);
}

.widget-ratio-slider::-moz-range-progress {
  height: 6px;
  border-radius: 9999px;
  background: var(--color-accent, #4a90e2);
}

.widget-ratio-slider::-moz-range-thumb {
  width: 16px;
  height: 16px;
  border: 2px solid color-mix(in srgb, var(--color-accent, #4a90e2) 35%, white);
  border-radius: 9999px;
  background: var(--color-surface, #fff);
  box-shadow: 0 1px 3px rgb(15 23 42 / 0.12);
  cursor: pointer;
}
</style>
