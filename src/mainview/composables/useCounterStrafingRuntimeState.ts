import { computed, readonly, ref } from 'vue';
import type { UnlistenFn } from '@tauri-apps/api/event';
import {
  clearCounterStrafingSessionData,
  getCounterStrafingAssessmentSnapshot,
  getCounterStrafingSnapshot,
  loadCounterStrafingSettings,
  onCounterStrafingAssessmentRecord,
  onCounterStrafingAssessmentSnapshot,
  onCounterStrafingGsiStatus,
  onCounterStrafingSettings,
  onCounterStrafingShot,
  onCounterStrafingSnapshot,
  onCounterStrafingStatus,
  saveCounterStrafingSettings,
} from '@core/counter-strafing/native';
import {
  appendAssessmentRecord,
  appendShotRecord,
  mergeCounterStrafingAssessmentSnapshot,
  mergeCounterStrafingSnapshot,
} from '@core/counter-strafing/mergeCounterStrafingSnapshot';
import {
  DEFAULT_GSI_STATUS,
  DEFAULT_COUNTER_STRAFING_SETTINGS,
  mergeCounterStrafingSettings,
  type CounterStrafingAssessmentSnapshot,
  type CounterStrafingSessionDataSnapshot,
  type CounterStrafingSnapshot,
} from '@core/counter-strafing/types';

const hasTauriRuntime =
  typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

function emptyShootingSnapshot(): CounterStrafingSnapshot {
  return {
    active: false,
    listening: false,
    hudVisible: false,
    hudShowStableBars: true,
    hudShowTapMarkers: true,
    hudStatTextScale: 1,
    hudLineStrokeWidth: 1.5,
    hudAssessmentChartOpacity: 1,
    hudShootingChartOpacity: 1,
    hudContentMode: 'all',
    shotRecords: [],
    avgError: 0,
    stableRate: 0,
    lastShot: null,
    gsiStatus: {
      ...DEFAULT_GSI_STATUS,
      ignored: { ...DEFAULT_GSI_STATUS.ignored },
    },
  };
}

function emptyAssessmentSnapshot(): CounterStrafingAssessmentSnapshot {
  return {
    active: false,
    listening: false,
    hudVisible: false,
    records: [],
    avgDiffMs: 0,
    successRate: 0,
    stdDevMs: 0,
    tendency: 'normal',
    tendencyLabel: '',
    lastRecord: null,
  };
}

export const counterStrafingRuntimeSnapshot = ref<CounterStrafingSnapshot>(emptyShootingSnapshot());
export const counterStrafingRuntimeAssessmentSnapshot = ref<CounterStrafingAssessmentSnapshot>(
  emptyAssessmentSnapshot(),
);
export const counterStrafingRuntimeSettings = ref({ ...DEFAULT_COUNTER_STRAFING_SETTINGS });
const snapshot = counterStrafingRuntimeSnapshot;
const assessmentSnapshot = counterStrafingRuntimeAssessmentSnapshot;
const clearBusy = ref(false);
const clearError = ref<string | null>(null);
const initialized = ref(false);
const shootingHistoryLimit = ref(300);
const assessmentHistoryLimit = ref(300);

let initializationPromise: Promise<void> | null = null;
let unlisteners: UnlistenFn[] = [];

export const counterStrafingHasData = computed(() => {
  const ignored = snapshot.value.gsiStatus.ignored;
  const ignoredCount =
    ignored.nonFirearm
    + ignored.invalidContext
    + ignored.notForeground
    + ignored.deadOrSpectating
    + ignored.emptyMagazine;
  return assessmentSnapshot.value.records.length > 0
    || snapshot.value.shotRecords.length > 0
    || ignoredCount > 0;
});

export const counterStrafingHasPreviewData = computed(
  () => assessmentSnapshot.value.records.length > 0
    || snapshot.value.shotRecords.length > 0,
);

export function applyCounterStrafingShootingSnapshot(next: CounterStrafingSnapshot) {
  snapshot.value = mergeCounterStrafingSnapshot(snapshot.value, next);
  if (next.keyMap) {
    counterStrafingRuntimeSettings.value = {
      ...counterStrafingRuntimeSettings.value,
      keyMap: next.keyMap,
    };
  }
}

export function applyCounterStrafingAssessmentSnapshot(
  next: CounterStrafingAssessmentSnapshot,
) {
  assessmentSnapshot.value = mergeCounterStrafingAssessmentSnapshot(
    assessmentSnapshot.value,
    next,
  );
}

export function configureCounterStrafingHistoryLimits(input: {
  shooting: number;
  assessment: number;
}) {
  shootingHistoryLimit.value = Math.max(1, input.shooting);
  assessmentHistoryLimit.value = Math.max(1, input.assessment);
}

export async function refreshCounterStrafingRuntimeState() {
  if (!hasTauriRuntime) return;
  const [shooting, assessment, settings] = await Promise.all([
    getCounterStrafingSnapshot(),
    getCounterStrafingAssessmentSnapshot(),
    loadCounterStrafingSettings(),
  ]);
  applyCounterStrafingShootingSnapshot(shooting);
  applyCounterStrafingAssessmentSnapshot(assessment);
  counterStrafingRuntimeSettings.value = mergeCounterStrafingSettings(settings);
  configureCounterStrafingHistoryLimits({
    shooting: counterStrafingRuntimeSettings.value.historyLimit,
    assessment: counterStrafingRuntimeSettings.value.assessmentHistoryLimit,
  });
}

export async function initializeCounterStrafingRuntimeState() {
  if (!hasTauriRuntime || initialized.value) return;
  if (initializationPromise) return initializationPromise;

  initializationPromise = (async () => {
    await refreshCounterStrafingRuntimeState();
    unlisteners = await Promise.all([
      onCounterStrafingShot((record) => {
        snapshot.value = {
          ...snapshot.value,
          shotRecords: appendShotRecord(
            snapshot.value.shotRecords,
            record,
            shootingHistoryLimit.value,
          ),
          lastShot: record,
        };
      }),
      onCounterStrafingSnapshot(applyCounterStrafingShootingSnapshot),
      onCounterStrafingStatus(applyCounterStrafingShootingSnapshot),
      onCounterStrafingGsiStatus((gsiStatus) => {
        snapshot.value = { ...snapshot.value, gsiStatus };
      }),
      onCounterStrafingAssessmentRecord((record) => {
        assessmentSnapshot.value = {
          ...assessmentSnapshot.value,
          records: appendAssessmentRecord(
            assessmentSnapshot.value.records,
            record,
            assessmentHistoryLimit.value,
          ),
          lastRecord: record,
        };
      }),
      onCounterStrafingAssessmentSnapshot(applyCounterStrafingAssessmentSnapshot),
      onCounterStrafingSettings((next) => {
        counterStrafingRuntimeSettings.value = mergeCounterStrafingSettings(next);
      }),
    ]);
    initialized.value = true;
  })().catch(async (error) => {
    await Promise.all(unlisteners.map((unlisten) => unlisten()));
    unlisteners = [];
    throw error;
  }).finally(() => {
    initializationPromise = null;
  });

  return initializationPromise;
}

export async function clearCounterStrafingRuntimeData(): Promise<CounterStrafingSessionDataSnapshot> {
  if (clearBusy.value) {
    return {
      shooting: snapshot.value,
      assessment: assessmentSnapshot.value,
    };
  }
  clearBusy.value = true;
  clearError.value = null;
  try {
    const result = await clearCounterStrafingSessionData();
    snapshot.value = result.shooting;
    assessmentSnapshot.value = result.assessment;
    return result;
  } catch (error) {
    clearError.value = error instanceof Error ? error.message : String(error);
    throw error;
  } finally {
    clearBusy.value = false;
  }
}

export async function toggleGsiEnhancementEnabled(target?: boolean): Promise<boolean> {
  const next = target ?? !counterStrafingRuntimeSettings.value.gsiEnhancementEnabled;
  if (!hasTauriRuntime) {
    counterStrafingRuntimeSettings.value = {
      ...counterStrafingRuntimeSettings.value,
      gsiEnhancementEnabled: next,
    };
    return next;
  }
  const nextSettings = {
    ...counterStrafingRuntimeSettings.value,
    gsiEnhancementEnabled: next,
  };
  const updatedSnapshot = await saveCounterStrafingSettings(nextSettings);
  applyCounterStrafingShootingSnapshot(updatedSnapshot);
  counterStrafingRuntimeSettings.value = nextSettings;
  return next;
}

export function useCounterStrafingRuntimeState() {
  return {
    snapshot: readonly(snapshot),
    assessmentSnapshot: readonly(assessmentSnapshot),
    settings: readonly(counterStrafingRuntimeSettings),
    hasData: counterStrafingHasData,
    clearBusy: readonly(clearBusy),
    clearError: readonly(clearError),
    initialized: readonly(initialized),
    initialize: initializeCounterStrafingRuntimeState,
    refresh: refreshCounterStrafingRuntimeState,
    clear: clearCounterStrafingRuntimeData,
    toggleGsiEnhancement: toggleGsiEnhancementEnabled,
  };
}
