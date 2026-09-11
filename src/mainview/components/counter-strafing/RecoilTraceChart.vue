<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue';
import type { RecoilTraceRecord, TracePoint } from '@core/counter-strafing/types';
import {
  clampRecoilTraceStrokeColor,
  clampRecoilTraceStrokeWidth,
  DEFAULT_RECOIL_TRACE_STROKE_COLOR,
  DEFAULT_RECOIL_TRACE_STROKE_WIDTH,
} from '@core/counter-strafing/hudDisplay';
import { createTraceProjection, projectTracePoint } from './recoilTraceGeometry';
import { localize as l } from '../../i18n';

const props = withDefaults(defineProps<{
  trace?: RecoilTraceRecord | null;
  showText?: boolean;
  compact?: boolean;
  emptyLabel?: string;
  countsPerPixel?: number;
  strokeWidth?: number;
  strokeColor?: string;
}>(), {
  trace: null,
  showText: true,
  compact: false,
  emptyLabel: 'Waiting for fire input',
  countsPerPixel: 10,
  strokeWidth: DEFAULT_RECOIL_TRACE_STROKE_WIDTH,
  strokeColor: DEFAULT_RECOIL_TRACE_STROKE_COLOR,
});

const root = ref<HTMLDivElement | null>(null);
const width = ref(360);
const height = ref(200);
let resizeObserver: ResizeObserver | null = null;

const projection = computed(() => createTraceProjection(
  width.value,
  height.value,
  props.countsPerPixel,
));

const currentStrokeWidth = computed(() => clampRecoilTraceStrokeWidth(props.strokeWidth));
const currentStrokeColor = computed(() => clampRecoilTraceStrokeColor(props.strokeColor));
const originFill = computed(() => currentStrokeColor.value);

onMounted(() => {
  const updateSize = () => {
    const bounds = root.value?.getBoundingClientRect();
    if (!bounds || bounds.width < 1 || bounds.height < 1) return;
    width.value = bounds.width;
    height.value = bounds.height;
  };
  updateSize();
  resizeObserver = new ResizeObserver(updateSize);
  if (root.value) resizeObserver.observe(root.value);
});

onBeforeUnmount(() => resizeObserver?.disconnect());

function mapPoint(point: TracePoint): [number, number] {
  return projectTracePoint(point, projection.value);
}

function path(points: TracePoint[]): string {
  return points.map((point, index) => {
    const [x, y] = mapPoint(point);
    return `${index === 0 ? 'M' : 'L'}${x.toFixed(2)} ${y.toFixed(2)}`;
  }).join(' ');
}

const origin = computed(() => mapPoint({ t: 0, x: 0, y: 0 }));
</script>

<template>
  <div ref="root" class="relative h-full w-full overflow-hidden" :class="compact ? 'min-h-0' : 'min-h-28'">
    <svg
      class="block h-full w-full"
      :viewBox="`0 0 ${width} ${height}`"
      preserveAspectRatio="none"
      role="img"
      :aria-label="l('压枪原始输入轨迹', 'Raw recoil input trace')"
    >
      <line :x1="origin[0]" y1="8" :x2="origin[0]" :y2="height - 8" class="trace-axis" />
      <line x1="8" :y1="origin[1]" :x2="width - 8" :y2="origin[1]" class="trace-axis" />
      <path
        v-if="trace?.points.length"
        :d="path(trace.points)"
        class="trace-current"
        :stroke="currentStrokeColor"
        :stroke-width="currentStrokeWidth"
      />
      <circle :cx="origin[0]" :cy="origin[1]" r="2.5" class="trace-origin" :fill="originFill" />
    </svg>
    <span v-if="showText && !trace?.points.length" class="absolute inset-0 flex items-center justify-center px-3 text-center text-[11px] text-white/45">
      {{ emptyLabel }}
    </span>
    <span
      v-if="showText && !compact && trace"
      class="pointer-events-none absolute bottom-1.5 right-2 text-[10px] tabular-nums text-white/45"
    >
      {{ Math.round(trace.totalX) }}, {{ Math.round(trace.totalY) }} raw
    </span>
  </div>
</template>

<style scoped>
.trace-axis {
  stroke: rgba(255, 255, 255, 0.11);
  stroke-width: 1;
  vector-effect: non-scaling-stroke;
}
.trace-current {
  fill: none;
  stroke-linecap: round;
  stroke-linejoin: round;
  vector-effect: non-scaling-stroke;
}
</style>
