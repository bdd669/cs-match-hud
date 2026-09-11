<script setup lang="ts">
import { computed } from 'vue';
import type {
  RecoilTraceRecord,
  RecoilTraceSnapshot,
} from '@core/counter-strafing/types';
import type { HudModulePreviewMode } from '../../modules/hudModules';
import RecoilTraceChart from '../counter-strafing/RecoilTraceChart.vue';
import {
  DEFAULT_RECOIL_TRACE_STROKE_COLOR,
  DEFAULT_RECOIL_TRACE_STROKE_WIDTH,
} from '@core/counter-strafing/hudDisplay';
import {
  createRecoilPreviewPoints,
  previewLoopProgress,
  shouldUseInputAnalysisDemo,
} from './inputAnalysisPreview';
import { useRandomMapBackground } from './mapBackgrounds';
import { useInputAnalysisPreviewAnimation } from './useInputAnalysisPreviewAnimation';

const props = defineProps<{
  mode: HudModulePreviewMode;
  snapshot: RecoilTraceSnapshot;
  enabled: boolean;
}>();

const DEMO_POINTS = createRecoilPreviewPoints(240, 1_520, 0.35);
const DEMO_TRACE: RecoilTraceRecord = {
  timestampMs: 1,
  durationMs: 1_420,
  inputOnly: false,
  points: DEMO_POINTS,
  totalX: DEMO_POINTS.at(-1)?.x ?? 0,
  totalY: DEMO_POINTS.at(-1)?.y ?? 0,
};

const recoil = computed(() => props.snapshot);
const mapBackgroundUrl = useRandomMapBackground();
const hasRealData = computed(() => Boolean(
  recoil.value?.liveTrace || recoil.value?.lastTrace || recoil.value?.sessionSampleCount,
));
const useDemo = computed(() => shouldUseInputAnalysisDemo(
  props.mode,
  props.enabled,
  hasRealData.value,
));
const { root: previewRoot, elapsedMs } = useInputAnalysisPreviewAnimation(useDemo);
const demoProgress = computed(() => previewLoopProgress(elapsedMs.value, 1_100, 420));
const demoPointCount = computed(() => Math.max(
  2,
  Math.ceil(DEMO_POINTS.length * demoProgress.value),
));
const animatedDemoTrace = computed<RecoilTraceRecord>(() => {
  const points = DEMO_POINTS.slice(0, demoPointCount.value);
  const last = points.at(-1) ?? DEMO_POINTS[0];
  return {
    ...DEMO_TRACE,
    durationMs: 1_420 * demoProgress.value,
    points,
    totalX: last.x,
    totalY: last.y,
  };
});
const displayed = computed(() => (
  useDemo.value
    ? animatedDemoTrace.value
    : recoil.value?.liveTrace ?? recoil.value?.lastTrace ?? null
));
</script>

<template>
  <div ref="previewRoot" class="relative h-full w-full overflow-hidden bg-[#cbd0d5] text-white">
    <img
      :src="mapBackgroundUrl"
      alt=""
      class="pointer-events-none absolute inset-0 h-full w-full scale-[1.06] object-cover blur-[3px] outline-1 -outline-offset-1 outline-black/10"
      draggable="false"
      decoding="async"
    />
    <div class="pointer-events-none absolute inset-0 bg-black/48" aria-hidden="true" />
    <RecoilTraceChart
      class="relative h-full min-h-0 w-full px-2 py-1.5"
      :trace="displayed"
      :counts-per-pixel="recoil?.countsPerPixel ?? 10"
      :stroke-width="recoil?.strokeWidth ?? DEFAULT_RECOIL_TRACE_STROKE_WIDTH"
      :stroke-color="recoil?.strokeColor ?? DEFAULT_RECOIL_TRACE_STROKE_COLOR"
      :show-text="false"
      compact
    />
  </div>
</template>
