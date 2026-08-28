import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type {
  AirStrafeSyncRecord,
  AirStrafeSyncSnapshot,
  RecoilTraceRecord,
  RecoilTraceSnapshot,
} from '@core/counter-strafing/types';

const native = vi.hoisted(() => ({
  getRecoil: vi.fn(),
  startRecoil: vi.fn(),
  stopRecoil: vi.fn(),
  clearRecoil: vi.fn(),
  recoilStatus: undefined as ((snapshot: RecoilTraceSnapshot) => void) | undefined,
  recoilLive: undefined as ((snapshot: RecoilTraceSnapshot) => void) | undefined,
  recoilRecord: undefined as ((record: RecoilTraceRecord) => void) | undefined,
  getAirSync: vi.fn(),
  startAirSync: vi.fn(),
  stopAirSync: vi.fn(),
  clearAirSync: vi.fn(),
  airSyncStatus: undefined as ((snapshot: AirStrafeSyncSnapshot) => void) | undefined,
  airSyncLive: undefined as ((snapshot: AirStrafeSyncSnapshot) => void) | undefined,
  airSyncRecord: undefined as ((record: AirStrafeSyncRecord) => void) | undefined,
}));

vi.mock('@core/counter-strafing/native', () => ({
  getRecoilTraceSnapshot: native.getRecoil,
  startRecoilTrace: native.startRecoil,
  stopRecoilTrace: native.stopRecoil,
  clearRecoilTraceRecords: native.clearRecoil,
  onRecoilTraceStatus: vi.fn(async (handler: (snapshot: RecoilTraceSnapshot) => void) => {
    native.recoilStatus = handler;
    return () => {};
  }),
  onRecoilTraceLive: vi.fn(async (handler: (snapshot: RecoilTraceSnapshot) => void) => {
    native.recoilLive = handler;
    return () => {};
  }),
  onRecoilTraceRecord: vi.fn(async (handler: (record: RecoilTraceRecord) => void) => {
    native.recoilRecord = handler;
    return () => {};
  }),
  getAirStrafeSyncSnapshot: native.getAirSync,
  startAirStrafeSync: native.startAirSync,
  stopAirStrafeSync: native.stopAirSync,
  clearAirStrafeSyncRecords: native.clearAirSync,
  onAirStrafeSyncStatus: vi.fn(async (handler: (snapshot: AirStrafeSyncSnapshot) => void) => {
    native.airSyncStatus = handler;
    return () => {};
  }),
  onAirStrafeSyncLive: vi.fn(async (handler: (snapshot: AirStrafeSyncSnapshot) => void) => {
    native.airSyncLive = handler;
    return () => {};
  }),
  onAirStrafeSyncRecord: vi.fn(async (handler: (record: AirStrafeSyncRecord) => void) => {
    native.airSyncRecord = handler;
    return () => {};
  }),
}));

function recoilRecord(timestampMs: number): RecoilTraceRecord {
  return {
    timestampMs,
    durationMs: 200,
    inputOnly: true,
    points: [{ t: 0, x: 0, y: 0 }, { t: 1, x: 4, y: 12 }],
    totalX: 4,
    totalY: 12,
  };
}

function recoilSnapshot(
  revision = 0,
  recentTraces: RecoilTraceRecord[] = [],
): RecoilTraceSnapshot {
  return {
    revision,
    listening: true,
    active: false,
    contextAllowed: true,
    inputOnly: true,
    sampleValid: true,
    droppedInputEvents: 0,
    countsPerPixel: 10,
    liveTrace: null,
    lastTrace: recentTraces.at(-1) ?? null,
    averageTrace: [],
    sessionSampleCount: recentTraces.length,
    horizontalDispersion: 0,
    verticalCompensation: 0,
    repeatability: 0,
    recentTraces,
  };
}

function airRecord(timestampMs: number): AirStrafeSyncRecord {
  return {
    modelVersion: 2,
    timestampMs,
    durationMs: 755,
    syncRate: 0.48,
    coordinationRate: 0.8,
    coverageRate: 0.6,
    opposedRate: 0.05,
    overlapRate: 0.02,
    deadAirRate: 0.1,
    validTurnMs: 453,
    matchedMs: 362.4,
    accelCount: 3,
    switchErrorMs: 8,
    switchOffsetMs: -3,
    switchSampleCount: 2,
    missedSwitchCount: 1,
    rated: true,
    invalidReason: null,
    inputOnly: true,
  };
}

function airSnapshot(
  revision = 0,
  recentRecords: AirStrafeSyncRecord[] = [],
): AirStrafeSyncSnapshot {
  return {
    modelVersion: 2,
    revision,
    listening: true,
    active: false,
    contextAllowed: true,
    inputOnly: true,
    currentSyncRate: 0,
    currentCoordinationRate: 0,
    currentCoverageRate: 0,
    currentAccelCount: 0,
    elapsedMs: 0,
    inferredWindowMs: 755,
    directionState: 'idle',
    lastRecord: recentRecords.at(-1) ?? null,
    sessionSyncRate: 0,
    sessionCoordinationRate: 0,
    sessionCoverageRate: 0,
    sessionAccelCount: 0,
    validJumpCount: recentRecords.length,
    droppedInputEvents: 0,
    recentRecords,
  };
}

beforeEach(() => {
  vi.resetModules();
  vi.clearAllMocks();
  native.recoilStatus = undefined;
  native.recoilLive = undefined;
  native.recoilRecord = undefined;
  native.airSyncStatus = undefined;
  native.airSyncLive = undefined;
  native.airSyncRecord = undefined;
  native.getRecoil.mockResolvedValue(recoilSnapshot());
  native.getAirSync.mockResolvedValue(airSnapshot());
});

afterEach(() => {
  vi.useRealTimers();
});

describe('independent input analysis sessions', () => {
  it('routes recoil events only to the recoil store and merges incremental records once', async () => {
    const recoilModule = await import('./useRecoilTraceSession');
    const airModule = await import('./useAirStrafeSyncSession');
    await Promise.all([
      recoilModule.recoilTraceSession.initialize(),
      airModule.airStrafeSyncSession.initialize(),
    ]);

    const first = recoilRecord(100);
    native.recoilStatus?.(recoilSnapshot(1, [first]));
    native.recoilLive?.({
      ...recoilSnapshot(2),
      active: true,
      liveTrace: recoilRecord(150),
    });

    expect(recoilModule.recoilTraceSnapshot.value.recentTraces).toEqual([first]);
    expect(airModule.airStrafeSyncSnapshot.value.revision).toBe(0);

    const second = recoilRecord(200);
    native.recoilRecord?.(second);
    native.recoilRecord?.(second);
    expect(recoilModule.recoilTraceSnapshot.value.recentTraces).toEqual([first, second]);
    expect(recoilModule.recoilTraceSnapshot.value.lastTrace).toEqual(second);
    expect(recoilModule.recoilTraceSnapshot.value.sessionSampleCount).toBe(2);
    expect(recoilModule.recoilTraceSnapshot.value.active).toBe(false);

    native.recoilStatus?.(recoilSnapshot(3));
    expect(recoilModule.recoilTraceSnapshot.value.recentTraces).toEqual([]);
  });

  it('routes air-sync events only to the air-sync store and preserves history on live updates', async () => {
    const recoilModule = await import('./useRecoilTraceSession');
    const airModule = await import('./useAirStrafeSyncSession');
    await Promise.all([
      recoilModule.recoilTraceSession.initialize(),
      airModule.airStrafeSyncSession.initialize(),
    ]);

    const first = airRecord(300);
    native.airSyncStatus?.(airSnapshot(1, [first]));
    native.airSyncLive?.({
      ...airSnapshot(2),
      active: true,
      currentSyncRate: 0.9,
      currentCoordinationRate: 0.95,
      currentCoverageRate: 0.7,
    });

    expect(airModule.airStrafeSyncSnapshot.value.recentRecords).toEqual([first]);
    expect(recoilModule.recoilTraceSnapshot.value.revision).toBe(0);

    const second = airRecord(400);
    native.airSyncRecord?.(second);
    native.airSyncRecord?.(second);
    expect(airModule.airStrafeSyncSnapshot.value.recentRecords).toEqual([first, second]);
    expect(airModule.airStrafeSyncSnapshot.value.lastRecord).toEqual(second);
    expect(airModule.airStrafeSyncSnapshot.value.currentSyncRate).toBe(second.syncRate);
    expect(airModule.airStrafeSyncSnapshot.value.currentCoordinationRate).toBe(second.coordinationRate);
    expect(airModule.airStrafeSyncSnapshot.value.currentCoverageRate).toBe(second.coverageRate);
    expect(airModule.airStrafeSyncSnapshot.value.currentAccelCount).toBe(second.accelCount);
    expect(airModule.airStrafeSyncSnapshot.value.sessionCoordinationRate).toBeCloseTo(0.8);
    expect(airModule.airStrafeSyncSnapshot.value.sessionSyncRate).toBeCloseTo(0.48);
    expect(airModule.airStrafeSyncSnapshot.value.validJumpCount).toBe(2);
    expect(airModule.airStrafeSyncSnapshot.value.active).toBe(false);

    native.airSyncStatus?.(airSnapshot(3));
    expect(airModule.airStrafeSyncSnapshot.value.recentRecords).toEqual([]);
  });
});

async function expectStopTimeout(promise: Promise<unknown>) {
  const assertion = expect(promise).rejects.toThrow('停止确认超时');
  await vi.advanceTimersByTimeAsync(3_000);
  await assertion;
}

describe('input analysis lifecycle timeouts', () => {
  it('clears busy after a stop timeout and does not fake a stopped state', async () => {
    const airModule = await import('./useAirStrafeSyncSession');
    await airModule.airStrafeSyncSession.initialize();
    native.airSyncStatus?.({ ...airSnapshot(5), listening: true });

    native.stopAirSync.mockImplementation(() => new Promise(() => {}));
    native.getAirSync.mockResolvedValue({ ...airSnapshot(6), listening: true });
    vi.useFakeTimers();

    const stopPromise = airModule.airStrafeSyncSession.stop();
    await expectStopTimeout(stopPromise);
    expect(airModule.airStrafeSyncSession.busy.value).toBe(false);
    expect(airModule.airStrafeSyncSnapshot.value.listening).toBe(true);
    expect(airModule.airStrafeSyncSession.error.value).toBe('停止确认超时');
  });

  it('ignores a late stop result after timeout and drops old revisions', async () => {
    const airModule = await import('./useAirStrafeSyncSession');
    await airModule.airStrafeSyncSession.initialize();
    native.airSyncStatus?.({ ...airSnapshot(8), listening: true });

    let resolveStop: ((snapshot: AirStrafeSyncSnapshot) => void) | undefined;
    native.stopAirSync.mockImplementation(
      () => new Promise<AirStrafeSyncSnapshot>((resolve) => {
        resolveStop = resolve;
      }),
    );
    native.getAirSync.mockResolvedValue({ ...airSnapshot(8), listening: true });
    vi.useFakeTimers();

    const stopPromise = airModule.airStrafeSyncSession.stop();
    await expectStopTimeout(stopPromise);

    resolveStop?.({ ...airSnapshot(99), listening: false });
    await Promise.resolve();
    expect(airModule.airStrafeSyncSnapshot.value.listening).toBe(true);
    expect(airModule.airStrafeSyncSnapshot.value.revision).toBe(8);

    native.airSyncStatus?.({ ...airSnapshot(2), listening: false });
    expect(airModule.airStrafeSyncSnapshot.value.revision).toBe(8);
    expect(airModule.airStrafeSyncSnapshot.value.listening).toBe(true);
  });

  it('rejects a duplicate stop while busy and allows retry after timeout', async () => {
    const airModule = await import('./useAirStrafeSyncSession');
    await airModule.airStrafeSyncSession.initialize();
    native.stopAirSync.mockImplementation(() => new Promise(() => {}));
    native.getAirSync.mockResolvedValue({ ...airSnapshot(4), listening: true });
    vi.useFakeTimers();

    const first = airModule.airStrafeSyncSession.stop();
    await expect(airModule.airStrafeSyncSession.stop()).rejects.toThrow(
      'Air-strafe sync is already processing another action.',
    );
    await expectStopTimeout(first);
    expect(airModule.airStrafeSyncSession.busy.value).toBe(false);

    native.stopAirSync.mockResolvedValue({ ...airSnapshot(9), listening: false });
    vi.useRealTimers();
    const retried = await airModule.airStrafeSyncSession.stop();
    expect(retried.listening).toBe(false);
    expect(airModule.airStrafeSyncSnapshot.value.revision).toBe(9);
  });

  it('clears recoil busy after a stop timeout without forging listening=false', async () => {
    const recoilModule = await import('./useRecoilTraceSession');
    await recoilModule.recoilTraceSession.initialize();
    native.recoilStatus?.({ ...recoilSnapshot(5), listening: true });
    native.stopRecoil.mockImplementation(() => new Promise(() => {}));
    native.getRecoil.mockResolvedValue({ ...recoilSnapshot(6), listening: true });
    vi.useFakeTimers();

    const stopPromise = recoilModule.recoilTraceSession.stop();
    await expectStopTimeout(stopPromise);
    expect(recoilModule.recoilTraceSession.busy.value).toBe(false);
    expect(recoilModule.recoilTraceSnapshot.value.listening).toBe(true);
  });
});
