<script setup lang="ts">
import { computed, onMounted } from 'vue';
import { Grip } from 'lucide-vue-next';
import RecoilTraceChart from '../components/counter-strafing/RecoilTraceChart.vue';
import { saveRecoilTraceHudBounds } from '@core/counter-strafing/native';
import {
  clampHudBackgroundColor,
  DEFAULT_RECOIL_TRACE_STROKE_COLOR,
  DEFAULT_RECOIL_TRACE_STROKE_WIDTH,
} from '@core/counter-strafing/hudDisplay';
import { recoilTraceSession } from '../composables/useRecoilTraceSession';
import { onHudDragPointerDown, useHudWindow } from './useHudWindow';
import { useHudLocateHighlight } from './useHudLocateHighlight';
import { localize as l } from '../i18n';
const snapshot = recoilTraceSession.snapshot;
const error = recoilTraceSession.error;
useHudWindow(saveRecoilTraceHudBounds);
onMounted(() => void recoilTraceSession.initialize());
const { isLocating } = useHudLocateHighlight();
const recoil = computed(() => snapshot.value);
const displayed = computed(() => recoil.value?.liveTrace ?? recoil.value?.lastTrace ?? null);
const moduleOpacity = computed(() => snapshot.value.hudOpacity ?? 1);
const hudBackgroundColor = computed(() =>
  clampHudBackgroundColor(snapshot.value.hudBackgroundColor),
);
const moduleLocked = computed(() => snapshot.value.hudLocked ?? false);
const statusMessage = computed(() => {
  if (!recoil.value.listening) return l('记录器未开启', 'Recorder stopped');
  if ((recoil.value.inputDiagnostics?.receivedEvents ?? 0) === 0) {
    return l('未收到 Raw Input', 'No Raw Input received');
  }
  if (recoil.value.invalidReason) return recoil.value.invalidReason;
  if (recoil.value.contextAllowed === false) return l('等待 CS2 前台', 'Waiting for foreground CS2');
  return l('等待开火', 'Waiting for fire');
});
</script>

<template>
  <div
    class="hud-root group/hud relative h-full w-full select-none overflow-hidden rounded-lg bg-transparent"
    :class="{ 'pointer-events-none': moduleLocked, 'hud-root--locating': isLocating }"
  >
    <div class="hud-custom-bg" :style="{ backgroundColor: hudBackgroundColor }" aria-hidden="true" />
    <div class="relative z-1 h-full w-full" :style="{ opacity: moduleOpacity }">
      <div class="hud-frame pointer-events-none absolute inset-0 z-10" />
      <div v-if="!moduleLocked" class="hud-drag-handle absolute right-0 bottom-0 z-20 flex h-8 w-8 cursor-grab items-center justify-center rounded-tl-lg bg-black/35 opacity-0 transition-opacity duration-150 group-hover/hud:opacity-100" @pointerdown="onHudDragPointerDown">
        <Grip class="h-4 w-4 text-white/75" />
      </div>
      <div v-if="error" class="flex h-full items-center justify-center px-4 text-[11px] text-rose-200">{{ error }}</div>
      <RecoilTraceChart
        v-else
        class="h-full min-h-0 w-full px-2 py-1.5"
        :trace="displayed"
        :average="recoil?.averageTrace ?? []"
        :counts-per-pixel="recoil?.countsPerPixel ?? 10"
        :stroke-width="recoil?.strokeWidth ?? DEFAULT_RECOIL_TRACE_STROKE_WIDTH"
        :stroke-color="recoil?.strokeColor ?? DEFAULT_RECOIL_TRACE_STROKE_COLOR"
        :empty-label="statusMessage"
        compact
      />
    </div>
  </div>
</template>
