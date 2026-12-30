import type {
  AssessmentAxis,
  CounterStrafingAssessmentRecord,
} from './types';

export type TuningKeyRole = 'left' | 'right' | 'forward' | 'back';

export interface TuningKeyProfile {
  actuationMm: number | null;
  rapidTriggerMm: number | null;
}

export interface TuningProfile {
  keyboardModel: string;
  pollingHz: number | null;
  notes: string;
  keys: Record<TuningKeyRole, TuningKeyProfile>;
}

export type TuningRecommendation =
  | 'insufficient'
  | 'early'
  | 'late'
  | 'balanced';

export interface TuningStats {
  count: number;
  meanMs: number;
  medianMs: number;
  medianAbsMs: number;
  q1Ms: number;
  q3Ms: number;
  iqrMs: number;
  stdDevMs: number;
  earlyRate: number;
  lateRate: number;
  within2Rate: number;
  within5Rate: number;
  within10Rate: number;
  medianHoldMs: number | null;
  recommendation: TuningRecommendation;
}

export interface TuningDirectionStats extends TuningStats {
  axis: AssessmentAxis;
  fromKey: string;
  toKey: string;
}

export interface TuningExportKeyLabels {
  left: string;
  right: string;
  forward: string;
  back: string;
}

export const EMPTY_TUNING_PROFILE: TuningProfile = {
  keyboardModel: '',
  pollingHz: null,
  notes: '',
  keys: {
    left: { actuationMm: null, rapidTriggerMm: null },
    right: { actuationMm: null, rapidTriggerMm: null },
    forward: { actuationMm: null, rapidTriggerMm: null },
    back: { actuationMm: null, rapidTriggerMm: null },
  },
};

const MIN_RECOMMENDATION_SAMPLES = 30;
const RECOMMENDATION_MEDIAN_THRESHOLD_MS = 5;

function round1(value: number): number {
  return Math.round(value * 10) / 10;
}

function quantile(sorted: number[], q: number): number {
  if (!sorted.length) return 0;
  const pos = (sorted.length - 1) * q;
  const base = Math.floor(pos);
  const rest = pos - base;
  const next = sorted[base + 1];
  return next === undefined ? sorted[base] : sorted[base] + rest * (next - sorted[base]);
}

function rate(count: number, total: number): number {
  return total ? round1((count / total) * 100) : 0;
}

export function analyzeTuningRecords(
  records: CounterStrafingAssessmentRecord[],
): TuningStats {
  const diffs = records.map((record) => record.diffMs).sort((a, b) => a - b);
  const count = diffs.length;
  const mean = count ? diffs.reduce((sum, value) => sum + value, 0) / count : 0;
  const median = quantile(diffs, 0.5);
  const q1 = quantile(diffs, 0.25);
  const q3 = quantile(diffs, 0.75);
  const variance = count
    ? diffs.reduce((sum, value) => sum + (value - mean) ** 2, 0) / count
    : 0;
  const holds = records
    .map((record) => record.fromKeyHoldMs)
    .filter((value): value is number => typeof value === 'number' && Number.isFinite(value))
    .sort((a, b) => a - b);

  let recommendation: TuningRecommendation = 'balanced';
  if (count < MIN_RECOMMENDATION_SAMPLES) recommendation = 'insufficient';
  else if (median <= -RECOMMENDATION_MEDIAN_THRESHOLD_MS) recommendation = 'early';
  else if (median >= RECOMMENDATION_MEDIAN_THRESHOLD_MS) recommendation = 'late';

  return {
    count,
    meanMs: round1(mean),
    medianMs: round1(median),
    medianAbsMs: round1(quantile(diffs.map(Math.abs).sort((a, b) => a - b), 0.5)),
    q1Ms: round1(q1),
    q3Ms: round1(q3),
    iqrMs: round1(q3 - q1),
    stdDevMs: round1(Math.sqrt(variance)),
    earlyRate: rate(diffs.filter((value) => value < 0).length, count),
    lateRate: rate(diffs.filter((value) => value > 0).length, count),
    within2Rate: rate(diffs.filter((value) => Math.abs(value) <= 2).length, count),
    within5Rate: rate(diffs.filter((value) => Math.abs(value) <= 5).length, count),
    within10Rate: rate(diffs.filter((value) => Math.abs(value) <= 10).length, count),
    medianHoldMs: holds.length ? round1(quantile(holds, 0.5)) : null,
    recommendation,
  };
}

export function analyzeTuningByDirection(
  records: CounterStrafingAssessmentRecord[],
): TuningDirectionStats[] {
  const groups = new Map<string, CounterStrafingAssessmentRecord[]>();
  for (const record of records) {
    const key = `${record.axis}\u0000${record.fromKey}\u0000${record.toKey}`;
    const group = groups.get(key);
    if (group) group.push(record);
    else groups.set(key, [record]);
  }

  return [...groups.values()]
    .map((group) => ({
      axis: group[0].axis,
      fromKey: group[0].fromKey,
      toKey: group[0].toKey,
      ...analyzeTuningRecords(group),
    }))
    .sort((a, b) => b.count - a.count || a.fromKey.localeCompare(b.fromKey));
}

function roleForKey(
  label: string,
  labels?: TuningExportKeyLabels,
): TuningKeyRole | null {
  if (!labels) return null;
  const roles: TuningKeyRole[] = ['left', 'right', 'forward', 'back'];
  return roles.find((role) => labels[role] === label) ?? null;
}

function keyProfileFor(
  label: string,
  profile: TuningProfile,
  labels?: TuningExportKeyLabels,
): TuningKeyProfile {
  const role = roleForKey(label, labels);
  return role ? profile.keys[role] : { actuationMm: null, rapidTriggerMm: null };
}

function csvCell(value: string | number | boolean | null | undefined): string {
  if (value === null || value === undefined) return '';
  let text = String(value);
  // Prevent spreadsheet formula injection from free-text profile fields.
  if (/^[=+\-@\t\r]/.test(text)) text = `'${text}`;
  return /[",\r\n]/.test(text) ? `"${text.replaceAll('"', '""')}"` : text;
}

export function buildTuningCsv(
  records: CounterStrafingAssessmentRecord[],
  profile: TuningProfile,
  labels?: TuningExportKeyLabels,
  exportedAt = new Date(),
): string {
  const header = [
    'exported_at',
    'keyboard_model',
    'polling_hz',
    'notes',
    'axis',
    'from_key',
    'to_key',
    'from_actuation_mm',
    'from_rapid_trigger_mm',
    'to_actuation_mm',
    'to_rapid_trigger_mm',
    'diff_ms',
    'timing',
    'is_perfect',
    'is_success',
    'from_key_hold_ms',
    'timestamp_ms',
    'context_mode',
  ];
  const rows = records.map((record) => {
    const from = keyProfileFor(record.fromKey, profile, labels);
    const to = keyProfileFor(record.toKey, profile, labels);
    return [
      exportedAt.toISOString(),
      profile.keyboardModel,
      profile.pollingHz,
      profile.notes,
      record.axis,
      record.fromKey,
      record.toKey,
      from.actuationMm,
      from.rapidTriggerMm,
      to.actuationMm,
      to.rapidTriggerMm,
      record.diffMs,
      record.timing,
      record.isPerfect,
      record.isSuccess,
      record.fromKeyHoldMs ?? null,
      record.timestampMs,
      record.contextMode ?? 'basic',
    ].map(csvCell).join(',');
  });
  // BOM keeps Chinese keyboard names/notes readable when opened in Excel.
  return `\uFEFF${[header.join(','), ...rows].join('\r\n')}\r\n`;
}

export function buildTuningJson(
  records: CounterStrafingAssessmentRecord[],
  profile: TuningProfile,
  labels?: TuningExportKeyLabels,
  exportedAt = new Date(),
): string {
  return `${JSON.stringify(
    {
      schemaVersion: 1,
      exportedAt: exportedAt.toISOString(),
      profile,
      keyLabels: labels ?? null,
      summary: {
        overall: analyzeTuningRecords(records),
        byDirection: analyzeTuningByDirection(records),
      },
      samples: records,
    },
    null,
    2,
  )}\n`;
}

export function tuningExportFileName(
  extension: 'csv' | 'json',
  profile: TuningProfile,
  exportedAt = new Date(),
): string {
  const pad = (value: number) => String(value).padStart(2, '0');
  const stamp = [
    exportedAt.getFullYear(),
    pad(exportedAt.getMonth() + 1),
    pad(exportedAt.getDate()),
    '-',
    pad(exportedAt.getHours()),
    pad(exportedAt.getMinutes()),
    pad(exportedAt.getSeconds()),
  ].join('');
  const model = profile.keyboardModel
    .trim()
    .replace(/[^\p{L}\p{N}._-]+/gu, '-')
    .replace(/^-+|-+$/g, '')
    .slice(0, 40);
  return `cs-counter-strafe-tuning-${stamp}${model ? `-${model}` : ''}.${extension}`;
}
