import { computed, readonly, ref, shallowReadonly } from 'vue';
import type { UnlistenFn } from '@tauri-apps/api/event';
import {
  clearAirStrafeSyncRecords,
  getAirStrafeSyncSnapshot,
  onAirStrafeSyncLive,
  onAirStrafeSyncRecord,
  onAirStrafeSyncStatus,
  startAirStrafeSync,
  stopAirStrafeSync,
} from '@core/counter-strafing/native';
import type { AirStrafeSyncRecord, AirStrafeSyncSnapshot } from '@core/counter-strafing/types';
import {
  INPUT_ANALYSIS_LIFECYCLE_TIMEOUT_MS,
  START_CONFIRM_TIMEOUT_MESSAGE,
  STOP_CONFIRM_TIMEOUT_MESSAGE,
  withTimeout,
} from './inputAnalysisLifecycle';

export type AirStrafeSyncOperation = 'starting' | 'stopping' | null;

function emptySnapshot(): AirStrafeSyncSnapshot {
  return {
    modelVersion: 2,
    revision: 0,
    listening: false,
    active: false,
    contextAllowed: false,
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
}

export const airStrafeSyncSnapshot = ref<AirStrafeSyncSnapshot>(emptySnapshot());
const busy = ref(false);
const clearBusy = ref(false);
const error = ref<string | null>(null);
const operation = ref<AirStrafeSyncOperation>(null);
const initialized = ref(false);
let initialization: Promise<void> | null = null;
let unlisteners: UnlistenFn[] = [];
let operationSeq = 0;

function applyStatus(next: AirStrafeSyncSnapshot) {
  if (next.revision < airStrafeSyncSnapshot.value.revision) return;
  airStrafeSyncSnapshot.value = next;
}

function applyLive(next: AirStrafeSyncSnapshot) {
  if (next.revision < airStrafeSyncSnapshot.value.revision) return;
  airStrafeSyncSnapshot.value = {
    ...next,
    recentRecords: airStrafeSyncSnapshot.value.recentRecords,
  };
}

function appendRecord(record: AirStrafeSyncRecord) {
  const records = airStrafeSyncSnapshot.value.recentRecords;
  if (records.at(-1)?.timestampMs === record.timestampMs) return;
  const nextRecords = [...records, record].slice(-100);
  const rated = nextRecords.filter((candidate) => candidate.rated);
  const totalDurationMs = rated.reduce((sum, candidate) => sum + candidate.durationMs, 0);
  const totalValidTurnMs = rated.reduce((sum, candidate) => sum + candidate.validTurnMs, 0);
  const totalMatchedMs = rated.reduce((sum, candidate) => sum + candidate.matchedMs, 0);
  airStrafeSyncSnapshot.value = {
    ...airStrafeSyncSnapshot.value,
    modelVersion: record.modelVersion ?? airStrafeSyncSnapshot.value.modelVersion,
    active: false,
    lastRecord: record,
    currentSyncRate: record.syncRate,
    currentCoordinationRate: record.coordinationRate,
    currentCoverageRate: record.coverageRate,
    currentAccelCount: record.accelCount,
    sessionSyncRate: totalDurationMs > 0 ? totalMatchedMs / totalDurationMs : 0,
    sessionCoordinationRate: totalValidTurnMs > 0 ? totalMatchedMs / totalValidTurnMs : 0,
    sessionCoverageRate: totalDurationMs > 0 ? totalValidTurnMs / totalDurationMs : 0,
    sessionAccelCount: rated.reduce((sum, candidate) => sum + candidate.accelCount, 0),
    validJumpCount: rated.length,
    recentRecords: nextRecords,
  };
}

async function initialize() {
  if (typeof window !== 'undefined' && !('__TAURI_INTERNALS__' in window)) return;
  if (initialized.value) return;
  if (initialization) return initialization;
  initialization = (async () => {
    unlisteners = await Promise.all([
      onAirStrafeSyncStatus(applyStatus),
      onAirStrafeSyncLive(applyLive),
      onAirStrafeSyncRecord(appendRecord),
    ]);
    applyStatus(await withTimeout(
      getAirStrafeSyncSnapshot(),
      INPUT_ANALYSIS_LIFECYCLE_TIMEOUT_MS,
      START_CONFIRM_TIMEOUT_MESSAGE,
    ));
    initialized.value = true;
  })().catch(async (cause) => {
    await Promise.all(unlisteners.map((unlisten) => unlisten()));
    unlisteners = [];
    error.value = cause instanceof Error ? cause.message : String(cause);
    throw cause;
  }).finally(() => {
    initialization = null;
  });
  return initialization;
}

async function refresh() {
  if (typeof window !== 'undefined' && !('__TAURI_INTERNALS__' in window)) return null;
  await initialize();
  const next = await withTimeout(
    getAirStrafeSyncSnapshot(),
    INPUT_ANALYSIS_LIFECYCLE_TIMEOUT_MS,
    START_CONFIRM_TIMEOUT_MESSAGE,
  );
  applyStatus(next);
  error.value = null;
  return next;
}

async function runLifecycle(target: boolean, showHud: boolean) {
  if (busy.value) throw new Error('Air-strafe sync is already processing another action.');
  const token = ++operationSeq;
  busy.value = true;
  operation.value = target ? 'starting' : 'stopping';
  error.value = null;
  const timeoutMessage = target ? START_CONFIRM_TIMEOUT_MESSAGE : STOP_CONFIRM_TIMEOUT_MESSAGE;
  try {
    await initialize();
    const next = await withTimeout(
      target ? startAirStrafeSync(showHud) : stopAirStrafeSync(),
      INPUT_ANALYSIS_LIFECYCLE_TIMEOUT_MS,
      timeoutMessage,
    );
    if (token !== operationSeq) return next;
    applyStatus(next);
    if (next.listening !== target) {
      throw new Error(target ? 'Air-strafe sync capture did not start.' : 'Air-strafe sync capture did not stop.');
    }
    return next;
  } catch (cause) {
    if (token === operationSeq) {
      try {
        await refresh();
      } catch {
        // Keep the original timeout/error; status events may still converge.
      }
      error.value = cause instanceof Error ? cause.message : String(cause);
    }
    throw cause;
  } finally {
    if (token === operationSeq) {
      busy.value = false;
      operation.value = null;
    }
  }
}

async function clear() {
  if (clearBusy.value) return airStrafeSyncSnapshot.value;
  clearBusy.value = true;
  error.value = null;
  try {
    const next = await clearAirStrafeSyncRecords();
    applyStatus(next);
    return next;
  } catch (cause) {
    error.value = cause instanceof Error ? cause.message : String(cause);
    throw cause;
  } finally {
    clearBusy.value = false;
  }
}

export const airStrafeSyncSession = {
  snapshot: shallowReadonly(airStrafeSyncSnapshot),
  listening: computed(() => airStrafeSyncSnapshot.value.listening),
  busy: readonly(busy),
  clearBusy: readonly(clearBusy),
  error,
  operation: readonly(operation),
  initialized: readonly(initialized),
  initialize,
  refresh,
  start: (showHud: boolean) => runLifecycle(true, showHud),
  stop: () => runLifecycle(false, false),
  clear,
};
