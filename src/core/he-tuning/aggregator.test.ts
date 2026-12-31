import { describe, expect, it } from 'vitest';
import type { CounterStrafingAssessmentRecord } from '@core/counter-strafing/types';
import { aggregateHeMetrics, computeRoundDiff, percentileR7 } from './aggregator';
import { createTuningRoundSnapshot } from './storage';
import { DEFAULT_KEYBOARD_PROFILE, type KeyboardProfile } from './types';

let timestamp = 0;
function record(
  overrides: Partial<CounterStrafingAssessmentRecord> = {},
): CounterStrafingAssessmentRecord {
  timestamp += 1000;
  const diffMs = overrides.diffMs ?? 10;
  return {
    axis: 'horizontal',
    fromKey: 'A',
    toKey: 'D',
    diffMs,
    timing: diffMs < 0 ? 'early' : diffMs > 0 ? 'late' : 'perfect',
    timingLabel: '',
    isPerfect: Math.abs(diffMs) <= 2,
    isSuccess: Math.abs(diffMs) <= 10,
    timestampMs: timestamp,
    contextMode: 'basic',
    fromRole: 'left',
    toRole: 'right',
    fromHoldMs: 300,
    verticalHeld: false,
    ...overrides,
  };
}

function rightToLeft(diffMs: number): CounterStrafingAssessmentRecord {
  return record({ diffMs, fromKey: 'D', toKey: 'A', fromRole: 'right', toRole: 'left' });
}

describe('percentileR7', () => {
  it('uses linear interpolation and rounds to 1 decimal', () => {
    expect(percentileR7([0, 10, 20, 30], 50)).toBe(15);
    expect(percentileR7([0, 10, 20, 30], 90)).toBe(27);
    expect(percentileR7([5], 90)).toBe(5);
  });

  it('returns null for empty input', () => {
    expect(percentileR7([], 50)).toBeNull();
  });
});

describe('aggregateHeMetrics cleaning', () => {
  it('filters vertical-held, short-hold, vertical-axis and unknown-direction records', () => {
    const metrics = aggregateHeMetrics([
      record({ diffMs: 10 }),
      record({ diffMs: 10, verticalHeld: true }),
      record({ diffMs: 10, fromHoldMs: 80 }),
      record({ diffMs: 10, axis: 'vertical', fromRole: 'forward', toRole: 'back' }),
      record({ diffMs: 10, fromRole: undefined, toRole: undefined, fromKey: 'X', toKey: 'Y' }),
    ], { perfectThresholdMs: 2 });

    expect(metrics.sampleCount).toBe(1);
    expect(metrics.filteredVerticalCount).toBe(1);
    expect(metrics.filteredShortHoldCount).toBe(1);
    expect(metrics.filteredNonHorizontalCount).toBe(1);
    expect(metrics.filteredUnknownDirectionCount).toBe(1);
  });

  it('keeps legacy records without the new optional fields', () => {
    const metrics = aggregateHeMetrics([
      record({ diffMs: -5, fromHoldMs: undefined, verticalHeld: undefined }),
    ], { perfectThresholdMs: 2 });
    expect(metrics.sampleCount).toBe(1);
    expect(metrics.filteredVerticalCount).toBe(0);
    expect(metrics.filteredShortHoldCount).toBe(0);
  });

  it('prefers roles over labels so remapped keys still classify', () => {
    const metrics = aggregateHeMetrics([
      record({ diffMs: 10, fromKey: 'J', toKey: 'K' }),
      rightToLeft(10),
    ], { perfectThresholdMs: 2, leftKeyLabel: 'A', rightKeyLabel: 'D' });
    expect(metrics.leftToRight.count).toBe(1);
    expect(metrics.rightToLeft.count).toBe(1);
  });

  it('falls back to key labels when roles are missing', () => {
    const metrics = aggregateHeMetrics([
      record({ diffMs: 10, fromRole: undefined, toRole: undefined, fromKey: 'J', toKey: 'K' }),
    ], { perfectThresholdMs: 2, leftKeyLabel: 'J', rightKeyLabel: 'K' });
    expect(metrics.leftToRight.count).toBe(1);
  });

  it('respects excludeVertical=false and minFromHoldMs=0', () => {
    const metrics = aggregateHeMetrics([
      record({ diffMs: 10, verticalHeld: true, fromHoldMs: 10 }),
    ], { perfectThresholdMs: 2, excludeVertical: false, minFromHoldMs: 0 });
    expect(metrics.sampleCount).toBe(1);
  });
});

describe('aggregateHeMetrics statistics', () => {
  it('splits overlap and gap by sign per direction', () => {
    const metrics = aggregateHeMetrics([
      record({ diffMs: -20 }),
      record({ diffMs: -10 }),
      record({ diffMs: 0 }),
      record({ diffMs: 10 }),
      record({ diffMs: 30 }),
      rightToLeft(-4),
    ], { perfectThresholdMs: 2 });

    expect(metrics.sampleCount).toBe(6);
    expect(metrics.leftToRight.count).toBe(5);
    expect(metrics.leftToRight.signedDiffP50Ms).toBe(0);
    expect(metrics.leftToRight.overlapCount).toBe(2);
    expect(metrics.leftToRight.overlapRate).toBe(40);
    expect(metrics.leftToRight.overlapP50Ms).toBe(15);
    expect(metrics.leftToRight.overlapP90Ms).toBe(19);
    expect(metrics.leftToRight.gapP50Ms).toBe(20);
    expect(metrics.leftToRight.gapP90Ms).toBe(28);
    expect(metrics.leftToRight.zeroCount).toBe(1);
    expect(metrics.rightToLeft.overlapP50Ms).toBe(4);
    expect(metrics.perfectStopRate).toBe(16.7);
    expect(metrics.lowSampleWarning).toBe(true);
  });

  it('flags SOCD only with enough samples and near-zero overlap', () => {
    const suspected = aggregateHeMetrics([
      ...Array.from({ length: 4 }, () => record({ diffMs: -1 })),
      ...Array.from({ length: 6 }, () => record({ diffMs: 20 })),
    ], { perfectThresholdMs: 2 });
    expect(suspected.socdSuspected).toBe(true);

    const tooFew = aggregateHeMetrics([
      ...Array.from({ length: 4 }, () => record({ diffMs: -1 })),
      ...Array.from({ length: 5 }, () => record({ diffMs: 20 })),
    ], { perfectThresholdMs: 2 });
    expect(tooFew.socdSuspected).toBe(false);

    const normalOverlap = aggregateHeMetrics([
      ...Array.from({ length: 5 }, () => record({ diffMs: -12 })),
      ...Array.from({ length: 5 }, () => record({ diffMs: 20 })),
    ], { perfectThresholdMs: 2 });
    expect(normalOverlap.socdSuspected).toBe(false);
  });
});

describe('computeRoundDiff', () => {
  const profile: KeyboardProfile = {
    ...DEFAULT_KEYBOARD_PROFILE,
    keyboardModel: 'Test HE',
    apMm: 0.4,
    rtUpMm: 0.2,
    rtDownMm: 0.2,
  };

  function snapshot(sessionId: string, diffMs: number, overrides: Partial<KeyboardProfile> = {}, threshold = 2) {
    return createTuningRoundSnapshot({
      sessionId,
      roundIndex: 1,
      profile: { ...profile, ...overrides },
      metrics: aggregateHeMetrics([record({ diffMs })], { perfectThresholdMs: threshold }),
      perfectThresholdMs: threshold,
      now: new Date('2026-12-31T10:00:00.000Z'),
    });
  }

  it('reports parameter and metric changes with percentages', () => {
    const diff = computeRoundDiff(
      snapshot('round-2', -18, { rtUpMm: 0.1 }),
      snapshot('round-1', -34),
    );
    expect(diff.isFirstRound).toBe(false);
    expect(diff.parameterChanges).toHaveLength(1);
    expect(diff.lines.join('\n')).toContain('RT 抬起: 0.2mm -> 0.1mm');
    expect(diff.lines.join('\n')).toContain('左 → 右重叠 P50: 34.0ms -> 18.0ms (-16.0ms, -47.1%)');
  });

  it('warns when the perfect threshold changed', () => {
    const diff = computeRoundDiff(snapshot('round-2', -18, {}, 5), snapshot('round-1', -34));
    expect(diff.perfectThresholdChanged).toBe(true);
    expect(diff.lines.join('\n')).toContain('完美急停率口径有变');
  });

  it('treats a missing or same-session previous snapshot as first round', () => {
    const current = snapshot('round-1', -18);
    expect(computeRoundDiff(current).isFirstRound).toBe(true);
    expect(computeRoundDiff(current, current).isFirstRound).toBe(true);
  });
});
