<script setup lang="ts">
import { computed } from 'vue';
import type {
  AirStrafeDirectionState,
  AirStrafeSyncSnapshot,
} from '@core/counter-strafing/types';
import { localize as l } from '../../i18n';
import type { HudModulePreviewMode } from '../../modules/hudModules';
import AirStrafeSyncMeter from '../counter-strafing/AirStrafeSyncMeter.vue';
import { shouldUseInputAnalysisDemo } from './inputAnalysisPreview';
import { useRandomMapBackground } from './mapBackgrounds';
import { useInputAnalysisPreviewAnimation } from './useInputAnalysisPreviewAnimation';

const props = defineProps<{
  mode: HudModulePreviewMode;
  snapshot: AirStrafeSyncSnapshot;
  enabled: boolean;
}>();

const EMPTY: AirStrafeSyncSnapshot = {
  modelVersion: 2,
  revision: 0,
  listening: false,
  active: false,
  inputOnly: true,
  currentSyncRate: 0,
  currentCoordinationRate: 0,
  currentCoverageRate: 0,
  currentAccelCount: 0,
  elapsedMs: 0,
  inferredWindowMs: 755,
  directionState: 'idle',
  lastRecord: null,
  sessionSyncRate: 0,
  sessionCoordinationRate: 0,
  sessionCoverageRate: 0,
  sessionAccelCount: 0,
  validJumpCount: 0,
  droppedInputEvents: 0,
  recentRecords: [],
};

const airSync = computed(() => props.snapshot ?? EMPTY);
const mapBackgroundUrl = useRandomMapBackground();
const hasRealData = computed(() => Boolean(
  airSync.value.active || airSync.value.lastRecord || airSync.value.recentRecords.length,
));
const useDemo = computed(() => shouldUseInputAnalysisDemo(
  props.mode,
  props.enabled,
  hasRealData.value,
));
const AIR_WINDOW_MS = 755;
const AIR_HOLD_MS = 680;

type DemoStrafeSegment = {
  durationMs: number;
  state: AirStrafeDirectionState;
};

/** 一次标准 755ms 空中窗口：起跳后多次切向，切换瞬间短暂错配。 */
const DEMO_JUMPS: readonly DemoStrafeSegment[][] = [
  [
    { durationMs: 24, state: 'belowThreshold' },
    { durationMs: 226, state: 'rightMatched' },
    { durationMs: 28, state: 'rightOpposed' },
    { durationMs: 218, state: 'leftMatched' },
    { durationMs: 32, state: 'leftOpposed' },
    { durationMs: 227, state: 'rightMatched' },
  ],
  [
    { durationMs: 18, state: 'noKey' },
    { durationMs: 140, state: 'leftMatched' },
    { durationMs: 70, state: 'leftOpposed' },
    { durationMs: 50, state: 'bothKeys' },
    { durationMs: 150, state: 'rightMatched' },
    { durationMs: 55, state: 'rightOpposed' },
    { durationMs: 272, state: 'leftMatched' },
  ],
];

function turnDirection(state: AirStrafeDirectionState): -1 | 0 | 1 {
  if (state === 'leftMatched' || state === 'leftOpposed') return -1;
  if (state === 'rightMatched' || state === 'rightOpposed') return 1;
  return 0;
}

function isMatchedState(state: AirStrafeDirectionState) {
  return state === 'leftMatched' || state === 'rightMatched';
}

function isValidTurnState(state: AirStrafeDirectionState) {
  return state !== 'idle' && state !== 'belowThreshold';
}

function scoreDemoJump(segments: readonly DemoStrafeSegment[], elapsedMs: number) {
  const capped = Math.min(AIR_WINDOW_MS, Math.max(0, elapsedMs));
  let matchedMs = 0;
  let validTurnMs = 0;
  let opposedMs = 0;
  let overlapMs = 0;
  let deadAirMs = 0;
  let consumed = 0;
  let state: AirStrafeDirectionState = segments[0]?.state ?? 'idle';
  let previousDirection: -1 | 0 | 1 = 0;
  let pendingSwitchMs: number | null = null;
  let hasTurn = false;
  let pendingAccel = false;
  let accelCount = 0;
  const switchErrors: number[] = [];
  let missedSwitchCount = 0;

  for (const segment of segments) {
    const used = Math.min(segment.durationMs, capped - consumed);
    if (used <= 0) break;
    state = segment.state;
    const direction = turnDirection(segment.state);
    if (direction !== 0 && direction !== previousDirection) {
      if (pendingSwitchMs != null) missedSwitchCount += 1;
      previousDirection = direction;
      pendingSwitchMs = hasTurn ? 0 : null;
      hasTurn = true;
      pendingAccel = true;
    }
    if (isValidTurnState(segment.state)) validTurnMs += used;
    if (segment.state === 'leftOpposed' || segment.state === 'rightOpposed') opposedMs += used;
    if (segment.state === 'bothKeys') overlapMs += used;
    if (segment.state === 'noKey') deadAirMs += used;
    if (isMatchedState(segment.state)) {
      matchedMs += used;
      if (pendingAccel) {
        accelCount += 1;
        pendingAccel = false;
      }
      if (pendingSwitchMs != null) {
        switchErrors.push(pendingSwitchMs);
        pendingSwitchMs = null;
      }
    } else if (pendingSwitchMs != null) {
      pendingSwitchMs += used;
    }
    consumed += used;
  }
  if (pendingSwitchMs != null && capped >= AIR_WINDOW_MS) {
    missedSwitchCount += 1;
  }

  const denominator = Math.max(8, capped);
  return {
    state,
    matchedMs,
    validTurnMs,
    syncRate: matchedMs / denominator,
    coordinationRate: validTurnMs > 0 ? matchedMs / validTurnMs : 0,
    coverageRate: validTurnMs / denominator,
    opposedRate: opposedMs / denominator,
    overlapRate: overlapMs / denominator,
    deadAirRate: deadAirMs / denominator,
    accelCount,
    switchErrorMs: switchErrors.length === 0
      ? 0
      : switchErrors.reduce((sum, value) => sum + value, 0) / switchErrors.length,
    switchSampleCount: switchErrors.length,
    missedSwitchCount,
  };
}

const DEMO_JUMP_SCORES = DEMO_JUMPS.map((segments) => scoreDemoJump(segments, AIR_WINDOW_MS));
const DEMO_CYCLE_MS = AIR_WINDOW_MS + AIR_HOLD_MS;

const { root: previewRoot, elapsedMs: demoElapsedMs } = useInputAnalysisPreviewAnimation(useDemo);
const demoSnapshot = computed<AirStrafeSyncSnapshot>(() => {
  const cycleIndex = Math.floor(demoElapsedMs.value / DEMO_CYCLE_MS);
  const jumpIndex = cycleIndex % DEMO_JUMPS.length;
  const segments = DEMO_JUMPS[jumpIndex];
  const jumpElapsed = demoElapsedMs.value % DEMO_CYCLE_MS;
  const active = jumpElapsed < AIR_WINDOW_MS;
  const live = scoreDemoJump(segments, jumpElapsed);
  const finished = DEMO_JUMP_SCORES[jumpIndex];
  const previous = DEMO_JUMP_SCORES[(jumpIndex + DEMO_JUMPS.length - 1) % DEMO_JUMPS.length];
  const displayedScore = active ? previous : finished;
  const lastRecord = {
    modelVersion: 2,
    timestampMs: 1,
    durationMs: AIR_WINDOW_MS,
    syncRate: displayedScore.syncRate,
    coordinationRate: displayedScore.coordinationRate,
    coverageRate: displayedScore.coverageRate,
    opposedRate: displayedScore.opposedRate,
    overlapRate: displayedScore.overlapRate,
    deadAirRate: displayedScore.deadAirRate,
    validTurnMs: displayedScore.validTurnMs,
    matchedMs: displayedScore.matchedMs,
    accelCount: displayedScore.accelCount,
    switchErrorMs: displayedScore.switchErrorMs,
    switchOffsetMs: displayedScore.switchErrorMs,
    switchSampleCount: displayedScore.switchSampleCount,
    missedSwitchCount: displayedScore.missedSwitchCount,
    rated: true,
    inputOnly: true,
  };
  const sessionMatchedMs = DEMO_JUMP_SCORES.reduce((sum, jump) => sum + jump.matchedMs, 0);
  const sessionValidTurnMs = DEMO_JUMP_SCORES.reduce((sum, jump) => sum + jump.validTurnMs, 0);
  const sessionDurationMs = AIR_WINDOW_MS * DEMO_JUMP_SCORES.length;
  const sessionSyncRate = sessionMatchedMs / sessionDurationMs;
  const sessionCoordinationRate = sessionMatchedMs / sessionValidTurnMs;
  const sessionCoverageRate = sessionValidTurnMs / sessionDurationMs;

  const sessionAccelCount = DEMO_JUMP_SCORES.reduce((sum, jump) => sum + jump.accelCount, 0);

  return {
    ...EMPTY,
    active,
    inputOnly: true,
    currentSyncRate: active ? live.syncRate : finished.syncRate,
    currentCoordinationRate: active ? live.coordinationRate : finished.coordinationRate,
    currentCoverageRate: active ? live.coverageRate : finished.coverageRate,
    currentAccelCount: active ? live.accelCount : finished.accelCount,
    elapsedMs: Math.min(jumpElapsed, AIR_WINDOW_MS),
    inferredWindowMs: AIR_WINDOW_MS,
    directionState: active ? live.state : 'idle',
    lastRecord: cycleIndex === 0 && active ? null : lastRecord,
    sessionSyncRate,
    sessionCoordinationRate,
    sessionCoverageRate,
    sessionAccelCount,
    validJumpCount: 11 + cycleIndex + (active ? 0 : 1),
  };
});
const displayed = computed(() => useDemo.value ? demoSnapshot.value : airSync.value);
const sourceLabel = computed(() => {
  if (useDemo.value) return l('效果示例', 'Demo');
  if (props.mode === 'starting') return l('正在启动', 'Starting');
  if (props.mode === 'stopping') return l('正在停止', 'Stopping');
  return hasRealData.value ? l('本次记录', 'Session') : l('等待跳跃', 'Waiting');
});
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
    <span
      class="pointer-events-none absolute right-2 top-2 z-20 whitespace-nowrap rounded bg-black/45 px-1.5 py-1 text-[9px] font-semibold leading-none text-white/78 shadow-[inset_0_0_0_1px_rgb(255_255_255/0.12)] backdrop-blur-sm"
    >
      {{ sourceLabel }}
    </span>
    <AirStrafeSyncMeter class="relative h-full" :snapshot="displayed" />
  </div>
</template>
