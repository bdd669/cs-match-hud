import type { CounterStrafingAssessmentRecord } from '@core/counter-strafing/types';
import type {
  AggregatedHeMetrics,
  DirectionMetrics,
  KeyboardProfile,
  MetricChange,
  ParameterChange,
  RoundDiff,
  TuningRoundSnapshot,
} from './types';

export interface AggregateHeMetricsOptions {
  leftKeyLabel?: string;
  rightKeyLabel?: string;
  perfectThresholdMs: number;
  excludeVertical?: boolean;
  minFromHoldMs?: number;
}

type Direction = 'leftToRight' | 'rightToLeft';

export function round1(value: number): number {
  return Math.round(value * 10) / 10;
}

/** Linear interpolation percentile (R-7), rounded to 1 decimal. Empty input returns null. */
export function percentileR7(values: readonly number[], percentile: number): number | null {
  const sorted = values.filter((value) => Number.isFinite(value)).sort((a, b) => a - b);
  if (sorted.length === 0) return null;
  if (sorted.length === 1) return round1(sorted[0]);

  const rank = (percentile / 100) * (sorted.length - 1);
  const lower = Math.floor(rank);
  const upper = Math.ceil(rank);
  if (lower === upper) return round1(sorted[lower]);
  const weight = rank - lower;
  return round1(sorted[lower] * (1 - weight) + sorted[upper] * weight);
}

function directionOf(
  record: CounterStrafingAssessmentRecord,
  options: AggregateHeMetricsOptions,
): Direction | null {
  if (record.fromRole && record.toRole) {
    if (record.fromRole === 'left' && record.toRole === 'right') return 'leftToRight';
    if (record.fromRole === 'right' && record.toRole === 'left') return 'rightToLeft';
    return null;
  }

  const left = options.leftKeyLabel ?? 'A';
  const right = options.rightKeyLabel ?? 'D';
  if (record.fromKey === left && record.toKey === right) return 'leftToRight';
  if (record.fromKey === right && record.toKey === left) return 'rightToLeft';
  return null;
}

function summarize(records: readonly CounterStrafingAssessmentRecord[]): DirectionMetrics {
  const diffs = records.map((record) => record.diffMs).filter((value) => Number.isFinite(value));
  const overlaps = diffs.filter((value) => value < 0).map((value) => -value);
  const gaps = diffs.filter((value) => value > 0);
  const count = diffs.length;
  const rate = (part: number) => (count === 0 ? 0 : round1((part / count) * 100));

  return {
    count,
    signedDiffP50Ms: percentileR7(diffs, 50),
    overlapCount: overlaps.length,
    overlapRate: rate(overlaps.length),
    overlapP50Ms: percentileR7(overlaps, 50),
    overlapP90Ms: percentileR7(overlaps, 90),
    gapCount: gaps.length,
    gapRate: rate(gaps.length),
    gapP50Ms: percentileR7(gaps, 50),
    gapP90Ms: percentileR7(gaps, 90),
    zeroCount: diffs.filter((value) => value === 0).length,
  };
}

function socdSuspectedFor(metrics: DirectionMetrics): boolean {
  return metrics.overlapRate >= 30
    && metrics.overlapP50Ms !== null
    && metrics.overlapP50Ms <= 2.0;
}

export function aggregateHeMetrics(
  records: readonly CounterStrafingAssessmentRecord[],
  options: AggregateHeMetricsOptions,
): AggregatedHeMetrics {
  const excludeVertical = options.excludeVertical ?? true;
  const minFromHoldMs = options.minFromHoldMs ?? 120;

  let filteredNonHorizontalCount = 0;
  let filteredUnknownDirectionCount = 0;
  let filteredVerticalCount = 0;
  let filteredShortHoldCount = 0;

  const kept: CounterStrafingAssessmentRecord[] = [];
  const leftToRight: CounterStrafingAssessmentRecord[] = [];
  const rightToLeft: CounterStrafingAssessmentRecord[] = [];

  for (const record of records) {
    if (record.axis !== 'horizontal') {
      filteredNonHorizontalCount += 1;
      continue;
    }
    const direction = directionOf(record, options);
    if (!direction) {
      filteredUnknownDirectionCount += 1;
      continue;
    }
    if (excludeVertical && record.verticalHeld === true) {
      filteredVerticalCount += 1;
      continue;
    }
    if (
      minFromHoldMs > 0
      && typeof record.fromHoldMs === 'number'
      && Number.isFinite(record.fromHoldMs)
      && record.fromHoldMs < minFromHoldMs
    ) {
      filteredShortHoldCount += 1;
      continue;
    }
    kept.push(record);
    (direction === 'leftToRight' ? leftToRight : rightToLeft).push(record);
  }

  const overall = summarize(kept);
  const lr = summarize(leftToRight);
  const rl = summarize(rightToLeft);
  const sampleCount = kept.length;
  const perfectCount = kept.filter((record) => record.isPerfect).length;

  return {
    sampleCount,
    perfectStopRate: sampleCount === 0 ? 0 : round1((perfectCount / sampleCount) * 100),
    perfectThresholdMs: options.perfectThresholdMs,
    lowSampleWarning: sampleCount < 15,
    socdSuspected: sampleCount >= 10
      && (socdSuspectedFor(overall) || socdSuspectedFor(lr) || socdSuspectedFor(rl)),
    overall,
    leftToRight: lr,
    rightToLeft: rl,
    totalInputCount: records.length,
    filteredNonHorizontalCount,
    filteredUnknownDirectionCount,
    filteredVerticalCount,
    filteredShortHoldCount,
    excludeVertical,
    minFromHoldMs,
  };
}

const PROFILE_LABELS: Record<keyof KeyboardProfile, string> = {
  keyboardModel: '键盘型号',
  apMm: '触发键程 (AP)',
  rtUpMm: 'RT 抬起',
  rtDownMm: 'RT 按下',
  switchInfo: '总键程 / 轴体类型',
  crtStatus: '连续快速触发 (CRT)',
  topDeadzoneMm: '顶部死区',
  bottomDeadzoneMm: '底部死区',
  userFeedback: '主观手感反馈',
};

const MM_FIELDS = new Set<keyof KeyboardProfile>([
  'apMm',
  'rtUpMm',
  'rtDownMm',
  'topDeadzoneMm',
  'bottomDeadzoneMm',
]);

export function formatProfileValue(field: keyof KeyboardProfile, profile: KeyboardProfile): string {
  const value = profile[field];
  if (value === null || value === undefined || value === '') return '未填写';
  if (field === 'crtStatus') {
    return value === 'on' ? '开启' : value === 'off' ? '关闭' : '未知';
  }
  if (typeof value === 'number') {
    if (!Number.isFinite(value)) return '未填写';
    return MM_FIELDS.has(field) ? `${trimNumber(value)}mm` : trimNumber(value);
  }
  return String(value);
}

export function trimNumber(value: number): string {
  return String(Math.round(value * 1000) / 1000);
}

function metricChange(
  key: string,
  label: string,
  unit: MetricChange['unit'],
  previous: number | null,
  current: number | null,
): MetricChange {
  const delta = previous === null || current === null ? null : round1(current - previous);
  const deltaPercent = delta === null || previous === null || previous === 0
    ? null
    : round1((delta / Math.abs(previous)) * 100);
  return { key, label, unit, previous, current, delta, deltaPercent };
}

function formatMetricValue(value: number | null, unit: MetricChange['unit']): string {
  if (value === null || !Number.isFinite(value)) return '暂无';
  return unit === 'ms' ? `${value.toFixed(1)}ms` : `${value.toFixed(1)}%`;
}

function formatMetricChange(change: MetricChange): string {
  const base = `${change.label}: ${formatMetricValue(change.previous, change.unit)} -> ${formatMetricValue(change.current, change.unit)}`;
  if (change.delta === null) return base;
  const sign = change.delta > 0 ? '+' : '';
  const deltaText = change.unit === 'ms'
    ? `${sign}${change.delta.toFixed(1)}ms`
    : `${sign}${change.delta.toFixed(1)} 个百分点`;
  const percentText = change.deltaPercent === null
    ? ''
    : `, ${change.deltaPercent > 0 ? '+' : ''}${change.deltaPercent.toFixed(1)}%`;
  return `${base} (${deltaText}${percentText})`;
}

export function computeRoundDiff(
  current: TuningRoundSnapshot,
  previous?: TuningRoundSnapshot | null,
): RoundDiff {
  if (!previous || previous.sessionId === current.sessionId) {
    return {
      isFirstRound: true,
      parameterChanges: [],
      metricChanges: [],
      perfectThresholdChanged: false,
      lines: [],
    };
  }

  const parameterChanges: ParameterChange[] = [];
  for (const field of Object.keys(PROFILE_LABELS) as (keyof KeyboardProfile)[]) {
    if (current.profile[field] !== previous.profile[field]) {
      parameterChanges.push({
        field,
        label: PROFILE_LABELS[field],
        previous: formatProfileValue(field, previous.profile),
        current: formatProfileValue(field, current.profile),
      });
    }
  }

  const metricChanges = [
    metricChange('perfectStopRate', '完美急停率', 'percent',
      previous.metrics.perfectStopRate, current.metrics.perfectStopRate),
    metricChange('leftToRight.overlapP50Ms', '左 → 右重叠 P50', 'ms',
      previous.metrics.leftToRight.overlapP50Ms, current.metrics.leftToRight.overlapP50Ms),
    metricChange('leftToRight.gapP50Ms', '左 → 右空档 P50', 'ms',
      previous.metrics.leftToRight.gapP50Ms, current.metrics.leftToRight.gapP50Ms),
    metricChange('rightToLeft.overlapP50Ms', '右 → 左重叠 P50', 'ms',
      previous.metrics.rightToLeft.overlapP50Ms, current.metrics.rightToLeft.overlapP50Ms),
    metricChange('rightToLeft.gapP50Ms', '右 → 左空档 P50', 'ms',
      previous.metrics.rightToLeft.gapP50Ms, current.metrics.rightToLeft.gapP50Ms),
  ];

  const perfectThresholdChanged = current.perfectThresholdMs !== previous.perfectThresholdMs;
  const lines: string[] = [];
  if (parameterChanges.length > 0) {
    lines.push('参数变更：');
    for (const change of parameterChanges) {
      lines.push(`- ${change.label}: ${change.previous} -> ${change.current}`);
    }
  } else {
    lines.push('参数变更：无（与上一轮相同）');
  }
  lines.push('关键指标变化：');
  for (const change of metricChanges) {
    lines.push(`- ${formatMetricChange(change)}`);
  }
  if (perfectThresholdChanged) {
    lines.push(
      `- 注意：完美判定阈值由 ±${trimNumber(previous.perfectThresholdMs)}ms 变为 ±${trimNumber(current.perfectThresholdMs)}ms，完美急停率口径有变，不宜直接横向比较。`,
    );
  }

  return {
    isFirstRound: false,
    parameterChanges,
    metricChanges,
    perfectThresholdChanged,
    lines,
  };
}
