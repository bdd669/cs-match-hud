<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import { Eye, Radio } from 'lucide-vue-next';
import {
  assessmentStdDevColor,
  assessmentSuccessRateColor,
  DEFAULT_COUNTER_STRAFING_SETTINGS,
  diffMsColor,
  type AssessmentTiming,
  type CounterStrafingAssessmentRecord,
  type CounterStrafingAssessmentSnapshot,
  type CounterStrafingSnapshot,
  type ShootingErrorRecord,
} from '@core/counter-strafing/types';
import type { HudModulePreviewMode } from '../../modules/hudModules';
import CounterStrafingLineChart from '../counter-strafing/CounterStrafingLineChart.vue';
import CounterStrafingCombo from '../counter-strafing/CounterStrafingCombo.vue';
import ShootingErrorBars from '../counter-strafing/ShootingErrorBars.vue';

const props = defineProps<{
  mode: HudModulePreviewMode;
  snapshot: CounterStrafingSnapshot;
  assessmentSnapshot: CounterStrafingAssessmentSnapshot;
  showAssessment: boolean;
  showShooting: boolean;
  assessmentOnTop: boolean;
}>();

const ASSESSMENT_DIFF_SEQUENCE = [
  -72.4, -21.7, -8.6, 1.1, 7.8, 46, -15.6, 2, -1.5, 9.4, -96.2, 28.8,
  0.7, -13.1, 6.4, 82, -24.7, 4.2, 1.8, -53.6, 8.9, -5.4, 38.1, -0.3,
] as const;

const SHOT_SPEED_SEQUENCE = [
  0.48, 0.72, 0.31, 1.08, 0.66, 1.42, 0.83, 0.24, 1.76, 0.58,
  0.91, 1.18, 0.45, 0.36, 1.51, 0.78, 0.27, 1.03, 0.62, 0.41,
] as const;

const MAP_BACKGROUNDS = [
  'https://www.csgo.com.cn/images/maps/jianying/map_nuke.jpg',
  'https://www.csgo.com.cn/images/maps/jianying/map_mirage.jpg',
  'https://www.csgo.com.cn/images/maps/jianying/map_inferno.jpg',
  'https://www.csgo.com.cn/images/maps/jianying/map_ancient.jpg',
  'https://www.csgo.com.cn/images/maps/jianying/map_anubis.jpg',
  'https://www.csgo.com.cn/images/maps/jianying/map_dust2.jpg',
] as const;

const PERFECT_THRESHOLD_MS = DEFAULT_COUNTER_STRAFING_SETTINGS.assessmentPerfectThresholdMs;
const SUCCESS_THRESHOLD_MS = DEFAULT_COUNTER_STRAFING_SETTINGS.assessmentSuccessThresholdMs;
const MAX_DIFF_MS = DEFAULT_COUNTER_STRAFING_SETTINGS.assessmentMaxDiffMs;

const { t } = useI18n();
const stageRef = ref<HTMLElement | null>(null);
const cardVisible = ref(true);
const reducedMotion = ref(false);
const sampleIndex = ref(18);
const frozenSnapshot = ref<CounterStrafingSnapshot | null>(null);
const frozenAssessmentSnapshot = ref<CounterStrafingAssessmentSnapshot | null>(null);
const mapBackgroundUrl = MAP_BACKGROUNDS[Math.floor(Math.random() * MAP_BACKGROUNDS.length)];
let sampleTimer: ReturnType<typeof window.setInterval> | null = null;
let visibilityObserver: IntersectionObserver | null = null;
let motionQuery: MediaQueryList | null = null;

function createAssessmentRecord(diffMs: number, index: number): CounterStrafingAssessmentRecord {
  const normalizedDiffMs = Math.round(
    Math.max(-MAX_DIFF_MS, Math.min(MAX_DIFF_MS, diffMs)) * 10,
  ) / 10;
  const isPerfect = Math.abs(normalizedDiffMs) <= PERFECT_THRESHOLD_MS;
  const isSuccess = Math.abs(normalizedDiffMs) <= SUCCESS_THRESHOLD_MS;
  const timing: AssessmentTiming = isPerfect
    ? 'perfect'
    : normalizedDiffMs < 0
      ? 'early'
      : 'late';
  const horizontal = index % 3 !== 2;

  return {
    axis: horizontal ? 'horizontal' : 'vertical',
    fromKey: horizontal ? (index % 2 === 0 ? 'A' : 'D') : (index % 2 === 0 ? 'W' : 'S'),
    toKey: horizontal ? (index % 2 === 0 ? 'D' : 'A') : (index % 2 === 0 ? 'S' : 'W'),
    diffMs: normalizedDiffMs,
    timing,
    timingLabel: '',
    isPerfect,
    isSuccess,
    timestampMs: 1_000_000 + index * 1_200,
    contextMode: 'enhanced',
  };
}

function createShotRecord(speedRatio: number, index: number): ShootingErrorRecord {
  const isStable = speedRatio <= 1;
  return {
    error: Math.min(1, Math.max(0, (speedRatio - 0.25) / 1.6)),
    scoreLabel: isStable ? 'stable' : 'moving',
    reason: isStable ? 'lowSpeedMovement' : speedRatio <= 1.35 ? 'counterStrafeBraking' : 'singleDirectionHeld',
    movementKeysDown: isStable ? 0 : 1,
    crouching: false,
    lastStopAgeMs: isStable ? 46 : 0,
    timingDiffMs: isStable ? 4 : -12,
    fireHeld: index % 5 === 4,
    sampleKind: index % 5 === 4 ? 'fireHeld' : 'fireDown',
    isStable,
    timestampMs: 1_000_000 + index * 1_200,
    estimatedSpeed: speedRatio * 0.34,
    accuracyThreshold: 0.34,
    speedRatio,
    stopSuccessAgeMs: isStable ? 38 : 0,
    counterStrafeActive: !isStable && speedRatio <= 1.35,
    axisConflict: false,
    shotSequenceIndex: index % 5 === 4 ? 2 : 1,
    contextMode: 'enhanced',
    weaponName: 'AK-47',
    shotConfirmed: true,
  };
}

const initialDemoAssessmentRecords = Array.from({ length: 18 }, (_, index) =>
  createAssessmentRecord(ASSESSMENT_DIFF_SEQUENCE[index], index));
const initialDemoShotRecords = Array.from({ length: 16 }, (_, index) =>
  createShotRecord(SHOT_SPEED_SEQUENCE[index], index));
const demoAssessmentRecords = ref([...initialDemoAssessmentRecords]);
const demoShotRecords = ref([...initialDemoShotRecords]);

function average(values: readonly number[]) {
  return values.reduce((sum, value) => sum + value, 0) / Math.max(1, values.length);
}

const demoAverageTiming = Math.round(average(initialDemoAssessmentRecords.map((record) => record.diffMs)));
const demoSuccessRate = Math.round(
  initialDemoAssessmentRecords.filter((record) => record.isSuccess).length
    / initialDemoAssessmentRecords.length * 100,
);
const demoTimingStdDev = Math.round(Math.sqrt(average(
  initialDemoAssessmentRecords.map((record) => (record.diffMs - demoAverageTiming) ** 2),
)));
const demoAverageError = average(initialDemoShotRecords.map((record) => record.error));
const demoStableRate = Math.round(
  initialDemoShotRecords.filter((record) => record.isStable).length
    / initialDemoShotRecords.length * 100,
);

const transitionFrozen = computed(() => props.mode === 'starting' || props.mode === 'stopping');
const sourceSnapshot = computed(() =>
  transitionFrozen.value && frozenSnapshot.value ? frozenSnapshot.value : props.snapshot,
);
const sourceAssessmentSnapshot = computed(() =>
  transitionFrozen.value && frozenAssessmentSnapshot.value
    ? frozenAssessmentSnapshot.value
    : props.assessmentSnapshot,
);
const hasRealData = computed(() =>
  sourceAssessmentSnapshot.value.records.length > 0
  || sourceSnapshot.value.shotRecords.length > 0,
);
const useDemoData = computed(() =>
  props.mode === 'demo' || (props.mode === 'starting' && !hasRealData.value),
);
const waiting = computed(() => props.mode === 'waiting');
const visibleSections = computed(() => {
  if (useDemoData.value) return ['assessment', 'shooting'] as const;
  const sections: Array<'assessment' | 'shooting'> = [];
  if (props.showAssessment) sections.push('assessment');
  if (props.showShooting) sections.push('shooting');
  if (!props.assessmentOnTop) sections.reverse();
  return sections;
});

const assessmentRecords = computed(() =>
  useDemoData.value ? demoAssessmentRecords.value : sourceAssessmentSnapshot.value.records,
);
const shotRecords = computed(() =>
  useDemoData.value ? demoShotRecords.value : sourceSnapshot.value.shotRecords,
);
const averageTiming = computed(() =>
  useDemoData.value ? demoAverageTiming : Math.round(sourceAssessmentSnapshot.value.avgDiffMs),
);
const successRate = computed(() =>
  useDemoData.value ? demoSuccessRate : Math.round(sourceAssessmentSnapshot.value.successRate),
);
const timingStdDev = computed(() =>
  useDemoData.value ? demoTimingStdDev : Math.round(sourceAssessmentSnapshot.value.stdDevMs),
);
const averageError = computed(() => useDemoData.value ? demoAverageError : sourceSnapshot.value.avgError);
const stableRate = computed(() =>
  useDemoData.value ? demoStableRate : Math.round(sourceSnapshot.value.stableRate),
);
const latestAssessment = computed(() => assessmentRecords.value.at(-1) ?? null);

const stateLabel = computed(() => t(`home.previewState.${props.mode}`));

function appendDemoSample() {
  const index = sampleIndex.value;
  demoAssessmentRecords.value = [
    ...demoAssessmentRecords.value.slice(-23),
    createAssessmentRecord(ASSESSMENT_DIFF_SEQUENCE[index % ASSESSMENT_DIFF_SEQUENCE.length], index),
  ];
  demoShotRecords.value = [
    ...demoShotRecords.value.slice(-17),
    createShotRecord(SHOT_SPEED_SEQUENCE[index % SHOT_SPEED_SEQUENCE.length], index),
  ];
  sampleIndex.value += 1;
}

function syncDemoTimer() {
  if (sampleTimer != null) {
    window.clearInterval(sampleTimer);
    sampleTimer = null;
  }
  if (props.mode !== 'demo' || !cardVisible.value || reducedMotion.value) return;
  sampleTimer = window.setInterval(appendDemoSample, 1_400);
}

function syncMotionPreference(event?: MediaQueryListEvent) {
  reducedMotion.value = event?.matches ?? motionQuery?.matches ?? false;
  syncDemoTimer();
}

watch(
  () => props.mode,
  (mode, previousMode) => {
    if (mode === 'starting' || mode === 'stopping') {
      frozenSnapshot.value = {
        ...props.snapshot,
        shotRecords: [...props.snapshot.shotRecords],
      };
      frozenAssessmentSnapshot.value = {
        ...props.assessmentSnapshot,
        records: [...props.assessmentSnapshot.records],
      };
    } else if (previousMode === 'starting' || previousMode === 'stopping') {
      frozenSnapshot.value = null;
      frozenAssessmentSnapshot.value = null;
    }
    syncDemoTimer();
  },
  { flush: 'sync' },
);
watch(cardVisible, syncDemoTimer);

onMounted(() => {
  motionQuery = window.matchMedia('(prefers-reduced-motion: reduce)');
  syncMotionPreference();
  motionQuery.addEventListener('change', syncMotionPreference);
  if ('IntersectionObserver' in window && stageRef.value) {
    visibilityObserver = new IntersectionObserver(([entry]) => {
      cardVisible.value = entry?.isIntersecting ?? true;
    }, { threshold: 0.08 });
    visibilityObserver.observe(stageRef.value);
  }
});

onUnmounted(() => {
  if (sampleTimer != null) window.clearInterval(sampleTimer);
  visibilityObserver?.disconnect();
  motionQuery?.removeEventListener('change', syncMotionPreference);
});
</script>

<template>
  <div ref="stageRef" class="relative h-full w-full min-h-0 min-w-0 max-w-full overflow-hidden bg-[#cbd0d5]">
    <img
      :src="mapBackgroundUrl"
      alt=""
      class="pointer-events-none absolute inset-0 h-full w-full scale-[1.06] object-cover blur-[3px] outline outline-1 -outline-offset-1 outline-black/10"
      draggable="false"
      decoding="async"
    />
    <div class="pointer-events-none absolute inset-0 bg-black/24" aria-hidden="true" />

    <div class="relative z-1 h-full w-full min-h-0 min-w-0 overflow-hidden p-2.5">
      <div class="relative h-full w-full min-h-0 min-w-0 overflow-hidden">
        <Transition name="preview-state" mode="out-in">
          <div
            v-if="waiting"
            key="waiting"
            class="absolute inset-0 flex min-h-0 min-w-0 flex-col items-center justify-center overflow-hidden px-2 text-center text-white"
          >
            <div class="flex size-9 shrink-0 items-center justify-center rounded-full bg-white/10 shadow-[inset_0_0_0_1px_rgb(255_255_255/0.13)]">
              <Radio class="size-4 text-white/80" aria-hidden="true" />
            </div>
            <p class="mt-3 max-w-full text-pretty text-[12px] font-semibold">{{ t('home.previewWaitingTitle') }}</p>
            <p class="mt-1 max-w-full text-pretty text-[10px] leading-4 text-white/64">{{ t('home.previewWaitingDescription') }}</p>
          </div>

          <div
            v-else-if="!useDemoData && visibleSections.length === 0"
            key="hidden"
            class="absolute inset-0 flex min-h-0 min-w-0 flex-col items-center justify-center overflow-hidden px-2 text-center text-white"
          >
            <Eye class="size-5 shrink-0 text-white/58" aria-hidden="true" />
            <p class="mt-2 text-[11px] font-medium">{{ t('home.previewAllHidden') }}</p>
          </div>

          <div v-else key="charts" class="absolute inset-0 flex min-h-0 min-w-0 flex-col gap-1.5 overflow-hidden">
            <section
              v-for="section in visibleSections"
              :key="section"
              class="hud-preview-window min-h-0 flex-1"
              :aria-label="section === 'assessment' ? t('home.assessmentFeed') : t('home.shootingFeed')"
            >
            <template v-if="section === 'assessment'">
              <div class="hud-preview-stats flex h-5 shrink-0 items-baseline gap-4 overflow-hidden px-2 pt-1">
                <div class="hud-preview-stat">
                  <span class="hud-preview-label">{{ t('hud.average') }}</span>
                  <span class="hud-preview-value tabular-nums" :style="{ color: diffMsColor(averageTiming) }">
                    {{ averageTiming > 0 ? '+' : '' }}{{ averageTiming }}ms
                  </span>
                </div>
                <div class="hud-preview-stat">
                  <span class="hud-preview-label">{{ t('hud.goodRate') }}</span>
                  <span class="hud-preview-value tabular-nums" :style="{ color: assessmentSuccessRateColor(successRate) }">
                    {{ successRate }}%
                  </span>
                </div>
                <div class="hud-preview-stat">
                  <span class="hud-preview-label">{{ t('hud.standardDeviation') }}</span>
                  <span class="hud-preview-value tabular-nums" :style="{ color: assessmentStdDevColor(timingStdDev) }">
                    {{ timingStdDev }}ms
                  </span>
                </div>
              </div>
              <div class="relative min-h-0 flex-1 px-1.5 pb-1">
                <CounterStrafingLineChart
                  :records="assessmentRecords"
                  :max-points="24"
                  :height="66"
                  :line-stroke-width="2"
                  ghost
                  compact
                  colored
                  class="h-full w-full"
                />
                <div class="assessment-preview-combo pointer-events-none absolute inset-0 z-10 flex items-center justify-center">
                  <CounterStrafingCombo :record="latestAssessment" variant="hud" />
                </div>
              </div>
            </template>

            <template v-else>
              <div class="hud-preview-stats flex h-5 shrink-0 items-baseline gap-4 overflow-hidden px-2 pt-1">
                <div class="hud-preview-stat">
                  <span class="hud-preview-label">{{ t('hud.error') }}</span>
                  <span class="hud-preview-value tabular-nums" :class="averageError <= 0.15 ? 'text-emerald-400' : averageError <= 0.35 ? 'text-amber-300' : 'text-rose-400'">
                    {{ averageError.toFixed(2) }}
                  </span>
                </div>
                <div class="hud-preview-stat">
                  <span class="hud-preview-label">{{ t('hud.stable') }}</span>
                  <span class="hud-preview-value tabular-nums" :class="stableRate >= 70 ? 'text-emerald-400' : stableRate >= 40 ? 'text-amber-300' : 'text-rose-400'">
                    {{ stableRate }}%
                  </span>
                </div>
              </div>
              <div class="min-h-0 flex-1 px-1 pb-1">
                <ShootingErrorBars
                  :records="shotRecords"
                  :max-points="18"
                  :height="54"
                  :width="400"
                  ghost
                  compact
                  :show-stable-bars="sourceSnapshot.hudShowStableBars"
                  :show-tap-markers="sourceSnapshot.hudShowTapMarkers"
                  class="h-full w-full"
                />
              </div>
            </template>
            </section>
          </div>
        </Transition>
      </div>

      <Transition name="preview-overlay">
        <div
          v-if="mode === 'starting' || mode === 'stopping'"
          class="absolute inset-0 z-20 flex items-center justify-center bg-black/18 backdrop-blur-[1px]"
          role="status"
        >
          <span class="rounded-full bg-black/45 px-3 py-1.5 text-[10px] font-semibold text-white shadow-[0_0_0_1px_rgb(255_255_255/0.12)]">
            {{ stateLabel }}
          </span>
        </div>
      </Transition>
    </div>
  </div>
</template>

<style scoped>
.hud-preview-window {
  display: flex;
  min-width: 0;
  width: calc(100% - 20px);
  margin-left: 10px;
  flex-direction: column;
  overflow: visible;
  background: transparent;
  font-family: 'Bahnschrift', 'Segoe UI', 'Microsoft YaHei', system-ui, sans-serif;
}

.hud-preview-stat {
  display: flex;
  flex-shrink: 0;
  align-items: baseline;
  gap: 4px;
  white-space: nowrap;
}

.hud-preview-label {
  color: rgb(255 255 255 / 0.72);
  font-size: 8px;
  font-weight: 500;
  letter-spacing: 0;
  line-height: 1;
  text-shadow: 0 1px 4px rgb(0 0 0 / 0.85);
}

.hud-preview-value {
  display: inline-block;
  min-width: 34px;
  font-size: 9px;
  font-weight: 700;
  letter-spacing: 0;
  line-height: 1;
  text-shadow: 0 1px 4px rgb(0 0 0 / 0.9);
}

.assessment-preview-combo :deep(.hud-combo-label) {
  font-size: 17px;
  line-height: 1;
  letter-spacing: 0;
  text-shadow: 0 1px 5px rgb(0 0 0 / 0.9);
}

.assessment-preview-combo :deep(.hud-combo-meta) {
  font-size: 9px;
  letter-spacing: 0;
  line-height: 1.1;
}

.preview-state-enter-active,
.preview-state-leave-active,
.preview-overlay-enter-active,
.preview-overlay-leave-active {
  transition: opacity 160ms ease-out;
}

.preview-state-enter-from,
.preview-state-leave-to,
.preview-overlay-enter-from,
.preview-overlay-leave-to {
  opacity: 0;
}

@media (prefers-reduced-motion: reduce) {
  .preview-state-enter-active,
  .preview-state-leave-active,
  .preview-overlay-enter-active,
  .preview-overlay-leave-active {
    transition-duration: 0ms;
  }
}
</style>
