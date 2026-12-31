import { beforeAll, describe, expect, it, vi } from 'vitest';
import type { CounterStrafingAssessmentRecord } from '@core/counter-strafing/types';
import { counterStrafingRuntimeAssessmentSnapshot } from '../../composables/useCounterStrafingRuntimeState';
import { useHeTuningSession } from './useHeTuningSession';

let timestamp = 0;
function record(diffMs: number): CounterStrafingAssessmentRecord {
  timestamp += 1000;
  return {
    axis: 'horizontal',
    fromKey: 'A',
    toKey: 'D',
    diffMs,
    timing: diffMs < 0 ? 'early' : 'late',
    timingLabel: '',
    isPerfect: Math.abs(diffMs) <= 2,
    isSuccess: Math.abs(diffMs) <= 10,
    timestampMs: timestamp,
    fromRole: 'left',
    toRole: 'right',
    fromHoldMs: 300,
    verticalHeld: false,
  };
}

function setRecords(records: CounterStrafingAssessmentRecord[]) {
  counterStrafingRuntimeAssessmentSnapshot.value = {
    ...counterStrafingRuntimeAssessmentSnapshot.value,
    records,
  };
}

describe('useHeTuningSession', () => {
  beforeAll(() => {
    const data = new Map<string, string>();
    vi.stubGlobal('localStorage', {
      getItem: (key: string) => data.get(key) ?? null,
      setItem: (key: string, value: string) => { data.set(key, value); },
      removeItem: (key: string) => { data.delete(key); },
    });
    vi.stubGlobal('navigator', {
      clipboard: { writeText: vi.fn(async () => undefined) },
    });
  });

  it('includes existing records, then slices from the watermark on a new round', () => {
    const session = useHeTuningSession();
    const first = [record(-20), record(10)];
    setRecords(first);
    expect(session.metrics.value.sampleCount).toBe(2);

    session.startNewRound();
    expect(session.metrics.value.sampleCount).toBe(0);

    setRecords([...first, record(-5)]);
    expect(session.metrics.value.sampleCount).toBe(1);
    expect(session.metrics.value.leftToRight.overlapP50Ms).toBe(5);
  });

  it('copying twice upserts one history round and previous excludes itself', async () => {
    const session = useHeTuningSession();
    await session.copyPrompt();
    await session.copyPrompt();
    const ownRounds = session.history.value.filter(
      (item) => item.sessionId === session.sessionId.value,
    );
    expect(ownRounds).toHaveLength(1);
    expect(session.previousSnapshot.value?.sessionId).not.toBe(session.sessionId.value);
  });
});
