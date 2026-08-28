import { computed, defineAsyncComponent, type Component, type ComputedRef, type Ref } from 'vue';
import { ChartSpline, Gauge, MoveHorizontal } from 'lucide-vue-next';
import {
  counterStrafingListening,
  counterStrafingSessionBusy,
  counterStrafingSessionError,
  counterStrafingSessionOperation,
  refreshCounterStrafingSession,
  toggleCounterStrafingListening,
} from '../composables/useCounterStrafingSession';
import { useHudEnvironmentState, type HudHost } from '../composables/useHudEnvironmentState';
import {
  hideCounterStrafingDesktopOverlays,
  hideAirStrafeSyncHud,
  hideRecoilTraceHud,
} from '@core/counter-strafing/native';
import {
  clearCounterStrafingRuntimeData,
  counterStrafingHasPreviewData,
  counterStrafingRuntimeAssessmentSnapshot,
  counterStrafingRuntimeSettings,
  counterStrafingRuntimeSnapshot,
  useCounterStrafingRuntimeState,
} from '../composables/useCounterStrafingRuntimeState';
import { airStrafeSyncSession } from '../composables/useAirStrafeSyncSession';
import { recoilTraceSession } from '../composables/useRecoilTraceSession';
import { airSessionCoordinationRate } from '@core/counter-strafing/types';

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
  readonly iconClass: string;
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
  hasData: computed(() => {
    const ignored = counterStrafingRuntimeSnapshot.value.gsiStatus.ignored;
    return counterStrafingRuntimeAssessmentSnapshot.value.records.length > 0
      || counterStrafingRuntimeSnapshot.value.shotRecords.length > 0
      || ignored.nonFirearm + ignored.invalidContext + ignored.notForeground
        + ignored.deadOrSpectating + ignored.emptyMagazine > 0;
  }),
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
    showAssessment: environment.hudHost.value === 'gameBarWidget'
      ? counterStrafingRuntimeSettings.value.gameBarWidget.showAssessmentChart
      : counterStrafingRuntimeSettings.value.assessmentHudVisible,
    showShooting: environment.hudHost.value === 'gameBarWidget'
      ? counterStrafingRuntimeSettings.value.gameBarWidget.showShootingChart
      : counterStrafingRuntimeSettings.value.hudVisible,
    assessmentOnTop: environment.hudHost.value === 'gameBarWidget'
      ? counterStrafingRuntimeSettings.value.gameBarWidget.assessmentOnTop
      : true,
    mode: counterStrafingPreviewAdapter.mode.value,
    snapshot: counterStrafingRuntimeSnapshot.value,
    assessmentSnapshot: counterStrafingRuntimeAssessmentSnapshot.value,
  })),
};

const recoilTraceHasPreviewData = computed(() => {
  const recoil = recoilTraceSession.snapshot.value;
  return Boolean(recoil?.active || recoil?.liveTrace || recoil?.lastTrace || recoil?.sessionSampleCount);
});

const recoilTracePreviewAdapter: HudModulePreviewAdapter = {
  mode: computed(() => resolveHudModulePreviewMode({
    listening: recoilTraceSession.listening.value,
    busy: recoilTraceSession.busy.value,
    operation: recoilTraceSession.operation.value,
    hasData: recoilTraceHasPreviewData.value,
  })),
  props: computed(() => ({
    mode: recoilTracePreviewAdapter.mode.value,
    snapshot: recoilTraceSession.snapshot.value,
    enabled: recoilTraceSession.listening.value,
  })),
};

const airStrafeSyncHasPreviewData = computed(() => {
  const airSync = airStrafeSyncSession.snapshot.value;
  return Boolean(airSync?.active || airSync?.lastRecord || airSync?.recentRecords.length);
});

const airStrafeSyncPreviewAdapter: HudModulePreviewAdapter = {
  mode: computed(() => resolveHudModulePreviewMode({
    listening: airStrafeSyncSession.listening.value,
    busy: airStrafeSyncSession.busy.value,
    operation: airStrafeSyncSession.operation.value,
    hasData: airStrafeSyncHasPreviewData.value,
  })),
  props: computed(() => ({
    mode: airStrafeSyncPreviewAdapter.mode.value,
    snapshot: airStrafeSyncSession.snapshot.value,
    enabled: airStrafeSyncSession.listening.value,
  })),
};

type IndependentAnalysisSession = typeof recoilTraceSession | typeof airStrafeSyncSession;

function createInputAnalysisController(
  session: IndependentAnalysisSession,
  hideOverlay: () => Promise<void>,
): HudModuleController {
  return {
    status: computed(() => resolveHudModuleStatus({
      listening: session.listening.value,
      busy: session.busy.value,
      operation: session.operation.value,
      error: session.error.value,
      hasDisplayMode: Boolean(environment.gameDisplayMode.value),
    })),
    listening: session.listening,
    busy: session.busy,
    error: session.error,
    async refresh() {
      try {
        await session.refresh();
      } catch (error) {
        session.error.value = error instanceof Error ? error.message : String(error);
      }
    },
    async start() {
      if (!environment.gameDisplayMode.value) {
        environment.requestDisplayModeDialog();
        return { ok: false, reason: 'display-mode-required', error: 'DISPLAY_MODE_REQUIRED' };
      }
      try {
        await session.start(environment.hudHost.value === 'desktopOverlay');
        return { ok: true };
      } catch (error) {
        return { ok: false, error: error instanceof Error ? error.message : String(error) };
      }
    },
    async stop() {
      if (!session.listening.value && !session.busy.value) return { ok: true };
      try {
        await session.stop();
        return { ok: true };
      } catch (error) {
        return { ok: false, error: error instanceof Error ? error.message : String(error) };
      }
    },
    async hideDesktopOverlays() {
      try {
        await hideOverlay();
        return { ok: true };
      } catch (error) {
        return { ok: false, error: error instanceof Error ? error.message : String(error) };
      }
    },
  };
}

const recoilTraceController = createInputAnalysisController(recoilTraceSession, hideRecoilTraceHud);
const airStrafeSyncController = createInputAnalysisController(airStrafeSyncSession, hideAirStrafeSyncHud);

const recoilTraceData: HudModuleDataCapability = {
  hasData: computed(() => recoilTraceSession.snapshot.value.sessionSampleCount > 0),
  busy: recoilTraceSession.clearBusy,
  metrics: computed(() => {
    const recoil = recoilTraceSession.snapshot.value;
    return [
      { id: 'samples', labelKey: 'home.metricSamples', value: String(recoil?.sessionSampleCount ?? 0) },
      { id: 'spread', labelKey: 'home.metricHorizontalSpread', value: String(Math.round(recoil?.horizontalDispersion ?? 0)), suffix: ' raw' },
      { id: 'repeatability', labelKey: 'home.metricRepeatability', value: String(Math.round((recoil?.repeatability ?? 0) * 100)), suffix: '%' },
    ];
  }),
  async clear() {
    try {
      await recoilTraceSession.clear();
      return { ok: true };
    } catch (error) {
      return { ok: false, error: error instanceof Error ? error.message : String(error) };
    }
  },
};

const airStrafeSyncData: HudModuleDataCapability = {
  hasData: computed(() => airStrafeSyncSession.snapshot.value.recentRecords.length > 0),
  busy: airStrafeSyncSession.clearBusy,
  metrics: computed(() => {
    const air = airStrafeSyncSession.snapshot.value;
    const coordination = air ? airSessionCoordinationRate(air) : null;
    return [
      { id: 'jumps', labelKey: 'home.metricValidJumps', value: String(air?.validJumpCount ?? 0) },
      {
        id: 'coordination',
        labelKey: 'home.metricCoordinationRate',
        value: coordination == null ? '—' : String(Math.round(coordination * 100)),
        suffix: coordination == null ? undefined : '%',
      },
      { id: 'accels', labelKey: 'home.metricAccelCount', value: String(air?.sessionAccelCount ?? 0) },
      { id: 'coverage', labelKey: 'home.metricCoverage', value: String(Math.round((air?.sessionCoverageRate ?? 0) * 100)), suffix: '%' },
    ];
  }),
  async clear() {
    try {
      await airStrafeSyncSession.clear();
      return { ok: true };
    } catch (error) {
      return { ok: false, error: error instanceof Error ? error.message : String(error) };
    }
  },
};

export const HUD_MODULES: readonly HudModuleDefinition[] = [
  {
    id: 'counter-strafing',
    titleKey: 'home.counterTitle',
    categoryKey: 'home.counterCategory',
    descriptionKey: 'home.counterDescription',
    icon: Gauge,
    iconClass: 'bg-accent/10 text-accent shadow-[inset_0_0_0_1px_rgb(74_144_226/0.20)]',
    preview: defineAsyncComponent(() => import('../components/home/CounterStrafingModulePreview.vue')),
    previewAdapter: counterStrafingPreviewAdapter,
    data: counterStrafingData,
    supportedHosts: ['desktopOverlay', 'gameBarWidget'],
    view: defineAsyncComponent(() => import('../views/CounterStrafingView.vue')),
    controller: counterStrafingController,
  },
  {
    id: 'recoil-trace',
    titleKey: 'home.recoilTraceTitle',
    categoryKey: 'home.recoilTraceCategory',
    descriptionKey: 'home.recoilTraceDescription',
    icon: ChartSpline,
    iconClass: 'bg-amber-500/12 text-amber-600 shadow-[inset_0_0_0_1px_rgb(245_158_11/0.22)]',
    preview: defineAsyncComponent(() => import('../components/home/RecoilTraceModulePreview.vue')),
    previewAdapter: recoilTracePreviewAdapter,
    data: recoilTraceData,
    supportedHosts: ['desktopOverlay', 'gameBarWidget'],
    view: defineAsyncComponent(() => import('../views/RecoilTraceView.vue')),
    controller: recoilTraceController,
  },
  {
    id: 'air-strafe-sync',
    titleKey: 'home.airStrafeSyncTitle',
    categoryKey: 'home.airStrafeSyncCategory',
    descriptionKey: 'home.airStrafeSyncDescription',
    icon: MoveHorizontal,
    iconClass: 'bg-violet-500/12 text-violet-600 shadow-[inset_0_0_0_1px_rgb(139_92_246/0.22)]',
    preview: defineAsyncComponent(() => import('../components/home/AirStrafeSyncModulePreview.vue')),
    previewAdapter: airStrafeSyncPreviewAdapter,
    data: airStrafeSyncData,
    supportedHosts: ['desktopOverlay', 'gameBarWidget'],
    view: defineAsyncComponent(() => import('../views/AirStrafeSyncView.vue')),
    controller: airStrafeSyncController,
  },
] as const;

export function getHudModule(id: HudModuleId): HudModuleDefinition {
  const module = HUD_MODULES.find((candidate) => candidate.id === id);
  if (!module) throw new Error(`Unknown HUD module: ${id}`);
  return module;
}
