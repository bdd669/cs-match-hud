import type { HudContentMode } from './hudDisplay';
import {
  clampHudBackgroundColor,
  clampHudContentMode,
  clampRecoilTraceStrokeColor,
  clampRecoilTraceStrokeWidth,
  DEFAULT_HUD_BACKGROUND_COLOR,
  DEFAULT_RECOIL_TRACE_STROKE_COLOR,
  DEFAULT_RECOIL_TRACE_STROKE_WIDTH,
} from './hudDisplay';

export type BindingRole =
  | 'forward'
  | 'back'
  | 'left'
  | 'right'
  | 'crouch'
  | 'fire'
  | 'jumpPrimary'
  | 'jumpSecondary';

export type WheelDirection = 'up' | 'down';

export type InputBinding =
  | { kind: 'keyboard'; vk: number; label: string }
  | { kind: 'mouse'; button: number; label: string }
  | { kind: 'wheel'; direction: WheelDirection; label: string }
  | { kind: 'disabled'; label: string };

export interface CounterStrafingKeyMap {
  forward: InputBinding;
  back: InputBinding;
  left: InputBinding;
  right: InputBinding;
  crouch: InputBinding;
  fire: InputBinding;
  jumpPrimary: InputBinding;
  jumpSecondary: InputBinding;
}

export type ShootingErrorReason =
  | 'crouching'
  | 'noMovement'
  | 'singleDirectionHeld'
  | 'multipleDirectionsHeld'
  | 'recentStop'
  | 'axisConflict'
  | 'counterStrafeBraking'
  | 'naturalDeceleration'
  | 'crouchGrace'
  | 'lowSpeedMovement';

export type FireSampleKind = 'fireDown' | 'fireHeld';
export type SampleContextMode = 'basic' | 'enhanced';
export type GsiConnectionState =
  | 'disabled'
  | 'notConfigured'
  | 'waitingForGame'
  | 'connected'
  | 'stale'
  | 'portConflict'
  | 'error';

export interface GsiIgnoredCounts {
  nonFirearm: number;
  invalidContext: number;
  notForeground: number;
  deadOrSpectating: number;
  emptyMagazine: number;
}

export interface GsiStatus {
  enabled: boolean;
  configured: boolean;
  connectionState: GsiConnectionState;
  restartRequired: boolean;
  configPath?: string | null;
  lastUpdateAgeMs?: number | null;
  activeWeapon?: string | null;
  ignored: GsiIgnoredCounts;
  message?: string | null;
}

export const DEFAULT_GSI_STATUS: GsiStatus = {
  enabled: false,
  configured: false,
  connectionState: 'disabled',
  restartRequired: false,
  ignored: {
    nonFirearm: 0,
    invalidContext: 0,
    notForeground: 0,
    deadOrSpectating: 0,
    emptyMagazine: 0,
  },
};

export interface ShootingErrorRecord {
  error: number;
  scoreLabel: string;
  reason: ShootingErrorReason;
  movementKeysDown: number;
  crouching: boolean;
  lastStopAgeMs: number;
  timingDiffMs: number;
  fireHeld: boolean;
  sampleKind: FireSampleKind;
  isStable: boolean;
  timestampMs: number;
  estimatedSpeed: number;
  accuracyThreshold: number;
  speedRatio: number;
  stopSuccessAgeMs: number;
  counterStrafeActive: boolean;
  axisConflict: boolean;
  fireSampleDelayed?: boolean;
  crouchGraceActive?: boolean;
  shotSequenceIndex?: number;
  contextMode?: SampleContextMode;
  weaponName?: string | null;
  shotConfirmed?: boolean;
}

export type { HudContentMode } from './hudDisplay';

export type HudAnchor =
  | 'topLeft'
  | 'topCenter'
  | 'topRight'
  | 'bottomLeft'
  | 'bottomCenter'
  | 'bottomRight';

export interface TracePoint {
  t: number;
  x: number;
  y: number;
}

export type RecoilTrimReason = 'none' | 'gsiTailBound' | 'gsiChangePoint' | 'basicOutlier';
export type RecoilShotConfirmationMode = 'none' | 'gsiAmmoDrop';

export interface RecoilTraceRecord {
  timestampMs: number;
  durationMs: number;
  inputOnly: boolean;
  points: TracePoint[];
  totalX: number;
  totalY: number;
  rawDurationMs?: number;
  trimmedTailMs?: number;
  trimReason?: RecoilTrimReason;
  shotConfirmationMode?: RecoilShotConfirmationMode;
}

export interface RawInputDiagnostics {
  receivedEvents: number;
  relevantEvents: number;
  droppedEvents: number;
  lastInputAgeMs?: number | null;
  queuePeak: number;
}

export interface RecoilTraceSnapshot {
  revision: number;
  listening: boolean;
  active: boolean;
  contextAllowed?: boolean;
  inputOnly: boolean;
  sampleValid: boolean;
  invalidReason?: string | null;
  droppedInputEvents: number;
  inputDiagnostics?: RawInputDiagnostics;
  hudVisible?: boolean;
  hudLocked?: boolean;
  hudOpacity?: number;
  hudBackgroundColor?: string;
  countsPerPixel: number;
  strokeWidth?: number;
  strokeColor?: string;
  liveTrace?: RecoilTraceRecord | null;
  lastTrace?: RecoilTraceRecord | null;
  sessionSampleCount: number;
  verticalCompensation: number;
  recentTraces: RecoilTraceRecord[];
}

export type AirStrafeDirectionState =
  | 'idle'
  | 'leftMatched'
  | 'rightMatched'
  | 'leftOpposed'
  | 'rightOpposed'
  | 'bothKeys'
  | 'noKey'
  | 'belowThreshold';

export interface AirStrafeSyncRecord {
  modelVersion?: number;
  timestampMs: number;
  durationMs: number;
  syncRate: number;
  coordinationRate?: number;
  coverageRate: number;
  opposedRate?: number;
  overlapRate?: number;
  deadAirRate?: number;
  validTurnMs: number;
  matchedMs: number;
  accelCount: number;
  switchErrorMs: number;
  switchOffsetMs?: number;
  switchSampleCount?: number;
  missedSwitchCount?: number;
  rated: boolean;
  invalidReason?: string | null;
  inputOnly: boolean;
}

export interface AirStrafeSyncSnapshot {
  modelVersion?: number;
  revision: number;
  listening: boolean;
  active: boolean;
  contextAllowed?: boolean;
  inputOnly: boolean;
  currentSyncRate: number;
  currentCoordinationRate?: number;
  currentCoverageRate: number;
  currentAccelCount: number;
  elapsedMs: number;
  inferredWindowMs: number;
  directionState: AirStrafeDirectionState;
  lastRecord?: AirStrafeSyncRecord | null;
  sessionSyncRate: number;
  sessionCoordinationRate?: number;
  sessionCoverageRate: number;
  sessionAccelCount: number;
  validJumpCount: number;
  droppedInputEvents: number;
  inputDiagnostics?: RawInputDiagnostics;
  hudVisible?: boolean;
  hudLocked?: boolean;
  hudOpacity?: number;
  hudBackgroundColor?: string;
  leftKeyLabel?: string;
  rightKeyLabel?: string;
  recentRecords: AirStrafeSyncRecord[];
}

function clampAirRate(value: number): number {
  return Math.min(1, Math.max(0, value));
}

function compatibleAirCoordinationRate(
  directRate: number | undefined,
  syncRate: number,
  coverageRate: number,
): number | null {
  if (!Number.isFinite(coverageRate) || coverageRate <= 0) return null;
  if (directRate != null && Number.isFinite(directRate)) return clampAirRate(directRate);
  if (!Number.isFinite(syncRate)) return null;
  return clampAirRate(syncRate / coverageRate);
}

/** Reads v2 coordination directly and derives the same proxy from v1 records. */
export function airRecordCoordinationRate(record: AirStrafeSyncRecord): number | null {
  return compatibleAirCoordinationRate(
    record.coordinationRate,
    record.syncRate,
    record.coverageRate,
  );
}

/** Reads live/final coordination while preserving compatibility with v1 snapshots. */
export function airCurrentCoordinationRate(snapshot: AirStrafeSyncSnapshot): number | null {
  return compatibleAirCoordinationRate(
    snapshot.currentCoordinationRate,
    snapshot.currentSyncRate,
    snapshot.currentCoverageRate,
  );
}

/** Reads the session's raw-total coordination rate, with a v1 fallback. */
export function airSessionCoordinationRate(snapshot: AirStrafeSyncSnapshot): number | null {
  return compatibleAirCoordinationRate(
    snapshot.sessionCoordinationRate,
    snapshot.sessionSyncRate,
    snapshot.sessionCoverageRate,
  );
}

export type HudLayoutMode = 'panel' | 'canvas';

export interface HudModulePlacement {
  id: string;
  visible: boolean;
  locked: boolean;
  monitorId?: string | null;
  u: number;
  v: number;
  width: number;
  height: number;
  opacity: number;
  zIndex: number;
}

export interface HudLayoutProfile {
  mode: HudLayoutMode;
  canvasWidth: number;
  canvasHeight: number;
  modules: HudModulePlacement[];
}

export interface HudLayoutDocument {
  version: number;
  gameBarMode: HudLayoutMode;
  desktop: HudLayoutProfile;
  gameBarPanel: HudLayoutProfile;
  gameBarCanvas: HudLayoutProfile;
}

export interface DesktopHudPlacementV3 {
  id: string;
  visible: boolean;
  locked: boolean;
  monitorId?: string | null;
  anchor: HudAnchor;
  offsetX: number;
  offsetY: number;
  width: number;
  height: number;
  opacity: number;
  zIndex: number;
}

export interface GameBarModulePlacementV3 {
  id: 'counter-strafing' | 'recoil-trace' | 'air-strafe-sync';
  visible: boolean;
  u: number;
  v: number;
  width: number;
  height: number;
  opacity: number;
  zIndex: number;
}

export interface HudLayoutDocumentV3 {
  version: 3;
  revision: number;
  desktop: {
    designWidth: number;
    designHeight: number;
    modules: DesktopHudPlacementV3[];
  };
  gameBar: {
    mode: HudLayoutMode;
    designWidth: number;
    designHeight: number;
    modules: GameBarModulePlacementV3[];
  };
}

export interface HudDesktopGeometryEvent {
  id: string;
  monitorId?: string | null;
  offsetX: number;
  offsetY: number;
  width: number;
  height: number;
}

export interface GameBarLayoutSizeRequest {
  requestId: string;
  width: number;
  height: number;
}

export interface WidgetRuntimeSnapshot {
  width: number;
  height: number;
  dpiScale: number;
  x: number;
  y: number;
  pinned: boolean;
  clickThrough: boolean;
  mode: HudLayoutMode;
  platformLimit?: string | null;
  layoutRevision?: number;
  resizeRequestId?: string | null;
  resizeResult?: string | null;
}

export interface CounterStrafingSnapshot {
  locale?: 'zh-CN' | 'en-US';
  active: boolean;
  listening: boolean;
  hudVisible: boolean;
  hudLocked?: boolean;
  hudShowStableBars: boolean;
  hudShowTapMarkers: boolean;
  /** 左上角统计文字缩放（0.6–1.6，结合窗口尺寸自动缩放） */
  hudStatTextScale: number;
  /** 折线图线宽（0.5–4） */
  hudLineStrokeWidth: number;
  /** 急停折线图整体透明度（0.15–1） */
  hudAssessmentChartOpacity: number;
  /** 开枪直方图整体透明度（0.15–1） */
  hudShootingChartOpacity: number;
  hudBackgroundColor?: string;
  /** 统计文字与图表显隐：all / chartOnly / textOnly */
  hudContentMode: HudContentMode;
  shotRecords: ShootingErrorRecord[];
  avgError: number;
  stableRate: number;
  lastShot: ShootingErrorRecord | null;
  capturingBinding?: BindingRole | null;
  keyMap?: CounterStrafingKeyMap;
  fireActive?: boolean;
  assessmentHudVisible?: boolean;
  assessmentHudLocked?: boolean;
  gsiStatus: GsiStatus;
}

export type AssessmentAxis = 'horizontal' | 'vertical';
export type AssessmentTiming = 'early' | 'late' | 'perfect';
export type AssessmentChartType = 'line' | 'scatter';

export interface CounterStrafingAssessmentRecord {
  axis: AssessmentAxis;
  fromKey: string;
  toKey: string;
  diffMs: number;
  timing: AssessmentTiming;
  timingLabel: string;
  isPerfect: boolean;
  isSuccess: boolean;
  timestampMs: number;
  fromKeyHoldMs?: number | null;
  contextMode?: SampleContextMode;
}

/** @deprecated use CounterStrafingAssessmentRecord */
export type CounterStrafingRecord = CounterStrafingAssessmentRecord;

export interface CounterStrafingAssessmentSnapshot {
  locale?: 'zh-CN' | 'en-US';
  active: boolean;
  listening: boolean;
  hudVisible: boolean;
  hudLocked?: boolean;
  records: CounterStrafingAssessmentRecord[];
  avgDiffMs: number;
  successRate: number;
  stdDevMs: number;
  tendency: string;
  tendencyLabel: string;
  lastRecord: CounterStrafingAssessmentRecord | null;
  hudStatTextScale?: number;
  hudLineStrokeWidth?: number;
  hudAssessmentChartOpacity?: number;
  hudShootingChartOpacity?: number;
  hudBackgroundColor?: string;
  hudContentMode?: HudContentMode;
  assessmentChartType?: AssessmentChartType;
}

export interface CounterStrafingSessionDataSnapshot {
  shooting: CounterStrafingSnapshot;
  assessment: CounterStrafingAssessmentSnapshot;
}

export interface ShotFeedback {
  kind: SampleState;
  color: string;
  errorPercent: number;
  stabilityPercent: number;
  overspeedPercent: number;
  shortLabel: string;
  detailLabel: string;
}

export interface CounterStrafingSettings {
  enabled: boolean;
  /** @deprecated Display mode is now application-level; retained for settings compatibility. */
  displayMode: string;
  /** Application-wide filter preference; kept in this payload for settings compatibility. */
  gsiEnhancementEnabled: boolean;
  keyMap: CounterStrafingKeyMap;
  stopSettleMs: number;
  cleanShotSpeedRatio: number;
  maxMoveSpeed: number;
  naturalDecelPerSec: number;
  counterStrafeAccelPerSec: number;
  accelPerSec: number;
  fireSampleDelayMs: number;
  tapMaxHoldMs: number;
  autoFireIntervalMs: number;
  crouchReleaseGraceMs: number;
  crouchExitRampMs: number;
  lowSpeedMovementWindowMs: number;
  excellentErrorThreshold: number;
  successErrorThreshold: number;
  historyLimit: number;
  hudVisible: boolean;
  hudLocked?: boolean;
  hudShowStableBars: boolean;
  hudShowTapMarkers: boolean;
  hudAnchor: HudAnchor;
  hudX?: number | null;
  hudY?: number | null;
  hudWidth?: number | null;
  hudHeight?: number | null;
  assessmentEnabled: boolean;
  assessmentHorizontalEnabled: boolean;
  assessmentVerticalEnabled: boolean;
  assessmentPerfectThresholdMs: number;
  assessmentSuccessThresholdMs: number;
  assessmentMaxDiffMs: number;
  assessmentHistoryLimit: number;
  assessmentHudVisible: boolean;
  assessmentHudLocked?: boolean;
  assessmentHudAnchor: HudAnchor;
  assessmentHudX?: number | null;
  assessmentHudY?: number | null;
  assessmentHudWidth?: number | null;
  assessmentHudHeight?: number | null;
  hudStatTextScale: number;
  hudLineStrokeWidth: number;
  hudAssessmentChartOpacity: number;
  hudShootingChartOpacity: number;
  hudContentMode: HudContentMode;
  assessmentChartType: AssessmentChartType;
  hudAssessmentBackgroundColor: string;
  hudShootingBackgroundColor: string;
  recoilTraceHudBackgroundColor: string;
  airStrafeSyncHudBackgroundColor: string;
  recoilTraceHudVisible: boolean;
  airStrafeSyncHudVisible: boolean;
  airSyncWindowMs: number;
  airSyncNoiseThreshold: number;
  recoilTraceCountsPerPixel: number;
  recoilTraceStrokeWidth: number;
  recoilTraceStrokeColor: string;
  movingCrosshairEnabled: boolean;
  movingCrosshairShowSpeed: boolean;
  movingCrosshairBaseGapPx: number;
  movingCrosshairMaxGapPx: number;
  movingCrosshairLengthPx: number;
  movingCrosshairThicknessPx: number;
  movingCrosshairDynamic: boolean;
  movingCrosshairAccurateColor: string;
  movingCrosshairMovingColor: string;
  movingCrosshairOffsetXPx: number;
  movingCrosshairOffsetYPx: number;
  gameBarWidget: CounterStrafingWidgetSettings;
  hudLayout: HudLayoutDocument;
}

export interface CounterStrafingWidgetSettings {
  showAssessmentChart: boolean;
  showShootingChart: boolean;
  assessmentRatio: number;
  assessmentOnTop: boolean;
}

type LegacyCounterStrafingSettings = Omit<Partial<CounterStrafingSettings>, 'gameBarWidget'> & {
  gameBarWidget?: Partial<CounterStrafingWidgetSettings>;
  gamebarShowAssessmentChart?: boolean;
  gamebarShowShootingChart?: boolean;
  gamebarAssessmentRatio?: number;
  gamebarAssessmentOnTop?: boolean;
  gamebarLayoutMode?: HudLayoutMode;
  recoilTraceEnabled?: boolean;
  airStrafeSyncEnabled?: boolean;
};

export const DEFAULT_KEY_MAP: CounterStrafingKeyMap = {
  forward: { kind: 'keyboard', vk: 0x57, label: 'W' },
  back: { kind: 'keyboard', vk: 0x53, label: 'S' },
  left: { kind: 'keyboard', vk: 0x41, label: 'A' },
  right: { kind: 'keyboard', vk: 0x44, label: 'D' },
  crouch: { kind: 'keyboard', vk: 0x11, label: 'Ctrl' },
  fire: { kind: 'mouse', button: 0, label: '鼠标左键' },
  jumpPrimary: { kind: 'keyboard', vk: 0x20, label: 'Space' },
  jumpSecondary: { kind: 'wheel', direction: 'down', label: '滚轮下' },
};

/** 移速模型相关默认值，用于恢复或补全旧配置 */
export const MOVEMENT_MODEL_DEFAULTS: Pick<
  CounterStrafingSettings,
  | 'maxMoveSpeed'
  | 'accelPerSec'
  | 'counterStrafeAccelPerSec'
  | 'naturalDecelPerSec'
  | 'cleanShotSpeedRatio'
  | 'lowSpeedMovementWindowMs'
> = {
  maxMoveSpeed: 1,
  accelPerSec: 5.5,
  counterStrafeAccelPerSec: 14,
  naturalDecelPerSec: 2.5,
  cleanShotSpeedRatio: 0.34,
  lowSpeedMovementWindowMs: 180,
};

const DEFAULT_HUD_MODULES: HudModulePlacement[] = [
  { id: 'counter-strafing-assessment', visible: true, locked: false, u: 0.02, v: 0.02, width: 360, height: 116, opacity: 1, zIndex: 0 },
  { id: 'shooting-error', visible: true, locked: false, u: 0.02, v: 0.16, width: 360, height: 116, opacity: 1, zIndex: 1 },
  { id: 'recoil-trace', visible: true, locked: false, u: 0.79, v: 0.02, width: 380, height: 220, opacity: 1, zIndex: 2 },
  { id: 'air-strafe-sync', visible: true, locked: false, u: 0.82, v: 0.82, width: 320, height: 96, opacity: 1, zIndex: 3 },
];

function defaultLayoutProfile(mode: HudLayoutMode): HudLayoutProfile {
  return {
    mode,
    canvasWidth: mode === 'panel' ? 360 : 1920,
    canvasHeight: mode === 'panel' ? 236 : 1080,
    modules: DEFAULT_HUD_MODULES.map((module) => ({ ...module })),
  };
}

export function createDefaultHudLayout(): HudLayoutDocument {
  return {
    version: 2,
    gameBarMode: 'panel',
    desktop: defaultLayoutProfile('canvas'),
    gameBarPanel: defaultLayoutProfile('panel'),
    gameBarCanvas: defaultLayoutProfile('canvas'),
  };
}

function mergeLayoutProfile(
  loaded: Partial<HudLayoutProfile> | undefined,
  mode: HudLayoutMode,
): HudLayoutProfile {
  const fallback = defaultLayoutProfile(mode);
  const loadedModules = loaded?.modules ?? [];
  const knownIds = new Set(DEFAULT_HUD_MODULES.map((module) => module.id));
  return {
    ...fallback,
    ...loaded,
    mode,
    modules: [
      ...fallback.modules.map((module) => ({
        ...module,
        ...loadedModules.find((loadedModule) => loadedModule.id === module.id),
      })),
      ...loadedModules.filter((module) => !knownIds.has(module.id)).map((module) => ({ ...module })),
    ],
  };
}

function mergeHudLayout(
  loaded: Partial<HudLayoutDocument> | undefined,
  legacy: LegacyCounterStrafingSettings,
): HudLayoutDocument {
  const document: HudLayoutDocument = {
    version: 2,
    gameBarMode: loaded?.version === 2
      ? loaded.gameBarMode ?? 'panel'
      : legacy.gamebarLayoutMode === 'canvas' ? 'canvas' : 'panel',
    desktop: mergeLayoutProfile(loaded?.desktop, loaded?.desktop?.mode ?? 'canvas'),
    gameBarPanel: mergeLayoutProfile(loaded?.gameBarPanel, 'panel'),
    gameBarCanvas: mergeLayoutProfile(loaded?.gameBarCanvas, 'canvas'),
  };

  if (!loaded || loaded.version !== 2) {
    const assessment = document.gameBarPanel.modules.find((module) => module.id === 'counter-strafing-assessment');
    const shooting = document.gameBarPanel.modules.find((module) => module.id === 'shooting-error');
    const showAssessment = legacy.gamebarShowAssessmentChart ?? true;
    const showShooting = legacy.gamebarShowShootingChart ?? true;
    const assessmentOnTop = legacy.gamebarAssessmentOnTop ?? true;
    const ratio = Math.min(0.95, Math.max(0.05, legacy.gamebarAssessmentRatio ?? 0.5));
    if (assessment) {
      assessment.visible = showAssessment || !showShooting;
      assessment.height = Math.max(80, Math.round(ratio * 1000));
      assessment.zIndex = assessmentOnTop ? 0 : 1;
    }
    if (shooting) {
      shooting.visible = showShooting;
      shooting.height = Math.max(80, Math.round((1 - ratio) * 1000));
      shooting.zIndex = assessmentOnTop ? 1 : 0;
    }
  }

  return document;
}

function mergeGameBarWidgetSettings(
  loaded: Partial<CounterStrafingWidgetSettings> | undefined,
  legacy: LegacyCounterStrafingSettings,
  layout: HudLayoutDocument,
): CounterStrafingWidgetSettings {
  const assessment = layout.gameBarPanel.modules.find((module) => module.id === 'counter-strafing-assessment');
  const shooting = layout.gameBarPanel.modules.find((module) => module.id === 'shooting-error');
  const totalHeight = (assessment?.height ?? 0) + (shooting?.height ?? 0);
  const hasFlatLegacySettings = legacy.gamebarShowAssessmentChart !== undefined
    || legacy.gamebarShowShootingChart !== undefined
    || legacy.gamebarAssessmentRatio !== undefined
    || legacy.gamebarAssessmentOnTop !== undefined;
  const migrated = hasFlatLegacySettings
    ? {
        showAssessmentChart: legacy.gamebarShowAssessmentChart ?? true,
        showShootingChart: legacy.gamebarShowShootingChart ?? true,
        assessmentRatio: legacy.gamebarAssessmentRatio ?? 0.5,
        assessmentOnTop: legacy.gamebarAssessmentOnTop ?? true,
      }
    : {
        showAssessmentChart: assessment?.visible ?? true,
        showShootingChart: shooting?.visible ?? true,
        assessmentRatio: totalHeight > 0 ? (assessment?.height ?? 0) / totalHeight : 0.5,
        assessmentOnTop: (assessment?.zIndex ?? 0) <= (shooting?.zIndex ?? 1),
      };
  const result = {
    ...migrated,
    ...loaded,
    assessmentRatio: Math.min(0.95, Math.max(0.05, loaded?.assessmentRatio ?? migrated.assessmentRatio)),
  };
  if (!result.showAssessmentChart && !result.showShootingChart) {
    result.showAssessmentChart = true;
  }
  return result;
}

export function mergeCounterStrafingSettings(
  loaded: LegacyCounterStrafingSettings,
): CounterStrafingSettings {
  const hudLayout = mergeHudLayout(loaded.hudLayout, loaded);
  const gameBarWidget = mergeGameBarWidgetSettings(loaded.gameBarWidget, loaded, hudLayout);
  const {
    gamebarShowAssessmentChart: _legacyShowAssessment,
    gamebarShowShootingChart: _legacyShowShooting,
    gamebarAssessmentRatio: _legacyRatio,
    gamebarAssessmentOnTop: _legacyOrder,
    gamebarLayoutMode: _legacyLayoutMode,
    recoilTraceEnabled: _legacyRecoilEnabled,
    airStrafeSyncEnabled: _legacyAirEnabled,
    gameBarWidget: _loadedGameBarWidget,
    ...current
  } = loaded;
  const historyLimit =
    loaded.historyLimit ?? loaded.assessmentHistoryLimit ?? DEFAULT_COUNTER_STRAFING_SETTINGS.historyLimit;

  return {
    ...DEFAULT_COUNTER_STRAFING_SETTINGS,
    ...current,
    historyLimit,
    gsiEnhancementEnabled: loaded.gsiEnhancementEnabled ?? true,
    assessmentHistoryLimit: historyLimit,
    hudShowStableBars: loaded.hudShowStableBars ?? true,
    hudShowTapMarkers: loaded.hudShowTapMarkers ?? true,
    assessmentEnabled: loaded.assessmentEnabled ?? true,
    assessmentHorizontalEnabled: loaded.assessmentHorizontalEnabled ?? true,
    assessmentVerticalEnabled: loaded.assessmentVerticalEnabled ?? true,
    assessmentPerfectThresholdMs: loaded.assessmentPerfectThresholdMs ?? 2,
    assessmentSuccessThresholdMs: loaded.assessmentSuccessThresholdMs ?? 10,
    assessmentMaxDiffMs: loaded.assessmentMaxDiffMs ?? 120,
    assessmentHudVisible: loaded.assessmentHudVisible ?? true,
    assessmentHudLocked: loaded.assessmentHudLocked ?? false,
    assessmentHudAnchor: loaded.assessmentHudAnchor ?? 'topCenter',
    hudStatTextScale: loaded.hudStatTextScale ?? 1,
    hudLineStrokeWidth: loaded.hudLineStrokeWidth ?? 1.5,
    hudAssessmentChartOpacity: loaded.hudAssessmentChartOpacity ?? 1,
    hudShootingChartOpacity: loaded.hudShootingChartOpacity ?? 1,
    hudContentMode: clampHudContentMode(loaded.hudContentMode),
    assessmentChartType: loaded.assessmentChartType === 'scatter' ? 'scatter' : 'line',
    hudAssessmentBackgroundColor: clampHudBackgroundColor(loaded.hudAssessmentBackgroundColor),
    hudShootingBackgroundColor: clampHudBackgroundColor(loaded.hudShootingBackgroundColor),
    recoilTraceHudBackgroundColor: clampHudBackgroundColor(loaded.recoilTraceHudBackgroundColor),
    airStrafeSyncHudBackgroundColor: clampHudBackgroundColor(loaded.airStrafeSyncHudBackgroundColor),
    recoilTraceHudVisible: loaded.recoilTraceHudVisible ?? true,
    airStrafeSyncHudVisible: loaded.airStrafeSyncHudVisible ?? true,
    airSyncWindowMs: loaded.airSyncWindowMs ?? 755,
    airSyncNoiseThreshold: Math.max(2, loaded.airSyncNoiseThreshold ?? 2),
    recoilTraceCountsPerPixel: Math.min(64, Math.max(2, loaded.recoilTraceCountsPerPixel ?? 10)),
    recoilTraceStrokeWidth: clampRecoilTraceStrokeWidth(
      loaded.recoilTraceStrokeWidth ?? DEFAULT_RECOIL_TRACE_STROKE_WIDTH,
    ),
    recoilTraceStrokeColor: clampRecoilTraceStrokeColor(loaded.recoilTraceStrokeColor),
    movingCrosshairEnabled: loaded.movingCrosshairEnabled ?? false,
    movingCrosshairShowSpeed: loaded.movingCrosshairShowSpeed ?? true,
    movingCrosshairBaseGapPx: Math.min(40, Math.max(0, loaded.movingCrosshairBaseGapPx ?? 4)),
    movingCrosshairMaxGapPx: Math.min(80, Math.max(4, loaded.movingCrosshairMaxGapPx ?? 28)),
    movingCrosshairLengthPx: Math.min(40, Math.max(2, loaded.movingCrosshairLengthPx ?? 10)),
    movingCrosshairThicknessPx: Math.min(8, Math.max(1, loaded.movingCrosshairThicknessPx ?? 2)),
    movingCrosshairDynamic: loaded.movingCrosshairDynamic ?? true,
    movingCrosshairAccurateColor: loaded.movingCrosshairAccurateColor ?? '#4ADE80',
    movingCrosshairMovingColor: loaded.movingCrosshairMovingColor ?? '#FBBF24',
    movingCrosshairOffsetXPx: Math.min(2000, Math.max(-2000, loaded.movingCrosshairOffsetXPx ?? 0)),
    movingCrosshairOffsetYPx: Math.min(2000, Math.max(-2000, loaded.movingCrosshairOffsetYPx ?? 0)),
    gameBarWidget,
    hudLayout,
    keyMap: {
      ...DEFAULT_KEY_MAP,
      ...loaded.keyMap,
    },
  };
}

export const DEFAULT_COUNTER_STRAFING_SETTINGS: CounterStrafingSettings = {
  enabled: false,
  displayMode: 'transparentWindow',
  gsiEnhancementEnabled: true,
  keyMap: DEFAULT_KEY_MAP,
  stopSettleMs: 110,
  cleanShotSpeedRatio: 0.34,
  maxMoveSpeed: 1,
  naturalDecelPerSec: 2.5,
  counterStrafeAccelPerSec: 14,
  accelPerSec: 5.5,
  fireSampleDelayMs: 18,
  tapMaxHoldMs: 90,
  autoFireIntervalMs: 100,
  crouchReleaseGraceMs: 45,
  crouchExitRampMs: 90,
  lowSpeedMovementWindowMs: 180,
  excellentErrorThreshold: 0.15,
  successErrorThreshold: 0.35,
  historyLimit: 300,
  hudVisible: true,
  hudLocked: false,
  hudShowStableBars: true,
  hudShowTapMarkers: true,
  hudAnchor: 'topCenter',
  hudX: null,
  hudY: null,
  hudWidth: null,
  hudHeight: null,
  assessmentEnabled: true,
  assessmentHorizontalEnabled: true,
  assessmentVerticalEnabled: true,
  assessmentPerfectThresholdMs: 2,
  assessmentSuccessThresholdMs: 10,
  assessmentMaxDiffMs: 120,
  assessmentHistoryLimit: 300,
  assessmentHudVisible: true,
  assessmentHudLocked: false,
  assessmentHudAnchor: 'topCenter',
  assessmentHudX: null,
  assessmentHudY: null,
  assessmentHudWidth: null,
  assessmentHudHeight: null,
  hudStatTextScale: 1,
  hudLineStrokeWidth: 1.5,
  hudAssessmentChartOpacity: 1,
  hudShootingChartOpacity: 1,
  hudContentMode: 'all',
  assessmentChartType: 'line',
  hudAssessmentBackgroundColor: DEFAULT_HUD_BACKGROUND_COLOR,
  hudShootingBackgroundColor: DEFAULT_HUD_BACKGROUND_COLOR,
  recoilTraceHudBackgroundColor: DEFAULT_HUD_BACKGROUND_COLOR,
  airStrafeSyncHudBackgroundColor: DEFAULT_HUD_BACKGROUND_COLOR,
  recoilTraceHudVisible: true,
  airStrafeSyncHudVisible: true,
  airSyncWindowMs: 755,
  airSyncNoiseThreshold: 2,
  recoilTraceCountsPerPixel: 10,
  recoilTraceStrokeWidth: DEFAULT_RECOIL_TRACE_STROKE_WIDTH,
  recoilTraceStrokeColor: DEFAULT_RECOIL_TRACE_STROKE_COLOR,
  movingCrosshairEnabled: false,
  movingCrosshairShowSpeed: true,
  movingCrosshairBaseGapPx: 4,
  movingCrosshairMaxGapPx: 28,
  movingCrosshairLengthPx: 10,
  movingCrosshairThicknessPx: 2,
  movingCrosshairDynamic: true,
  movingCrosshairAccurateColor: '#4ADE80',
  movingCrosshairMovingColor: '#FBBF24',
  movingCrosshairOffsetXPx: 0,
  movingCrosshairOffsetYPx: 0,
  gameBarWidget: {
    showAssessmentChart: true,
    showShootingChart: true,
    assessmentRatio: 0.5,
    assessmentOnTop: true,
  },
  hudLayout: createDefaultHudLayout(),
};

export const BINDING_ROLE_LABELS: Record<BindingRole, string> = {
  forward: '前进',
  back: '后退',
  left: '左移',
  right: '右移',
  crouch: '蹲',
  fire: '开火',
  jumpPrimary: '跳跃主绑定',
  jumpSecondary: '跳跃副绑定',
};

export type SampleState = 'stable' | 'micro' | 'run';

export function sampleState(record: ShootingErrorRecord): SampleState {
  if (record.crouchGraceActive || record.reason === 'crouchGrace') return 'stable';
  if (record.reason === 'crouching') return 'stable';
  if (record.reason === 'lowSpeedMovement' || record.speedRatio <= 1) return 'stable';
  if (record.speedRatio > 1.5) return 'run';
  if (record.speedRatio > 1) return 'micro';
  return 'run';
}

export function sampleStateColor(record: ShootingErrorRecord): string {
  const state = sampleState(record);
  if (state === 'stable') return '#4ade80';
  if (state === 'micro') return '#fbbf24';
  return '#f87171';
}

export function sampleStateLabel(state: SampleState): string {
  if (state === 'stable') return '稳定';
  if (state === 'micro') return '微动';
  return '跑打';
}

export function formatSampleKind(record: ShootingErrorRecord): string {
  if (record.sampleKind === 'fireHeld') return '连发采样';
  if (record.fireSampleDelayed) return '延迟首发';
  return '单点首发';
}

export function sampleColor(record: ShootingErrorRecord): string {
  return sampleStateColor(record);
}

/** @deprecated use sampleStateColor */
export function errorColor(error: number, isStable: boolean): string {
  if (error <= 0.05) return '#4ade80';
  if (isStable) return '#fbbf24';
  return '#f87171';
}

export function formatErrorValue(error: number): string {
  return error.toFixed(2);
}

/** 取最近一次鼠标按下（含按住至下次按下前）的采样记录 */
export function latestPressSessionRecords(records: ShootingErrorRecord[]): ShootingErrorRecord[] {
  if (records.length === 0) return [];

  const session: ShootingErrorRecord[] = [];
  for (let i = records.length - 1; i >= 0; i -= 1) {
    session.unshift(records[i]);
    if (records[i].sampleKind === 'fireDown') {
      break;
    }
  }
  return session;
}

function roundErrorAverage(sum: number, count: number): number {
  return Math.round((sum / count) * 1000) / 1000;
}

/** 最近一次鼠标按下期间的平均误差；无记录时返回 null */
export function latestPressSessionAvgError(records: ShootingErrorRecord[]): number | null {
  const session = latestPressSessionRecords(records);
  if (session.length === 0) return null;
  const sum = session.reduce((acc, record) => acc + record.error, 0);
  return roundErrorAverage(sum, session.length);
}

export function formatSpeedRatio(record: ShootingErrorRecord): string {
  return `${record.speedRatio.toFixed(2)}x`;
}

export function formatStopTiming(record: ShootingErrorRecord): string {
  if (record.crouchGraceActive || record.reason === 'crouchGrace') return '蹲起窗口';
  if (record.reason === 'crouching') return '蹲射';
  if (record.reason === 'lowSpeedMovement') {
    if (record.axisConflict) return '低速摆动';
    if (record.movementKeysDown > 0) return '低速准星';
    return '起步低速';
  }
  if (record.axisConflict) return '方向冲突';
  if (record.counterStrafeActive && record.speedRatio > 1) return '反向急停中';
  if (record.reason === 'naturalDeceleration' && record.speedRatio > 1) return '自然减速';
  if (record.movementKeysDown > 0 && record.speedRatio > 1) return '移动中';
  if (record.stopSuccessAgeMs > 0) return `已停稳 +${Math.round(record.stopSuccessAgeMs)}ms`;
  const ms = Math.abs(Math.round(record.timingDiffMs));
  if (record.timingDiffMs < 0) return `提前 ${ms}ms`;
  if (record.timingDiffMs > 0) return `停稳 +${ms}ms`;
  return '刚好停稳';
}

export function formatTimingDiff(record: ShootingErrorRecord): string {
  return formatStopTiming(record);
}

export function sampleStatusLabel(record: ShootingErrorRecord): string {
  return record.scoreLabel;
}

export function speedMarkerY(blockH: number, speedRatio: number): number {
  const clamped = Math.min(2, Math.max(0, speedRatio));
  const normalized = clamped / 2;
  return blockH - 4 - normalized * (blockH - 8);
}

/** 将 speedRatio / error 转为 HUD 与设置页共用的余量/误差文案 */
export function shotFeedback(record: ShootingErrorRecord, locale: 'zh-CN' | 'en-US' = 'zh-CN'): ShotFeedback {
  const en = locale === 'en-US';
  const kind = sampleState(record);
  const color = sampleStateColor(record);
  const errorPercent = Math.round(record.error * 100);
  const stabilityPercent = Math.round(Math.max(0, 1 - record.speedRatio) * 100);
  const overspeedPercent = Math.round(Math.max(0, record.speedRatio - 1) * 100);

  if (kind === 'stable') {
    return {
      kind,
      color,
      errorPercent: 0,
      stabilityPercent,
      overspeedPercent: 0,
      shortLabel: en ? `Stable ${stabilityPercent}%` : `稳 ${stabilityPercent}%`,
      detailLabel: en ? `Stability margin ${stabilityPercent}%` : `稳定余量 ${stabilityPercent}%`,
    };
  }

  if (kind === 'micro') {
    const pct = errorPercent > 0 ? errorPercent : overspeedPercent;
    return {
      kind,
      color,
      errorPercent: pct,
      stabilityPercent: 0,
      overspeedPercent,
      shortLabel: en ? `Error ${pct}%` : `误差 ${pct}%`,
      detailLabel: en ? `Movement error ${pct}%` : `超速误差 ${pct}%`,
    };
  }

  const pct = errorPercent >= 100 ? 100 : Math.max(errorPercent, overspeedPercent);
  return {
    kind,
    color,
    errorPercent: pct,
    stabilityPercent: 0,
    overspeedPercent,
    shortLabel: pct >= 100 ? (en ? 'Moving 100%' : '跑打 100%') : (en ? `Error ${pct}%` : `误差 ${pct}%`),
    detailLabel: en ? `Moving-shot error ${pct}%` : `超速误差 ${pct}%`,
  };
}

/** 微动与跑打分界，与后端 `MICRO_SPEED_RATIO` 一致 */
export const SHOT_BAR_MICRO_RATIO = 1.5;

/** 完全停稳时绿色段最小可见高度（相对整柱轨道） */
export const SHOT_BAR_MIN_VISIBLE_RATIO = 0.12;

/** 阈值线在轨道中的高度位置：绿色段最多堆到此，超速段从此继续向上 */
export const SHOT_BAR_THRESHOLD_LINE_RATIO = 0.5;

/** 跑打段可视上限对应的 speedRatio */
export const SHOT_BAR_MAX_DISPLAY_RATIO = 2;

/** 黄柱开始出现与封顶的 speedRatio（仅影响 HUD 视觉，不改统计） */
export const SHOT_BAR_YELLOW_START_RATIO = 1.02;
export const SHOT_BAR_YELLOW_FULL_RATIO = 1.35;
export const SHOT_BAR_MIN_YELLOW_RATIO = 0.08;

/** 红柱视觉起点与封顶（仅影响 HUD 视觉） */
export const SHOT_BAR_RED_START_RATIO = 1.35;
export const SHOT_BAR_RED_FULL_RATIO = 1.8;

export const SHOT_BAR_COLORS = {
  stable: '#4ade80',
  crouchGrace: '#5eead4',
  micro: '#fbbf24',
  run: '#f87171',
  threshold: 'rgba(255,255,255,0.22)',
} as const;

export interface ShotBarSegments {
  state: SampleState;
  stableColor: string;
  /** 自底向上：绿色段高度（相对 blockH） */
  greenRatio: number;
  /** 自底向上：黄色段高度（叠在绿色之上） */
  yellowRatio: number;
  /** 自底向上：红色段高度（叠在黄色之上） */
  redRatio: number;
  thresholdLineRatio: number;
  isCrouchGrace: boolean;
  isFireHeld: boolean;
  isTapFirst: boolean;
}

/** @deprecated use ShotBarSegments */
export type ShotBarGeometry = ShotBarSegments & {
  lowerGreenRatio: number;
  upperErrorRatio: number;
  overspeedColor: string;
};

function clamp01(value: number): number {
  return Math.min(1, Math.max(0, value));
}

function yellowVisualFill(speedRatio: number): number {
  const yellowRaw = clamp01(
    (speedRatio - SHOT_BAR_YELLOW_START_RATIO) /
      (SHOT_BAR_YELLOW_FULL_RATIO - SHOT_BAR_YELLOW_START_RATIO),
  );
  return yellowRaw > 0
    ? Math.max(SHOT_BAR_MIN_YELLOW_RATIO, Math.sqrt(yellowRaw))
    : 0;
}

/** 自底向上堆叠柱：绿=阈值内占用，黄=微动超阈，红=跑打 */
export function shotBarSegments(record: ShootingErrorRecord): ShotBarSegments {
  const state = sampleState(record);
  const speedRatio = record.speedRatio;
  const thresholdFill = clamp01(speedRatio);
  const upperZone = 1 - SHOT_BAR_THRESHOLD_LINE_RATIO;

  const isCrouchGrace = !!(record.crouchGraceActive || record.reason === 'crouchGrace');
  const isCrouching = record.reason === 'crouching';
  const isLowRiskStable = isCrouchGrace || isCrouching;
  const isFireHeld = record.fireHeld || record.sampleKind === 'fireHeld';
  const isTapFirst =
    record.sampleKind === 'fireDown' &&
    (record.shotSequenceIndex ?? 1) === 1 &&
    !record.fireHeld;

  let greenRatio = 0;
  let yellowRatio = 0;
  let redRatio = 0;

  if (state === 'stable') {
    greenRatio = isLowRiskStable
      ? SHOT_BAR_MIN_VISIBLE_RATIO
      : Math.max(SHOT_BAR_MIN_VISIBLE_RATIO, thresholdFill * SHOT_BAR_THRESHOLD_LINE_RATIO);
  } else if (state === 'micro') {
    greenRatio = SHOT_BAR_THRESHOLD_LINE_RATIO;
    yellowRatio = yellowVisualFill(speedRatio) * upperZone;
  } else {
    const severity = Math.max(
      SHOT_BAR_MIN_YELLOW_RATIO,
      clamp01((speedRatio - SHOT_BAR_MICRO_RATIO) / (SHOT_BAR_RED_FULL_RATIO - SHOT_BAR_MICRO_RATIO)),
    );
    redRatio = Math.max(
      SHOT_BAR_MIN_VISIBLE_RATIO,
      SHOT_BAR_THRESHOLD_LINE_RATIO + severity * upperZone,
    );
  }

  const stableColor = isCrouchGrace ? SHOT_BAR_COLORS.crouchGrace : SHOT_BAR_COLORS.stable;

  return {
    state,
    stableColor,
    greenRatio,
    yellowRatio,
    redRatio,
    thresholdLineRatio: SHOT_BAR_THRESHOLD_LINE_RATIO,
    isCrouchGrace,
    isFireHeld,
    isTapFirst,
  };
}

/** @deprecated use shotBarSegments */
export function shotBarGeometry(record: ShootingErrorRecord): ShotBarGeometry {
  const seg = shotBarSegments(record);
  return {
    ...seg,
    lowerGreenRatio: seg.greenRatio,
    upperErrorRatio: seg.yellowRatio + seg.redRatio,
    overspeedColor: seg.state === 'micro' ? SHOT_BAR_COLORS.micro : SHOT_BAR_COLORS.run,
  };
}

/** @deprecated use shotBarSegments */
export function barHeightRatio(speedRatio: number): number {
  const seg = shotBarSegments({
    speedRatio,
    error: speedRatio > 1 ? 0.5 : 0,
    scoreLabel: '',
    reason: speedRatio <= 1 ? 'noMovement' : 'singleDirectionHeld',
    movementKeysDown: 0,
    crouching: false,
    lastStopAgeMs: 0,
    timingDiffMs: 0,
    fireHeld: false,
    sampleKind: 'fireDown',
    isStable: speedRatio <= 1,
    timestampMs: 0,
    estimatedSpeed: 0,
    accuracyThreshold: 1,
    stopSuccessAgeMs: 0,
    counterStrafeActive: false,
    axisConflict: speedRatio > SHOT_BAR_MICRO_RATIO,
  });
  return seg.greenRatio + seg.yellowRatio + seg.redRatio;
}

export const ASSESSMENT_COLORS = {
  perfect: '#5eead4',
  success: '#4ade80',
  early: '#fbbf24',
  late: '#f87171',
} as const;

export function formatDiffMs(diffMs: number): string {
  return `${diffMs > 0 ? '+' : ''}${diffMs.toFixed(1)}ms`;
}

/** 平均/单次偏差：偏早琥珀、偏晚红、正常绿 */
export function diffMsColor(diffMs: number): string {
  if (diffMs < -5) return ASSESSMENT_COLORS.early;
  if (diffMs > 5) return ASSESSMENT_COLORS.late;
  return ASSESSMENT_COLORS.success;
}

/** 表现不错占比 */
export function assessmentSuccessRateColor(rate: number): string {
  if (rate >= 70) return ASSESSMENT_COLORS.success;
  if (rate >= 40) return ASSESSMENT_COLORS.early;
  return ASSESSMENT_COLORS.late;
}

/** 波动大小 */
export function assessmentStdDevColor(stdDevMs: number): string {
  if (stdDevMs <= 3) return ASSESSMENT_COLORS.success;
  if (stdDevMs <= 8) return ASSESSMENT_COLORS.early;
  return ASSESSMENT_COLORS.late;
}

/** 整体习惯 */
export function assessmentTendencyColor(tendency: string): string {
  if (tendency === 'early') return ASSESSMENT_COLORS.early;
  if (tendency === 'late') return ASSESSMENT_COLORS.late;
  return ASSESSMENT_COLORS.success;
}

export function assessmentRecordColor(record: CounterStrafingAssessmentRecord): string {
  if (record.isPerfect || record.timing === 'perfect') return ASSESSMENT_COLORS.perfect;
  if (record.isSuccess) return ASSESSMENT_COLORS.success;
  if (record.timing === 'early') return ASSESSMENT_COLORS.early;
  return ASSESSMENT_COLORS.late;
}

export function timingColor(
  timing: AssessmentTiming,
  isPerfect: boolean,
  isSuccess = false,
): string {
  if (isPerfect || timing === 'perfect') return ASSESSMENT_COLORS.perfect;
  if (isSuccess) return ASSESSMENT_COLORS.success;
  if (timing === 'early') return ASSESSMENT_COLORS.early;
  return ASSESSMENT_COLORS.late;
}

export function comboLabel(
  record: CounterStrafingAssessmentRecord,
  locale: 'zh-CN' | 'en-US' = 'zh-CN',
): string {
  const en = locale === 'en-US';
  if (record.isPerfect || record.timing === 'perfect') return en ? 'Perfect' : '完美';
  if (record.isSuccess) return en ? 'Good' : '优秀';
  if (record.timing === 'early') return en ? 'Early' : '偏早';
  return en ? 'Late' : '偏晚';
}
