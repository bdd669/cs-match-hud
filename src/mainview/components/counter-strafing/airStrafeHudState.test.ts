import { describe, expect, it } from 'vitest';
import {
  airFillTone,
  airProgress,
  strafeHudTones,
  syncQuality,
} from './airStrafeHudState';

describe('air strafe HUD state', () => {
  it('lights A when a left turn matches, and D when a right turn matches', () => {
    expect(strafeHudTones('leftMatched')).toEqual({ a: 'matched', d: 'idle', mouse: 'left' });
    expect(strafeHudTones('rightMatched')).toEqual({ a: 'idle', d: 'matched', mouse: 'right' });
  });

  it('marks the held key as opposed on a late switch', () => {
    expect(strafeHudTones('leftOpposed')).toEqual({ a: 'idle', d: 'opposed', mouse: 'left' });
    expect(strafeHudTones('rightOpposed')).toEqual({ a: 'opposed', d: 'idle', mouse: 'right' });
  });

  it('flags A+D as a conflict', () => {
    expect(strafeHudTones('bothKeys')).toEqual({ a: 'conflict', d: 'conflict', mouse: 'none' });
  });

  it('uses coordination quality bands', () => {
    expect(syncQuality(false, 0.99)).toBe('idle');
    expect(syncQuality(true, 0.91)).toBe('perfect');
    expect(syncQuality(true, 0.84)).toBe('good');
    expect(syncQuality(true, 0.66)).toBe('ok');
    expect(syncQuality(true, 0.4)).toBe('poor');
  });

  it('fills the air window during a jump and holds full after landing', () => {
    expect(airProgress(true, 377.5, 755, false)).toBeCloseTo(0.5);
    expect(airProgress(false, 0, 755, true)).toBe(1);
    expect(airProgress(false, 0, 755, false)).toBe(0);
  });

  it('colors the air rail by live match, then by last jump quality', () => {
    expect(airFillTone('leftMatched', true, 'idle')).toBe('matched');
    expect(airFillTone('leftOpposed', true, 'idle')).toBe('desync');
    expect(airFillTone('noKey', true, 'idle')).toBe('neutral');
    expect(airFillTone('idle', false, 'perfect')).toBe('matched');
    expect(airFillTone('idle', false, 'poor')).toBe('desync');
  });
});
