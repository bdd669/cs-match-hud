import { computed, ref } from 'vue';
import { describe, expect, it, vi } from 'vitest';
import type { HudModuleDefinition } from './hudModules';
import {
  createPendingHudDisplayModeSwitch,
  hideHudModuleDesktopOverlays,
  stopHudModulesForDisplayModeSwitch,
} from './hudDisplayModeSwitch';

function moduleDefinition(
  id: HudModuleDefinition['id'],
  listening: boolean,
  stop: HudModuleDefinition['controller']['stop'],
  busy = false,
): HudModuleDefinition {
  const listeningRef = ref(listening);
  return {
    id,
    titleKey: `hud.${id}`,
    categoryKey: 'category',
    descriptionKey: 'description',
    icon: {},
    iconClass: '',
    view: {},
    supportedHosts: ['desktopOverlay', 'gameBarWidget'],
    controller: {
      status: computed(() => listeningRef.value ? 'running' : 'idle'),
      listening: listeningRef,
      busy: ref(busy),
      error: ref(null),
      refresh: vi.fn(async () => undefined),
      start: vi.fn(async () => ({ ok: true as const })),
      stop,
      hideDesktopOverlays: vi.fn(async () => ({ ok: true as const })),
    },
  };
}

describe('HUD display mode switching', () => {
  it('only requests confirmation for running HUDs', () => {
    const running = moduleDefinition('counter-strafing', true, vi.fn(async () => ({ ok: true as const })));
    expect(createPendingHudDisplayModeSwitch('windowed', [running])).toEqual({
      mode: 'windowed',
      moduleIds: ['counter-strafing'],
    });
    expect(createPendingHudDisplayModeSwitch('windowed', [
      moduleDefinition('counter-strafing', false, vi.fn(async () => ({ ok: true as const }))),
    ])).toBeNull();
    expect(createPendingHudDisplayModeSwitch('windowed', [
      moduleDefinition('counter-strafing', false, vi.fn(async () => ({ ok: true as const })), true),
    ])?.moduleIds).toEqual(['counter-strafing']);
  });

  it('keeps module lifecycle operations independent on a shared collector', async () => {
    const firstStop = vi.fn(async () => ({ ok: true as const }));
    const secondStop = vi.fn(async () => ({ ok: true as const }));
    const hide = vi.fn(async () => ({ ok: true as const }));
    const first = moduleDefinition('counter-strafing', true, firstStop);
    const second = moduleDefinition('recoil-trace', true, secondStop);
    first.controller.hideDesktopOverlays = hide;
    second.controller.hideDesktopOverlays = hide;

    expect(createPendingHudDisplayModeSwitch('windowed', [first, second])?.moduleIds)
      .toEqual(['counter-strafing', 'recoil-trace']);
    await expect(stopHudModulesForDisplayModeSwitch(
      ['counter-strafing', 'recoil-trace'],
      [first, second],
    )).resolves.toEqual({ ok: true, failedModuleIds: [] });
    expect(firstStop).toHaveBeenCalledOnce();
    expect(secondStop).toHaveBeenCalledOnce();
    await expect(hideHudModuleDesktopOverlays([first, second]))
      .resolves.toEqual({ ok: true, failedModuleIds: [] });
    expect(hide).toHaveBeenCalledTimes(2);
  });

  it('reports rejected and unsuccessful stops without committing a mode', async () => {
    const failed = moduleDefinition(
      'counter-strafing',
      true,
      vi.fn(async () => ({ ok: false, error: 'denied' })),
    );
    await expect(stopHudModulesForDisplayModeSwitch(['counter-strafing'], [failed]))
      .resolves.toEqual({ ok: false, failedModuleIds: ['counter-strafing'] });
  });

  it('stops requested HUDs in order so collector teardown stays deterministic', async () => {
    let release!: () => void;
    const gate = new Promise<void>((resolve) => { release = resolve; });
    const stop = vi.fn(async () => {
      await gate;
      return { ok: true as const };
    });
    const running = moduleDefinition('counter-strafing', true, stop);
    const result = stopHudModulesForDisplayModeSwitch(['counter-strafing'], [running]);
    expect(stop).toHaveBeenCalledOnce();
    release();
    await expect(result).resolves.toEqual({ ok: true, failedModuleIds: [] });
  });

  it('hides every module desktop overlay without changing module state', async () => {
    const module = moduleDefinition(
      'counter-strafing',
      false,
      vi.fn(async () => ({ ok: true as const })),
    );

    await expect(hideHudModuleDesktopOverlays([module]))
      .resolves.toEqual({ ok: true, failedModuleIds: [] });
    expect(module.controller.hideDesktopOverlays).toHaveBeenCalledOnce();
    expect(module.controller.listening.value).toBe(false);
  });

  it('reports a desktop overlay that could not be hidden', async () => {
    const module = moduleDefinition(
      'counter-strafing',
      false,
      vi.fn(async () => ({ ok: true as const })),
    );
    module.controller.hideDesktopOverlays = vi.fn(async () => ({
      ok: false as const,
      error: 'hide failed',
    }));

    await expect(hideHudModuleDesktopOverlays([module]))
      .resolves.toEqual({ ok: false, failedModuleIds: ['counter-strafing'] });
  });
});
