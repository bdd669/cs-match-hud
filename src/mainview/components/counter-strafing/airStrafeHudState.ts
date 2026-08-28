import type { AirStrafeDirectionState } from '@core/counter-strafing/types';

export type StrafeKeyTone = 'idle' | 'matched' | 'opposed' | 'conflict';
export type MouseTurnSide = 'none' | 'left' | 'right';
export type SyncQuality = 'idle' | 'poor' | 'ok' | 'good' | 'perfect';
export type AirFillTone = 'idle' | 'matched' | 'desync' | 'neutral';

export function strafeHudTones(state: AirStrafeDirectionState): {
  a: StrafeKeyTone;
  d: StrafeKeyTone;
  mouse: MouseTurnSide;
} {
  switch (state) {
    case 'leftMatched':
      return { a: 'matched', d: 'idle', mouse: 'left' };
    case 'rightMatched':
      return { a: 'idle', d: 'matched', mouse: 'right' };
    case 'leftOpposed':
      return { a: 'idle', d: 'opposed', mouse: 'left' };
    case 'rightOpposed':
      return { a: 'opposed', d: 'idle', mouse: 'right' };
    case 'bothKeys':
      return { a: 'conflict', d: 'conflict', mouse: 'none' };
    default:
      return { a: 'idle', d: 'idle', mouse: 'none' };
  }
}

export function syncQuality(rated: boolean, rate: number): SyncQuality {
  if (!rated) return 'idle';
  const pct = rate * 100;
  if (pct >= 90) return 'perfect';
  if (pct >= 80) return 'good';
  if (pct >= 60) return 'ok';
  return 'poor';
}

export function airProgress(
  active: boolean,
  elapsedMs: number,
  windowMs: number,
  hasLastRecord: boolean,
): number {
  if (active) return Math.min(1, Math.max(0, elapsedMs / Math.max(1, windowMs)));
  return hasLastRecord ? 1 : 0;
}

export function airFillTone(
  state: AirStrafeDirectionState,
  active: boolean,
  quality: SyncQuality,
): AirFillTone {
  if (!active) {
    if (quality === 'poor') return 'desync';
    if (quality === 'ok' || quality === 'good' || quality === 'perfect') return 'matched';
    return 'idle';
  }
  if (state === 'leftMatched' || state === 'rightMatched') return 'matched';
  if (state === 'leftOpposed' || state === 'rightOpposed' || state === 'bothKeys') return 'desync';
  return 'neutral';
}
