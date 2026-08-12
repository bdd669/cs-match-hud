import type {
  GameBarWidgetConnectionStatus,
  GameBarWidgetStatus,
} from '@core/gamebar-widget/types';
import { describe, expect, it } from 'vitest';
import {
  hasHudPreflightSnapshot,
  resolveHudEnvironmentIslandState,
  shouldApplyHudPreflightResult,
} from './useHudEnvironment';

const trust: GameBarWidgetStatus['trust'] = {
  publisher: 'CN=CSMatchHudDev',
  signatureThumbprint: 'test',
  signatureKind: 'test',
  trustedPeople: true,
  msixStatus: 'Valid',
  catalogStatus: 'Valid',
  smartAppControlState: 'off',
  wdacState: 'off',
  recentCodeIntegrityEvent: null,
  runtimeState: 'installedUnverified',
  runtimeVerified: false,
};

const readyStatus: GameBarWidgetStatus = {
  installed: true,
  installedVersion: '1.0.0',
  packageFamilyName: 'test',
  loopbackConfigured: true,
  loopbackState: 'configured',
  loopbackError: null,
  displayName: 'Widget',
  gameBarInstalled: true,
  gameBarOpenShortcut: 'Win+G',
  gameBarOpenShortcutFromRegistry: true,
  trust,
};

const connection: GameBarWidgetConnectionStatus = {
  state: 'listening',
  port: 32123,
  retryAttempt: 0,
  issueCode: null,
  lastError: null,
  lastConnectedAt: null,
  occupiedPorts: [],
  blockingProcesses: [],
  discoveryWarning: null,
};

function resolve(overrides: Partial<Parameters<typeof resolveHudEnvironmentIslandState>[0]> = {}) {
  return resolveHudEnvironmentIslandState({
    fullscreen: true,
    checking: false,
    checkFailed: false,
    showReady: false,
    status: readyStatus,
    connection,
    phase: 'idle',
    progress: null,
    busy: false,
    connectionRepairing: false,
    recording: false,
    installIssueCode: null,
    ...overrides,
  });
}

describe('resolveHudEnvironmentIslandState', () => {
  it('stays hidden outside exclusive fullscreen mode', () => {
    expect(resolve({ fullscreen: false, busy: true })).toBeNull();
  });

  it('gives installation progress priority over checks and failures', () => {
    expect(resolve({
      busy: true,
      phase: 'downloading',
      checking: true,
      checkFailed: true,
      progress: { phase: 'downloading', downloadedBytes: 62, totalBytes: 100, percent: 62, message: null },
    })).toEqual({ kind: 'installing', progressPercent: 62, actionable: false });
  });

  it('distinguishes missing installation, repair, and unknown states', () => {
    expect(resolve({ status: { ...readyStatus, installed: false } })?.kind).toBe('installRequired');
    expect(resolve({ status: { ...readyStatus, trust: { ...trust, trustedPeople: false } } })?.kind)
      .toBe('repairRequired');
    expect(resolve({ status: null, checkFailed: true })?.kind).toBe('unknown');
  });

  it('keeps persistent setup actions visible while a refresh runs', () => {
    expect(resolve({ status: { ...readyStatus, installed: false }, checking: true })?.kind)
      .toBe('installRequired');
    expect(resolve({ status: { ...readyStatus, trust: { ...trust, trustedPeople: false } }, checking: true })?.kind)
      .toBe('repairRequired');
    expect(resolve({ status: null, checking: true })?.kind).toBe('checking');
  });

  it('shows ready only for the brief confirmation window', () => {
    expect(resolve({ showReady: true })?.kind).toBe('ready');
    expect(resolve()).toBeNull();
  });
});

describe('hasHudPreflightSnapshot', () => {
  it('reuses a complete session snapshot when switching back to fullscreen', () => {
    expect(hasHudPreflightSnapshot(readyStatus, connection)).toBe(true);
  });

  it('requires the first check when either result is still missing', () => {
    expect(hasHudPreflightSnapshot(null, connection)).toBe(false);
    expect(hasHudPreflightSnapshot(readyStatus, null)).toBe(false);
  });
});

describe('shouldApplyHudPreflightResult', () => {
  it('accepts only the latest fullscreen request', () => {
    expect(shouldApplyHudPreflightResult(4, 4, 'exclusiveFullscreen')).toBe(true);
    expect(shouldApplyHudPreflightResult(3, 4, 'exclusiveFullscreen')).toBe(false);
    expect(shouldApplyHudPreflightResult(4, 4, 'windowed')).toBe(false);
    expect(shouldApplyHudPreflightResult(4, 4, null)).toBe(false);
  });
});
