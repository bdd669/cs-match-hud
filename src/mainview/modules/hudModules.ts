import { computed, defineAsyncComponent, type Component, type ComputedRef, type Ref } from 'vue';
import { Gauge } from 'lucide-vue-next';
import {
  counterStrafingListening,
  counterStrafingSessionBusy,
  counterStrafingSessionError,
  counterStrafingSessionOperation,
  refreshCounterStrafingSession,
  toggleCounterStrafingListening,
} from '../composables/useCounterStrafingSession';
import { useHudEnvironmentState, type HudHost } from '../composables/useHudEnvironmentState';
import { hideCounterStrafingDesktopOverlays } from '@core/counter-strafing/native';
import {
  clearCounterStrafingRuntimeData,
  counterStrafingHasData,
  counterStrafingHasPreviewData,
  counterStrafingRuntimeAssessmentSnapshot,
  counterStrafingRuntimeSettings,
  counterStrafingRuntimeSnapshot,
  useCounterStrafingRuntimeState,
} from '../composables/useCounterStrafingRuntimeState';

export type HudModuleId = string;
export type HudModuleStatus =
  | 'idle'
  | 'needsSetup'
  | 'starting'
  | 'running'
  | 'stopping'
  | 'degraded'
  | 'error';

export type HudModuleActionResult =
  | { ok: true }
  | { ok: false; reason?: 'display-mode-required'; error: string };

export type HudModulePreviewMode =
  | 'demo'
  | 'starting'
  | 'waiting'
  | 'live'
  | 'stopping'
  | 'result';

export interface HudModuleDataMetric {
  readonly id: string;
  readonly labelKey: string;
  readonly value: string;
  readonly suffix?: string;
  readonly subtitle?: string;
  readonly tone?: 'neutral' | 'success' | 'warning' | 'danger' | 'accent';
  readonly trend?: 'up' | 'down' | 'neutral';
}

export interface HudModuleDataCapability {
  readonly hasData: ComputedRef<boolean>;
  readonly busy: Readonly<Ref<boolean>>;
  readonly metrics: ComputedRef<readonly HudModuleDataMetric[]>;
  clear(): Promise<HudModuleActionResult>;
}

export interface HudModulePreviewAdapter {
  readonly mode: ComputedRef<HudModulePreviewMode>;
  readonly props: ComputedRef<Record<string, unknown>>;
}

export interface HudModuleController {
  readonly status: ComputedRef<HudModuleStatus>;
  readonly listening: Readonly<Ref<boolean>>;
  readonly busy: Readonly<Ref<boolean>>;
  readonly error: Readonly<Ref<string | null>>;
  refresh(): Promise<void>;
  start(): Promise<HudModuleActionResult>;
  stop(): Promise<HudModuleActionResult>;
  hideDesktopOverlays(): Promise<HudModuleActionResult>;
}

export interface HudModuleDefinition {
  readonly id: HudModuleId;
  readonly titleKey: string;
  readonly categoryKey: string;
  readonly descriptionKey: string;
  readonly icon: Component;
  readonly preview?: Component;
  readonly previewAdapter?: HudModulePreviewAdapter;
  readonly data?: HudModuleDataCapability;
  readonly supportedHosts: readonly HudHost[];
  readonly view: Component;
  readonly controller: HudModuleController;
}

export function resolveHudModuleStatus(input: {
  listening: boolean;
  busy: boolean;
  operation?: 'starting' | 'stopping' | null;
  error: string | null;
  hasDisplayMode: boolean;
}): HudModuleStatus {
  if (input.operation) return input.operation;
  if (input.busy) return input.listening ? 'stopping' : 'starting';
  if (input.error) return 'error';
  if (input.listening) return 'running';
  if (!input.hasDisplayMode) return 'needsSetup';
  return 'idle';
}

export function resolveHudModulePreviewMode(input: {
  listening: boolean;
  busy: boolean;
  operation?: 'starting' | 'stopping' | null;
  hasData: boolean;
}): HudModulePreviewMode {
  if (input.operation) return input.operation;
  if (input.busy) return input.listening ? 'stopping' : 'starting';
  if (input.listening) return input.hasData ? 'live' : 'waiting';
  return input.hasData ? 'result' : 'demo';
}

const environment = useHudEnvironmentState();
const runtimeState = useCounterStrafingRuntimeState();

const counterStrafingController: HudModuleController = {
  status: computed(() =>
    resolveHudModuleStatus({
      listening: counterStrafingListening.value,
      busy: counterStrafingSessionBusy.value,
      operation: counterStrafingSessionOperation.value,
      error: counterStrafingSessionError.value,
      hasDisplayMode: Boolean(environment.gameDisplayMode.value),
    }),
  ),
  listening: counterStrafingListening,
  busy: counterStrafingSessionBusy,
  error: counterStrafingSessionError,
  async refresh() {
    if (typeof window !== 'undefined' && !('__TAURI_INTERNALS__' in window)) {
      counterStrafingSessionError.value = null;
      return;
    }
    try {
      await Promise.all([
        refreshCounterStrafingSession(),
        runtimeState.initialize(),
      ]);
      counterStrafingSessionError.value = null;
    } catch (error) {
      counterStrafingSessionError.value = error instanceof Error ? error.message : String(error);
    }
  },
  async start() {
    if (!environment.gameDisplayMode.value) {
      environment.requestDisplayModeDialog();
      return {
        ok: false,
        reason: 'display-mode-required',
        error: 'DISPLAY_MODE_REQUIRED',
      };
    }
    const result = await toggleCounterStrafingListening({ toastOnError: false });
    return result.ok ? { ok: true } : result;
  },
  async stop() {
    if (!counterStrafingListening.value && !counterStrafingSessionBusy.value) return { ok: true };
    const result = await toggleCounterStrafingListening({ toastOnError: false });
    return result.ok ? { ok: true } : result;
  },
  async hideDesktopOverlays() {
    if (typeof window !== 'undefined' && !('__TAURI_INTERNALS__' in window)) {
      return { ok: true };
    }
    try {
      await hideCounterStrafingDesktopOverlays();
      return { ok: true };
    } catch (error) {
      return {
        ok: false,
        error: error instanceof Error ? error.message : String(error),
      };
    }
  },
};

const counterStrafingData: HudModuleDataCapability = {
  hasData: counterStrafingHasData,
  busy: runtimeState.clearBusy,
  metrics: computed(() => {
    const ignored = counterStrafingRuntimeSnapshot.value.gsiStatus.ignored;
    const filtered =
      ignored.nonFirearm
      + ignored.invalidContext
      + ignored.notForeground
      + ignored.deadOrSpectating
      + ignored.emptyMagazine;
    const assessmentRecords = counterStrafingRuntimeAssessmentSnapshot.value.records;
    const shotRecords = counterStrafingRuntimeSnapshot.value.shotRecords;
    const successRate = Math.round(counterStrafingRuntimeAssessmentSnapshot.value.successRate);
    const stableRate = Math.round(counterStrafingRuntimeSnapshot.value.stableRate);

    return [
      {
        id: 'assessment',
        labelKey: 'home.metricAssessment',
        value: String(assessmentRecords.length),
        subtitle: assessmentRecords.length > 0 ? `${successRate}%` : undefined,
        tone: assessmentRecords.length === 0 ? 'neutral' : successRate >= 75 ? 'success' : successRate >= 50 ? 'warning' : 'danger',
      },
      {
        id: 'shooting',
        labelKey: 'home.metricShooting',
        value: String(shotRecords.length),
        subtitle: shotRecords.length > 0 ? `${stableRate}%` : undefined,
        tone: shotRecords.length === 0 ? 'neutral' : stableRate >= 70 ? 'success' : stableRate >= 40 ? 'warning' : 'danger',
      },
      ...(filtered > 0 ? [{
        id: 'filtered',
        labelKey: 'home.metricFiltered',
        value: String(filtered),
        tone: 'neutral' as const,
      }] : []),
    ];
  }),
  async clear() {
    try {
      await clearCounterStrafingRuntimeData();
      return { ok: true };
    } catch (error) {
      return {
        ok: false,
        error: error instanceof Error ? error.message : String(error),
      };
    }
  },
};

const counterStrafingPreviewAdapter: HudModulePreviewAdapter = {
  mode: computed(() => resolveHudModulePreviewMode({
    listening: counterStrafingListening.value,
    busy: counterStrafingSessionBusy.value,
    operation: counterStrafingSessionOperation.value,
    hasData: counterStrafingHasPreviewData.value,
  })),
  props: computed(() => ({
    mode: counterStrafingPreviewAdapter.mode.value,
    snapshot: counterStrafingRuntimeSnapshot.value,
    assessmentSnapshot: counterStrafingRuntimeAssessmentSnapshot.value,
    showAssessment: environment.hudHost.value === 'gameBarWidget'
      ? counterStrafingRuntimeSettings.value.gamebarShowAssessmentChart
      : counterStrafingRuntimeSettings.value.assessmentHudVisible,
    showShooting: environment.hudHost.value === 'gameBarWidget'
      ? counterStrafingRuntimeSettings.value.gamebarShowShootingChart
      : counterStrafingRuntimeSettings.value.hudVisible,
    assessmentOnTop: environment.hudHost.value === 'gameBarWidget'
      ? counterStrafingRuntimeSettings.value.gamebarAssessmentOnTop
      : true,
  })),
};

export const HUD_MODULES: readonly HudModuleDefinition[] = [
  {
    id: 'counter-strafing',
    titleKey: 'home.counterTitle',
    categoryKey: 'home.counterCategory',
    descriptionKey: 'home.counterDescription',
    icon: Gauge,
    preview: defineAsyncComponent(() => import('../components/home/CounterStrafingModulePreview.vue')),
    previewAdapter: counterStrafingPreviewAdapter,
    data: counterStrafingData,
    supportedHosts: ['desktopOverlay', 'gameBarWidget'],
    view: defineAsyncComponent(() => import('../views/CounterStrafingView.vue')),
    controller: counterStrafingController,
  },
] as const;

export function getHudModule(id: HudModuleId): HudModuleDefinition {
  const module = HUD_MODULES.find((candidate) => candidate.id === id);
  if (!module) throw new Error(`Unknown HUD module: ${id}`);
  return module;
}
