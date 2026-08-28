import { describe, expect, it } from 'vitest';
import {
  HUD_MODULES,
  resolveHudModulePreviewMode,
  resolveHudModuleStatus,
} from './hudModules';

describe('resolveHudModuleStatus', () => {
  it('registers a workbench preview for the counter-strafing HUD', () => {
    expect(HUD_MODULES[0]?.preview).toBeDefined();
    expect(HUD_MODULES[0]?.data).toBeDefined();
    expect(HUD_MODULES[0]?.supportedHosts).toEqual(['desktopOverlay', 'gameBarWidget']);
    expect(HUD_MODULES[0]?.data?.metrics.value.length).toBeGreaterThan(0);
  });

  it('registers recoil trace and air sync as top-level workbench modules', () => {
    expect(HUD_MODULES.map((module) => module.id)).toEqual([
      'counter-strafing',
      'recoil-trace',
      'air-strafe-sync',
    ]);
    expect(HUD_MODULES.every((module) => module.preview)).toBe(true);
    expect(new Set(HUD_MODULES.map((module) => module.controller)).size).toBe(3);
    expect(new Set(HUD_MODULES.map((module) => module.view)).size).toBe(3);
    expect(new Set(HUD_MODULES.map((module) => module.iconClass)).size).toBe(3);
    expect(HUD_MODULES.every((module) => module.data)).toBe(true);
  });

  it('requires display setup before the first start', () => {
    expect(resolveHudModuleStatus({ listening: false, busy: false, error: null, hasDisplayMode: false }))
      .toBe('needsSetup');
  });

  it('reports start and stop transitions without sharing state across modules', () => {
    expect(resolveHudModuleStatus({ listening: false, busy: true, error: null, hasDisplayMode: true }))
      .toBe('starting');
    expect(resolveHudModuleStatus({ listening: true, busy: true, error: null, hasDisplayMode: true }))
      .toBe('stopping');
    expect(resolveHudModuleStatus({
      listening: true,
      busy: true,
      operation: 'starting',
      error: null,
      hasDisplayMode: true,
    })).toBe('starting');
  });

  it('prioritizes runtime errors once an action settles', () => {
    expect(resolveHudModuleStatus({ listening: false, busy: false, error: 'denied', hasDisplayMode: true }))
      .toBe('error');
  });
});

describe('resolveHudModulePreviewMode', () => {
  it.each([
    [{ listening: false, busy: false, hasData: false }, 'demo'],
    [{ listening: false, busy: true, hasData: false }, 'starting'],
    [{ listening: true, busy: false, hasData: false }, 'waiting'],
    [{ listening: true, busy: false, hasData: true }, 'live'],
    [{ listening: true, busy: true, hasData: true }, 'stopping'],
    [{ listening: false, busy: false, hasData: true }, 'result'],
  ] as const)('resolves %o as %s', (input, expected) => {
    expect(resolveHudModulePreviewMode(input)).toBe(expected);
  });

  it('keeps the action intent while the returned snapshot is being committed', () => {
    expect(resolveHudModulePreviewMode({
      listening: true,
      busy: true,
      operation: 'starting',
      hasData: false,
    })).toBe('starting');
  });
});
