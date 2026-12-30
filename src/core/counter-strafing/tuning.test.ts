import { describe, expect, it } from 'vitest';
import type { CounterStrafingAssessmentRecord } from './types';
import {
  analyzeTuningByDirection,
  analyzeTuningRecords,
  buildTuningCsv,
  buildTuningJson,
  tuningExportFileName,
  type TuningProfile,
} from './tuning';

function record(
  diffMs: number,
  fromKey = 'A',
  toKey = 'D',
  fromKeyHoldMs = 300,
): CounterStrafingAssessmentRecord {
  return {
    axis: fromKey === 'W' || fromKey === 'S' ? 'vertical' : 'horizontal',
    fromKey,
    toKey,
    diffMs,
    timing: Math.abs(diffMs) <= 2 ? 'perfect' : diffMs < 0 ? 'early' : 'late',
    timingLabel: '',
    isPerfect: Math.abs(diffMs) <= 2,
    isSuccess: Math.abs(diffMs) <= 10,
    timestampMs: 1_700_000_000_000 + diffMs,
    fromKeyHoldMs,
    contextMode: 'enhanced',
  };
}

const profile: TuningProfile = {
  keyboardModel: 'Test "75", Pro',
  pollingHz: 8000,
  notes: '=not-a-formula',
  keys: {
    left: { actuationMm: 0.3, rapidTriggerMm: 0.1 },
    right: { actuationMm: 0.4, rapidTriggerMm: 0.15 },
    forward: { actuationMm: 0.5, rapidTriggerMm: 0.2 },
    back: { actuationMm: 0.6, rapidTriggerMm: 0.25 },
  },
};
const labels = { left: 'A', right: 'D', forward: 'W', back: 'S' };

describe('tuning analysis', () => {
  it('uses median and distribution rates instead of only the mean', () => {
    const stats = analyzeTuningRecords([
      record(-20),
      record(-10),
      record(0),
      record(10),
      record(20),
    ]);
    expect(stats).toMatchObject({
      count: 5,
      meanMs: 0,
      medianMs: 0,
      medianAbsMs: 10,
      q1Ms: -10,
      q3Ms: 10,
      iqrMs: 20,
      earlyRate: 40,
      lateRate: 40,
      within2Rate: 20,
      within10Rate: 60,
      medianHoldMs: 300,
      recommendation: 'insufficient',
    });
  });

  it('groups directions and only recommends after enough samples', () => {
    const records = [
      ...Array.from({ length: 30 }, () => record(8, 'A', 'D')),
      ...Array.from({ length: 30 }, () => record(-8, 'D', 'A')),
    ];
    const groups = analyzeTuningByDirection(records);
    expect(groups).toHaveLength(2);
    expect(groups.find((group) => group.fromKey === 'A')?.recommendation).toBe('late');
    expect(groups.find((group) => group.fromKey === 'D')?.recommendation).toBe('early');
  });
});

describe('tuning export', () => {
  const exportedAt = new Date('2026-12-30T06:50:00.000Z');

  it('exports profile metadata and per-key settings to CSV safely', () => {
    const csv = buildTuningCsv([record(6)], profile, labels, exportedAt);
    expect(csv.startsWith('\uFEFFexported_at,keyboard_model')).toBe(true);
    expect(csv).toContain('"Test ""75"", Pro"');
    expect(csv).toContain("'=not-a-formula");
    expect(csv).toContain('horizontal,A,D,0.3,0.1,0.4,0.15,6,late');
    expect(csv).toContain(',300,');
  });

  it('exports profile, summary and raw samples to JSON', () => {
    const parsed = JSON.parse(
      buildTuningJson([record(-3), record(4, 'D', 'A')], profile, labels, exportedAt),
    );
    expect(parsed.schemaVersion).toBe(1);
    expect(parsed.profile.keyboardModel).toBe(profile.keyboardModel);
    expect(parsed.summary.overall.count).toBe(2);
    expect(parsed.summary.byDirection).toHaveLength(2);
    expect(parsed.samples[0].fromKeyHoldMs).toBe(300);
  });

  it('builds a filesystem-safe dated filename', () => {
    expect(
      tuningExportFileName('csv', profile, new Date(2026, 11, 30, 14, 50, 5)),
    ).toBe('cs-counter-strafe-tuning-20261230-145005-Test-75-Pro.csv');
  });
});
