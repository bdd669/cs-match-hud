<script setup lang="ts">
import { computed } from 'vue';
import { Check } from 'lucide-vue-next';
import {
  clampHudBackgroundColor,
  composeHudBackgroundColor,
  DEFAULT_HUD_BACKGROUND_COLOR,
  hudBackgroundAlpha,
  hudBackgroundRgbHex,
} from '@core/counter-strafing/hudDisplay';
import { localize as l } from '../../i18n';

const props = defineProps<{
  modelValue: string;
  label: string;
  description?: string;
  disabled?: boolean;
}>();

const emit = defineEmits<{
  'update:modelValue': [value: string];
}>();

const color = computed(() => clampHudBackgroundColor(props.modelValue));
const rgb = computed(() => hudBackgroundRgbHex(color.value));
const alpha = computed(() => hudBackgroundAlpha(color.value));
const isTransparent = computed(() => color.value.slice(7) === '00');

const presets = computed(() => [
  { color: DEFAULT_HUD_BACKGROUND_COLOR, label: l('透明', 'Clear') },
  { color: '#00000040', label: '25%' },
  { color: '#00000080', label: '50%' },
  { color: '#000000B3', label: '70%' },
  { color: '#02061785', label: l('深色', 'Slate') },
]);

const selectedPreset = computed(() => presets.value.find((preset) => preset.color === color.value) ?? null);
const currentLabel = computed(() => selectedPreset.value?.label ?? l('自定义', 'Custom'));

function patch(next: string) {
  if (props.disabled) return;
  emit('update:modelValue', clampHudBackgroundColor(next));
}

function onRgbInput(hex: string) {
  patch(composeHudBackgroundColor(hex, alpha.value));
}

function onAlphaInput(raw: string) {
  const value = Number(raw);
  if (!Number.isFinite(value)) return;
  patch(composeHudBackgroundColor(rgb.value, value / 100));
}
</script>

<template>
  <div class="min-w-0">
    <div class="flex items-center justify-between gap-3">
      <span class="text-[11px] font-medium text-fg-secondary">{{ label }}</span>
      <span class="font-medium tabular-nums text-[11px] text-fg-muted">{{ color }}</span>
    </div>

    <div class="mt-2 flex items-center gap-2.5">
      <span
        class="hud-bg-swatch size-9 shrink-0 overflow-hidden rounded-lg border border-black/10 shadow-[0_1px_2px_rgb(0_0_0/0.08)]"
        :title="color"
        aria-hidden="true"
      >
        <span class="block size-full" :style="{ backgroundColor: color }" />
      </span>
      <span class="min-w-0">
        <span class="block text-[10px] font-medium text-fg">{{ l('当前', 'Current') }}</span>
        <span class="mt-0.5 block text-[10px] text-fg-muted">{{ currentLabel }}</span>
      </span>
    </div>

    <div class="mt-3 flex items-center justify-between gap-3">
      <span class="text-[10px] font-medium text-fg-muted">{{ l('预设', 'Presets') }}</span>
      <button
        type="button"
        class="h-7 rounded-md px-2 text-[10px] font-medium text-fg-muted transition-[background-color,color,scale] duration-150 hover:bg-elevated hover:text-fg active:scale-[0.96] disabled:cursor-not-allowed disabled:opacity-40"
        :disabled="disabled || isTransparent"
        @click="patch(DEFAULT_HUD_BACKGROUND_COLOR)"
      >
        {{ l('恢复透明', 'Reset transparent') }}
      </button>
    </div>
    <div class="mt-1.5 flex flex-wrap items-center gap-1">
      <button
        v-for="preset in presets"
        :key="preset.color"
        type="button"
        class="relative inline-flex size-10 items-center justify-center rounded-lg transition-[background-color,scale] duration-150 hover:bg-elevated/80 active:scale-[0.96] disabled:cursor-not-allowed disabled:opacity-50"
        :class="color === preset.color ? 'bg-accent/10' : ''"
        :disabled="disabled"
        :aria-label="preset.label"
        :aria-pressed="color === preset.color"
        @click="patch(preset.color)"
      >
        <span class="hud-bg-swatch relative size-7 overflow-hidden rounded-full border border-black/10 shadow-sm">
          <span class="block size-full" :style="{ backgroundColor: preset.color }" />
          <span
            v-if="color === preset.color"
            class="absolute inset-0 flex items-center justify-center bg-black/25"
          >
            <Check class="size-3.5 text-white drop-shadow-sm" aria-hidden="true" />
          </span>
        </span>
      </button>
    </div>

    <label class="mt-2 flex min-h-10 cursor-pointer items-center gap-2.5 rounded-lg px-1 transition-colors duration-150 hover:bg-elevated/60">
      <span class="hud-bg-swatch relative size-7 shrink-0 overflow-hidden rounded-md border border-black/10 shadow-sm">
        <input
          class="absolute inset-0 cursor-pointer opacity-0 disabled:cursor-not-allowed"
          type="color"
          :value="rgb"
          :disabled="disabled"
          :aria-label="l('自定义背景颜色', 'Custom background color')"
          @input="onRgbInput(($event.target as HTMLInputElement).value)"
        />
        <span class="block size-full" :style="{ backgroundColor: rgb }" />
      </span>
      <span class="min-w-0">
        <span class="block text-[11px] font-medium text-fg">{{ l('自定义颜色', 'Custom color') }}</span>
        <span class="mt-0.5 block text-[10px] text-fg-muted">{{ l('打开系统取色器', 'Open the system color picker') }}</span>
      </span>
    </label>

    <div class="mt-1.5 flex items-center justify-between gap-3 text-[10px] text-fg-muted">
      <span>{{ l('不透明度', 'Opacity') }}</span>
      <span class="tabular-nums">{{ Math.round(alpha * 100) }}%</span>
    </div>
    <input
      class="hud-bg-alpha-slider mt-0.5 w-full accent-accent disabled:cursor-not-allowed disabled:opacity-50"
      type="range"
      min="0"
      max="100"
      step="1"
      :disabled="disabled"
      :value="Math.round(alpha * 100)"
      :aria-label="l('背景不透明度', 'Background opacity')"
      @input="onAlphaInput(($event.target as HTMLInputElement).value)"
    />
    <p v-if="description" class="mt-1 text-pretty text-[10px] leading-relaxed text-fg-muted">
      {{ description }}
    </p>
  </div>
</template>

<style scoped>
.hud-bg-swatch {
  background-color: #fff;
  background-image:
    linear-gradient(45deg, #d4d4d8 25%, transparent 25%),
    linear-gradient(-45deg, #d4d4d8 25%, transparent 25%),
    linear-gradient(45deg, transparent 75%, #d4d4d8 75%),
    linear-gradient(-45deg, transparent 75%, #d4d4d8 75%);
  background-position: 0 0, 0 4px, 4px -4px, -4px 0;
  background-size: 8px 8px;
}
</style>
