import { computed, ref, watch } from 'vue';

export type GameDisplayMode = 'exclusiveFullscreen' | 'windowed';
export type HudHost = 'gameBarWidget' | 'desktopOverlay';

const STORAGE_KEY = 'csmhud-game-display-mode';
const LEGACY_STORAGE_KEY = 'csmhud-counter-strafing-display-mode';

type ReadStorage = Pick<Storage, 'getItem'>;
type WriteStorage = Pick<Storage, 'setItem'>;

export function readStoredGameDisplayMode(
  storage?: ReadStorage,
): GameDisplayMode | null {
  try {
    const target = storage ?? (typeof localStorage === 'undefined' ? null : localStorage);
    const current = target?.getItem(STORAGE_KEY);
    if (current === 'exclusiveFullscreen' || current === 'windowed') return current;

    const legacy = target?.getItem(LEGACY_STORAGE_KEY);
    if (legacy === 'widget') return 'exclusiveFullscreen';
    if (legacy === 'hud') return 'windowed';
  } catch {
    // Restricted WebViews can disable storage; the session can still continue.
  }
  return null;
}

export function persistGameDisplayMode(
  mode: GameDisplayMode,
  storage?: WriteStorage,
): void {
  try {
    const target = storage ?? (typeof localStorage === 'undefined' ? null : localStorage);
    target?.setItem(STORAGE_KEY, mode);
    target?.setItem(LEGACY_STORAGE_KEY, mode === 'exclusiveFullscreen' ? 'widget' : 'hud');
  } catch {
    // Keep the active session usable even if persistence is unavailable.
  }
}

const gameDisplayMode = ref<GameDisplayMode | null>(readStoredGameDisplayMode());
const displayModeDialogOpen = ref(false);

if (gameDisplayMode.value) {
  persistGameDisplayMode(gameDisplayMode.value);
}

watch(gameDisplayMode, (mode) => {
  if (mode) persistGameDisplayMode(mode);
}, { flush: 'sync' });

export function deriveHudHost(mode: GameDisplayMode | null): HudHost | null {
  if (mode === 'exclusiveFullscreen') return 'gameBarWidget';
  if (mode === 'windowed') return 'desktopOverlay';
  return null;
}

const hudHost = computed<HudHost | null>(() => deriveHudHost(gameDisplayMode.value));

export function useHudEnvironmentState() {
  function setGameDisplayMode(mode: GameDisplayMode) {
    gameDisplayMode.value = mode;
  }

  function requestDisplayModeDialog() {
    displayModeDialogOpen.value = true;
  }

  function closeDisplayModeDialog() {
    displayModeDialogOpen.value = false;
  }

  return {
    gameDisplayMode,
    hudHost,
    displayModeDialogOpen,
    setGameDisplayMode,
    requestDisplayModeDialog,
    closeDisplayModeDialog,
  };
}
