import {
  DEFAULT_KEYBOARD_PROFILE,
  type AggregatedHeMetrics,
  type CrtStatus,
  type KeyboardProfile,
  type TuningRoundSnapshot,
} from './types';

export interface StorageLike {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
  removeItem(key: string): void;
}

export const HE_TUNING_PROFILE_KEY = 'cs-match-hud.he-tuning.profile.v1';
export const HE_TUNING_HISTORY_KEY = 'cs-match-hud.he-tuning.history.v1';
export const HE_TUNING_HISTORY_LIMIT = 5;

function defaultStorage(): StorageLike | null {
  try {
    return typeof localStorage !== 'undefined' ? localStorage : null;
  } catch {
    return null;
  }
}

function resolveStorage(storage?: StorageLike | null): StorageLike | null {
  return storage === undefined ? defaultStorage() : storage;
}

function safeParse(raw: string | null): unknown {
  if (!raw) return null;
  try {
    return JSON.parse(raw) as unknown;
  } catch {
    return null;
  }
}

function asRecord(value: unknown): Record<string, unknown> | null {
  return typeof value === 'object' && value !== null && !Array.isArray(value)
    ? value as Record<string, unknown>
    : null;
}

function asString(value: unknown): string {
  return typeof value === 'string' ? value : '';
}

function asNullableNumber(value: unknown): number | null {
  return typeof value === 'number' && Number.isFinite(value) ? value : null;
}

function asCrtStatus(value: unknown): CrtStatus {
  return value === 'on' || value === 'off' || value === 'unknown' ? value : 'unknown';
}

export function normalizeKeyboardProfile(value: unknown): KeyboardProfile {
  const record = asRecord(value);
  if (!record) return { ...DEFAULT_KEYBOARD_PROFILE };
  return {
    keyboardModel: asString(record.keyboardModel),
    apMm: asNullableNumber(record.apMm),
    rtUpMm: asNullableNumber(record.rtUpMm),
    rtDownMm: asNullableNumber(record.rtDownMm),
    switchInfo: asString(record.switchInfo),
    crtStatus: asCrtStatus(record.crtStatus),
    topDeadzoneMm: asNullableNumber(record.topDeadzoneMm),
    bottomDeadzoneMm: asNullableNumber(record.bottomDeadzoneMm),
    userFeedback: asString(record.userFeedback),
  };
}

export function loadKeyboardProfile(storage?: StorageLike | null): KeyboardProfile {
  const store = resolveStorage(storage);
  if (!store) return { ...DEFAULT_KEYBOARD_PROFILE };
  try {
    return normalizeKeyboardProfile(safeParse(store.getItem(HE_TUNING_PROFILE_KEY)));
  } catch {
    return { ...DEFAULT_KEYBOARD_PROFILE };
  }
}

export function saveKeyboardProfile(
  profile: KeyboardProfile,
  storage?: StorageLike | null,
): KeyboardProfile {
  const normalized = normalizeKeyboardProfile(profile);
  const store = resolveStorage(storage);
  try {
    store?.setItem(HE_TUNING_PROFILE_KEY, JSON.stringify(normalized));
  } catch {
    // Storage may be unavailable (private mode / quota); the in-memory value still returns.
  }
  return normalized;
}

function normalizeSnapshot(value: unknown): TuningRoundSnapshot | null {
  const record = asRecord(value);
  if (!record) return null;
  const sessionId = asString(record.sessionId);
  const metrics = asRecord(record.metrics);
  if (!sessionId || !metrics) return null;
  const roundIndex = typeof record.roundIndex === 'number' && Number.isFinite(record.roundIndex)
    ? Math.max(1, Math.trunc(record.roundIndex))
    : 1;
  const perfectThresholdMs = asNullableNumber(record.perfectThresholdMs) ?? 0;
  return {
    sessionId,
    roundIndex,
    createdAtIso: asString(record.createdAtIso),
    perfectThresholdMs,
    profile: normalizeKeyboardProfile(record.profile),
    metrics: metrics as unknown as AggregatedHeMetrics,
  };
}

export function loadHistory(storage?: StorageLike | null): TuningRoundSnapshot[] {
  const store = resolveStorage(storage);
  if (!store) return [];
  try {
    const parsed = safeParse(store.getItem(HE_TUNING_HISTORY_KEY));
    if (!Array.isArray(parsed)) return [];
    return parsed
      .map(normalizeSnapshot)
      .filter((snapshot): snapshot is TuningRoundSnapshot => snapshot !== null)
      .slice(-HE_TUNING_HISTORY_LIMIT);
  } catch {
    return [];
  }
}

function saveHistory(
  history: TuningRoundSnapshot[],
  storage?: StorageLike | null,
): TuningRoundSnapshot[] {
  const trimmed = history.slice(-HE_TUNING_HISTORY_LIMIT);
  const store = resolveStorage(storage);
  try {
    store?.setItem(HE_TUNING_HISTORY_KEY, JSON.stringify(trimmed));
  } catch {
    // See saveKeyboardProfile.
  }
  return trimmed;
}

/**
 * Insert or replace a round snapshot. A snapshot with an existing sessionId
 * overwrites that round in place, so copying then exporting the same round
 * never creates a duplicate. New rounds are appended and history is capped
 * at the most recent 5 rounds.
 */
export function upsertRoundSnapshot(
  snapshot: TuningRoundSnapshot,
  storage?: StorageLike | null,
): TuningRoundSnapshot[] {
  const history = loadHistory(storage);
  const existingIndex = history.findIndex((item) => item.sessionId === snapshot.sessionId);
  if (existingIndex >= 0) {
    history[existingIndex] = snapshot;
  } else {
    history.push(snapshot);
  }
  return saveHistory(history, storage);
}

export function clearHistory(storage?: StorageLike | null): void {
  const store = resolveStorage(storage);
  try {
    store?.removeItem(HE_TUNING_HISTORY_KEY);
  } catch {
    // See saveKeyboardProfile.
  }
}

export function nextRoundIndex(history: readonly TuningRoundSnapshot[]): number {
  if (history.length === 0) return 1;
  return Math.max(...history.map((snapshot) => snapshot.roundIndex)) + 1;
}

export function createTuningRoundSnapshot(input: {
  sessionId: string;
  roundIndex: number;
  profile: KeyboardProfile;
  metrics: AggregatedHeMetrics;
  perfectThresholdMs: number;
  now?: Date;
}): TuningRoundSnapshot {
  return {
    sessionId: input.sessionId,
    roundIndex: input.roundIndex,
    createdAtIso: (input.now ?? new Date()).toISOString(),
    perfectThresholdMs: input.perfectThresholdMs,
    profile: normalizeKeyboardProfile(input.profile),
    metrics: input.metrics,
  };
}
