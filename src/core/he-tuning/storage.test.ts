import { describe, expect, it } from 'vitest';
import { aggregateHeMetrics } from './aggregator';
import {
  clearHistory,
  createTuningRoundSnapshot,
  HE_TUNING_HISTORY_KEY,
  HE_TUNING_PROFILE_KEY,
  loadHistory,
  loadKeyboardProfile,
  nextRoundIndex,
  saveKeyboardProfile,
  upsertRoundSnapshot,
  type StorageLike,
} from './storage';
import { DEFAULT_KEYBOARD_PROFILE, type KeyboardProfile } from './types';

function mockStorage(): StorageLike & { data: Map<string, string> } {
  const data = new Map<string, string>();
  return {
    data,
    getItem: (key) => data.get(key) ?? null,
    setItem: (key, value) => { data.set(key, value); },
    removeItem: (key) => { data.delete(key); },
  };
}

const profile: KeyboardProfile = {
  ...DEFAULT_KEYBOARD_PROFILE,
  keyboardModel: 'Test HE',
  apMm: 0.4,
  rtUpMm: 0.2,
  rtDownMm: 0.15,
  crtStatus: 'on',
};

function snapshot(sessionId: string, roundIndex: number) {
  return createTuningRoundSnapshot({
    sessionId,
    roundIndex,
    profile,
    metrics: aggregateHeMetrics([], { perfectThresholdMs: 2 }),
    perfectThresholdMs: 2,
    now: new Date('2026-12-31T10:00:00.000Z'),
  });
}

describe('keyboard profile storage', () => {
  it('round-trips through injected storage', () => {
    const storage = mockStorage();
    saveKeyboardProfile(profile, storage);
    expect(loadKeyboardProfile(storage)).toEqual(profile);
  });

  it('falls back to defaults on corrupt or invalid JSON', () => {
    const storage = mockStorage();
    storage.setItem(HE_TUNING_PROFILE_KEY, '{not json');
    expect(loadKeyboardProfile(storage)).toEqual(DEFAULT_KEYBOARD_PROFILE);

    storage.setItem(HE_TUNING_PROFILE_KEY, JSON.stringify({ apMm: 'fast', crtStatus: 'maybe' }));
    const loaded = loadKeyboardProfile(storage);
    expect(loaded.apMm).toBeNull();
    expect(loaded.crtStatus).toBe('unknown');
  });
});

describe('round history storage', () => {
  it('overwrites the same sessionId instead of duplicating the round', () => {
    const storage = mockStorage();
    upsertRoundSnapshot(snapshot('session-1', 1), storage);
    const updated = { ...snapshot('session-1', 1), roundIndex: 1 };
    updated.profile = { ...profile, rtUpMm: 0.1 };
    const history = upsertRoundSnapshot(updated, storage);
    expect(history).toHaveLength(1);
    expect(history[0].profile.rtUpMm).toBe(0.1);
    expect(loadHistory(storage)).toHaveLength(1);
  });

  it('keeps only the most recent 5 rounds', () => {
    const storage = mockStorage();
    for (let i = 1; i <= 7; i += 1) {
      upsertRoundSnapshot(snapshot(`session-${i}`, i), storage);
    }
    const history = loadHistory(storage);
    expect(history).toHaveLength(5);
    expect(history.map((item) => item.sessionId)).toEqual([
      'session-3', 'session-4', 'session-5', 'session-6', 'session-7',
    ]);
    expect(nextRoundIndex(history)).toBe(8);
  });

  it('clears history and tolerates corrupt history JSON', () => {
    const storage = mockStorage();
    upsertRoundSnapshot(snapshot('session-1', 1), storage);
    clearHistory(storage);
    expect(loadHistory(storage)).toEqual([]);

    storage.setItem(HE_TUNING_HISTORY_KEY, '[{"bogus":true}]');
    expect(loadHistory(storage)).toEqual([]);
  });

  it('stamps snapshots with wall-clock ISO time', () => {
    const created = snapshot('session-1', 1);
    expect(created.createdAtIso).toBe('2026-12-31T10:00:00.000Z');
  });
});
