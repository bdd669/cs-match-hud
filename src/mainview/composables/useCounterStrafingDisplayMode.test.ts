import { describe, expect, it, vi } from 'vitest';
import {
  deriveHudHost,
  persistGameDisplayMode,
  readStoredGameDisplayMode,
} from './useHudEnvironmentState';

describe('global game display mode storage', () => {
  it.each(['exclusiveFullscreen', 'windowed'] as const)('keeps the current %s selection', (mode) => {
    const getItem = vi.fn((key: string) => key === 'csmhud-game-display-mode' ? mode : null);

    expect(readStoredGameDisplayMode({ getItem })).toBe(mode);
    expect(getItem).toHaveBeenCalledWith('csmhud-game-display-mode');
  });

  it.each([
    ['widget', 'exclusiveFullscreen'],
    ['hud', 'windowed'],
  ] as const)('migrates legacy %s to %s', (legacy, expected) => {
    const getItem = vi.fn((key: string) =>
      key === 'csmhud-counter-strafing-display-mode' ? legacy : null,
    );

    expect(readStoredGameDisplayMode({ getItem })).toBe(expected);
  });

  it('requires a choice when no supported value is stored', () => {
    expect(readStoredGameDisplayMode({ getItem: () => null })).toBeNull();
    expect(readStoredGameDisplayMode({ getItem: () => 'legacy' })).toBeNull();
  });

  it('falls back safely when storage is unavailable', () => {
    expect(
      readStoredGameDisplayMode({
        getItem: () => {
          throw new Error('blocked');
        },
      }),
    ).toBeNull();
  });

  it('writes both the global key and the legacy rollback key', () => {
    const setItem = vi.fn();
    persistGameDisplayMode('exclusiveFullscreen', { setItem });

    expect(setItem).toHaveBeenCalledWith('csmhud-game-display-mode', 'exclusiveFullscreen');
    expect(setItem).toHaveBeenCalledWith('csmhud-counter-strafing-display-mode', 'widget');
  });

  it('derives one HUD host from the global mode', () => {
    expect(deriveHudHost('exclusiveFullscreen')).toBe('gameBarWidget');
    expect(deriveHudHost('windowed')).toBe('desktopOverlay');
    expect(deriveHudHost(null)).toBeNull();
  });
});
