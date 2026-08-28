import { computed, readonly, ref, shallowReadonly } from 'vue';
import type { UnlistenFn } from '@tauri-apps/api/event';
import {
  clearRecoilTraceRecords,
  getRecoilTraceSnapshot,
  onRecoilTraceLive,
  onRecoilTraceRecord,
  onRecoilTraceStatus,
  startRecoilTrace,
  stopRecoilTrace,
} from '@core/counter-strafing/native';
import type { RecoilTraceRecord, RecoilTraceSnapshot } from '@core/counter-strafing/types';
import {
  DEFAULT_RECOIL_TRACE_STROKE_COLOR,
  DEFAULT_RECOIL_TRACE_STROKE_WIDTH,
} from '@core/counter-strafing/hudDisplay';
import {
  INPUT_ANALYSIS_LIFECYCLE_TIMEOUT_MS,
  START_CONFIRM_TIMEOUT_MESSAGE,
  STOP_CONFIRM_TIMEOUT_MESSAGE,
  withTimeout,
} from './inputAnalysisLifecycle';

export type RecoilTraceOperation = 'starting' | 'stopping' | null;

function emptySnapshot(): RecoilTraceSnapshot {
  return {
    revision: 0,
    listening: false,
    active: false,
    contextAllowed: false,
    inputOnly: true,
    sampleValid: true,
    droppedInputEvents: 0,
    countsPerPixel: 10,
    strokeWidth: DEFAULT_RECOIL_TRACE_STROKE_WIDTH,
    strokeColor: DEFAULT_RECOIL_TRACE_STROKE_COLOR,
    liveTrace: null,
    lastTrace: null,
    averageTrace: [],
    sessionSampleCount: 0,
    horizontalDispersion: 0,
    verticalCompensation: 0,
    repeatability: 0,
    recentTraces: [],
  };
}

export const recoilTraceSnapshot = ref<RecoilTraceSnapshot>(emptySnapshot());
const busy = ref(false);
const clearBusy = ref(false);
const error = ref<string | null>(null);
const operation = ref<RecoilTraceOperation>(null);
const initialized = ref(false);
let initialization: Promise<void> | null = null;
let unlisteners: UnlistenFn[] = [];
let operationSeq = 0;

function applyStatus(next: RecoilTraceSnapshot) {
  if (next.revision < recoilTraceSnapshot.value.revision) return;
  recoilTraceSnapshot.value = next;
}

function applyLive(next: RecoilTraceSnapshot) {
  if (next.revision < recoilTraceSnapshot.value.revision) return;
  recoilTraceSnapshot.value = {
    ...next,
    recentTraces: recoilTraceSnapshot.value.recentTraces,
  };
}

function appendRecord(record: RecoilTraceRecord) {
  const records = recoilTraceSnapshot.value.recentTraces;
  if (records.at(-1)?.timestampMs === record.timestampMs) return;
  const nextRecords = [...records, record].slice(-100);
  recoilTraceSnapshot.value = {
    ...recoilTraceSnapshot.value,
    lastTrace: record,
    liveTrace: null,
    active: false,
    sessionSampleCount: Math.max(recoilTraceSnapshot.value.sessionSampleCount, nextRecords.length),
    recentTraces: nextRecords,
  };
}

async function initialize() {
  if (typeof window !== 'undefined' && !('__TAURI_INTERNALS__' in window)) return;
  if (initialized.value) return;
  if (initialization) return initialization;
  initialization = (async () => {
    unlisteners = await Promise.all([
      onRecoilTraceStatus(applyStatus),
      onRecoilTraceLive(applyLive),
      onRecoilTraceRecord(appendRecord),
    ]);
    applyStatus(await withTimeout(
      getRecoilTraceSnapshot(),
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
    getRecoilTraceSnapshot(),
    INPUT_ANALYSIS_LIFECYCLE_TIMEOUT_MS,
    START_CONFIRM_TIMEOUT_MESSAGE,
  );
  applyStatus(next);
  error.value = null;
  return next;
}

async function runLifecycle(target: boolean, showHud: boolean) {
  if (busy.value) throw new Error('Recoil trace is already processing another action.');
  const token = ++operationSeq;
  busy.value = true;
  operation.value = target ? 'starting' : 'stopping';
  error.value = null;
  const timeoutMessage = target ? START_CONFIRM_TIMEOUT_MESSAGE : STOP_CONFIRM_TIMEOUT_MESSAGE;
  try {
    await initialize();
    const next = await withTimeout(
      target ? startRecoilTrace(showHud) : stopRecoilTrace(),
      INPUT_ANALYSIS_LIFECYCLE_TIMEOUT_MS,
      timeoutMessage,
    );
    if (token !== operationSeq) return next;
    applyStatus(next);
    if (next.listening !== target) {
      throw new Error(target ? 'Recoil trace capture did not start.' : 'Recoil trace capture did not stop.');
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
  if (clearBusy.value) return recoilTraceSnapshot.value;
  clearBusy.value = true;
  error.value = null;
  try {
    const next = await clearRecoilTraceRecords();
    applyStatus(next);
    return next;
  } catch (cause) {
    error.value = cause instanceof Error ? cause.message : String(cause);
    throw cause;
  } finally {
    clearBusy.value = false;
  }
}

export const recoilTraceSession = {
  snapshot: shallowReadonly(recoilTraceSnapshot),
  listening: computed(() => recoilTraceSnapshot.value.listening),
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
