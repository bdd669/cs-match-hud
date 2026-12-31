export type CrtStatus = 'on' | 'off' | 'unknown';

export interface KeyboardProfile {
  keyboardModel: string;
  apMm: number | null;
  rtUpMm: number | null;
  rtDownMm: number | null;
  switchInfo: string;
  crtStatus: CrtStatus;
  topDeadzoneMm: number | null;
  bottomDeadzoneMm: number | null;
  userFeedback: string;
}

export const DEFAULT_KEYBOARD_PROFILE: KeyboardProfile = {
  keyboardModel: '',
  apMm: null,
  rtUpMm: null,
  rtDownMm: null,
  switchInfo: '',
  crtStatus: 'unknown',
  topDeadzoneMm: null,
  bottomDeadzoneMm: null,
  userFeedback: '',
};

export interface DirectionMetrics {
  count: number;
  signedDiffP50Ms: number | null;
  overlapCount: number;
  overlapRate: number;
  overlapP50Ms: number | null;
  overlapP90Ms: number | null;
  gapCount: number;
  gapRate: number;
  gapP50Ms: number | null;
  gapP90Ms: number | null;
  zeroCount: number;
}

export interface AggregatedHeMetrics {
  sampleCount: number;
  perfectStopRate: number;
  perfectThresholdMs: number;
  lowSampleWarning: boolean;
  socdSuspected: boolean;
  overall: DirectionMetrics;
  leftToRight: DirectionMetrics;
  rightToLeft: DirectionMetrics;
  totalInputCount: number;
  filteredNonHorizontalCount: number;
  filteredUnknownDirectionCount: number;
  filteredVerticalCount: number;
  filteredShortHoldCount: number;
  excludeVertical: boolean;
  minFromHoldMs: number;
}

export interface TuningRoundSnapshot {
  sessionId: string;
  roundIndex: number;
  createdAtIso: string;
  perfectThresholdMs: number;
  profile: KeyboardProfile;
  metrics: AggregatedHeMetrics;
}

export interface ParameterChange {
  field: keyof KeyboardProfile;
  label: string;
  previous: string;
  current: string;
}

export interface MetricChange {
  key: string;
  label: string;
  unit: 'ms' | 'percent';
  previous: number | null;
  current: number | null;
  delta: number | null;
  deltaPercent: number | null;
}

export interface RoundDiff {
  isFirstRound: boolean;
  parameterChanges: ParameterChange[];
  metricChanges: MetricChange[];
  perfectThresholdChanged: boolean;
  lines: string[];
}
