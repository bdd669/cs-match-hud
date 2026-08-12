import type { GameDisplayMode } from '../composables/useHudEnvironmentState';
import type { HudModuleDefinition, HudModuleId } from './hudModules';

export interface HudDisplayModeSwitchResult {
  ok: boolean;
  failedModuleIds: HudModuleId[];
}

export interface PendingHudDisplayModeSwitch {
  mode: GameDisplayMode;
  moduleIds: HudModuleId[];
}

export function createPendingHudDisplayModeSwitch(
  mode: GameDisplayMode,
  modules: readonly HudModuleDefinition[],
): PendingHudDisplayModeSwitch | null {
  const moduleIds = modules
    .filter((module) => module.controller.listening.value || module.controller.busy.value)
    .map((module) => module.id);
  return moduleIds.length ? { mode, moduleIds } : null;
}

export async function stopHudModulesForDisplayModeSwitch(
  moduleIds: readonly HudModuleId[],
  modules: readonly HudModuleDefinition[],
): Promise<HudDisplayModeSwitchResult> {
  const targets = moduleIds
    .map((id) => modules.find((module) => module.id === id))
    .filter((module): module is HudModuleDefinition => Boolean(module));

  const results = await Promise.allSettled(
    targets.map((module) => module.controller.stop()),
  );
  const failedModuleIds = results.flatMap((result, index) => {
    if (result.status === 'rejected' || !result.value.ok) {
      return [targets[index]!.id];
    }
    return [];
  });

  return {
    ok: failedModuleIds.length === 0,
    failedModuleIds,
  };
}

export async function hideHudModuleDesktopOverlays(
  modules: readonly HudModuleDefinition[],
): Promise<HudDisplayModeSwitchResult> {
  const results = await Promise.allSettled(
    modules.map((module) => module.controller.hideDesktopOverlays()),
  );
  const failedModuleIds = results.flatMap((result, index) => {
    if (result.status === 'rejected' || !result.value.ok) {
      return [modules[index]!.id];
    }
    return [];
  });

  return {
    ok: failedModuleIds.length === 0,
    failedModuleIds,
  };
}
