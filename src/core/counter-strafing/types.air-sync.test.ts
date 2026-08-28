import { describe, expect, it } from 'vitest';
import {
  airCurrentCoordinationRate,
  airRecordCoordinationRate,
  airSessionCoordinationRate,
  type AirStrafeSyncRecord,
  type AirStrafeSyncSnapshot,
} from './types';

function record(overrides: Partial<AirStrafeSyncRecord> = {}): AirStrafeSyncRecord {
  return {
    timestampMs: 1,
    durationMs: 755,
    syncRate: 0.4,
    coverageRate: 0.5,
    validTurnMs: 377.5,
    matchedMs: 302,
    accelCount: 2,
    switchErrorMs: 8,
    rated: true,
    inputOnly: true,
    ...overrides,
  };
}

function snapshot(overrides: Partial<AirStrafeSyncSnapshot> = {}): AirStrafeSyncSnapshot {
  return {
    revision: 1,
    listening: true,
    active: true,
    inputOnly: true,
    currentSyncRate: 0.4,
    currentCoverageRate: 0.5,
    currentAccelCount: 2,
    elapsedMs: 300,
    inferredWindowMs: 755,
    directionState: 'leftMatched',
    lastRecord: null,
    sessionSyncRate: 0.3,
    sessionCoverageRate: 0.5,
    sessionAccelCount: 4,
    validJumpCount: 2,
    droppedInputEvents: 0,
    recentRecords: [],
    ...overrides,
  };
}

describe('air sync v1/v2 coordination compatibility', () => {
  it('derives coordination from v1 effective rate and coverage', () => {
    expect(airRecordCoordinationRate(record())).toBeCloseTo(0.8);
    expect(airCurrentCoordinationRate(snapshot())).toBeCloseTo(0.8);
    expect(airSessionCoordinationRate(snapshot())).toBeCloseTo(0.6);
  });

  it('uses direct v2 coordination fields', () => {
    const v2 = snapshot({
      modelVersion: 2,
      currentCoordinationRate: 0.73,
      sessionCoordinationRate: 0.81,
    });
    expect(airCurrentCoordinationRate(v2)).toBeCloseTo(0.73);
    expect(airSessionCoordinationRate(v2)).toBeCloseTo(0.81);
    expect(airRecordCoordinationRate(record({ modelVersion: 2, coordinationRate: 0.77 })))
      .toBeCloseTo(0.77);
  });

  it('returns an unrated state when coverage is zero', () => {
    expect(airCurrentCoordinationRate(snapshot({ currentCoverageRate: 0 }))).toBeNull();
    expect(airSessionCoordinationRate(snapshot({ sessionCoverageRate: 0 }))).toBeNull();
    expect(airRecordCoordinationRate(record({ coverageRate: 0 }))).toBeNull();
  });

  it('clamps malformed legacy ratios to a valid rate', () => {
    expect(airCurrentCoordinationRate(snapshot({ currentSyncRate: 0.8, currentCoverageRate: 0.2 })))
      .toBe(1);
  });
});
