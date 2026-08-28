import { describe, expect, it } from 'vitest';
import {
  clampHudBackgroundColor,
  composeHudBackgroundColor,
  DEFAULT_HUD_BACKGROUND_COLOR,
  hudBackgroundAlpha,
  hudBackgroundRgbHex,
} from './hudDisplay';

describe('hud background color', () => {
  it('默认与非法值回落到全透明', () => {
    expect(clampHudBackgroundColor(undefined)).toBe(DEFAULT_HUD_BACKGROUND_COLOR);
    expect(clampHudBackgroundColor('')).toBe('#00000000');
    expect(clampHudBackgroundColor('not-a-color')).toBe('#00000000');
    expect(clampHudBackgroundColor('#12')).toBe('#00000000');
  });

  it('6 位 HEX 补不透明通道', () => {
    expect(clampHudBackgroundColor('#7dd3fc')).toBe('#7DD3FCFF');
    expect(clampHudBackgroundColor('abc')).toBe('#AABBCCFF');
  });

  it('保留合法 8 位 HEX', () => {
    expect(clampHudBackgroundColor('#00000000')).toBe('#00000000');
    expect(clampHudBackgroundColor('#02061780')).toBe('#02061780');
  });

  it('展开 3 位与 4 位 HEX', () => {
    expect(clampHudBackgroundColor('#abc')).toBe('#AABBCCFF');
    expect(clampHudBackgroundColor('#80f8')).toBe('#8800FF88');
  });

  it('选 RGB 时保留当前 Alpha', () => {
    expect(hudBackgroundRgbHex('#02061780')).toBe('#020617');
    expect(hudBackgroundAlpha('#02061780')).toBeCloseTo(0x80 / 255);
    expect(composeHudBackgroundColor('#7dd3fc', 0.5)).toBe('#7DD3FC80');
  });
});
