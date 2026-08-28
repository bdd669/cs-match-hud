export const HUD_STAT_TEXT_SCALE_MIN = 0.6;
export const HUD_STAT_TEXT_SCALE_MAX = 1.6;
export const HUD_LINE_STROKE_WIDTH_MIN = 0.5;
export const HUD_LINE_STROKE_WIDTH_MAX = 4;
export const HUD_CHART_OPACITY_MIN = 0.15;
export const HUD_CHART_OPACITY_MAX = 1;

export type HudContentMode = 'all' | 'chartOnly' | 'textOnly';

export const HUD_CONTENT_MODES: HudContentMode[] = ['all', 'chartOnly', 'textOnly'];

export function clampHudContentMode(mode: unknown): HudContentMode {
  if (mode === 'chartOnly' || mode === 'textOnly') return mode;
  return 'all';
}

export function showHudTextContent(mode: HudContentMode): boolean {
  return mode !== 'chartOnly';
}

export function showHudChartContent(mode: HudContentMode): boolean {
  return mode !== 'textOnly';
}

export const HUD_STAT_LABEL_MIN_PX = 7;
export const HUD_STAT_LABEL_MAX_PX = 14;
export const HUD_STAT_VALUE_MIN_PX = 8;
export const HUD_STAT_VALUE_MAX_PX = 16;

export const HUD_STAT_LABEL_BASE_PX = 9;
export const HUD_STAT_VALUE_BASE_PX = 10;

export interface HudStatFontSizes {
  labelPx: number;
  valuePx: number;
}

function clamp(value: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, value));
}

export function clampHudStatTextScale(scale: number): number {
  return clamp(scale, HUD_STAT_TEXT_SCALE_MIN, HUD_STAT_TEXT_SCALE_MAX);
}

export function clampHudLineStrokeWidth(width: number): number {
  return clamp(width, HUD_LINE_STROKE_WIDTH_MIN, HUD_LINE_STROKE_WIDTH_MAX);
}

export function clampHudChartOpacity(opacity: number): number {
  return clamp(opacity, HUD_CHART_OPACITY_MIN, HUD_CHART_OPACITY_MAX);
}

export const RECOIL_TRACE_STROKE_WIDTH_MIN = 0.5;
export const RECOIL_TRACE_STROKE_WIDTH_MAX = 6;
export const DEFAULT_RECOIL_TRACE_STROKE_WIDTH = 3.5;
export const DEFAULT_RECOIL_TRACE_STROKE_COLOR = '#4ADE80';

export function clampRecoilTraceStrokeWidth(width: number): number {
  if (!Number.isFinite(width)) return DEFAULT_RECOIL_TRACE_STROKE_WIDTH;
  return clamp(width, RECOIL_TRACE_STROKE_WIDTH_MIN, RECOIL_TRACE_STROKE_WIDTH_MAX);
}

export function clampRecoilTraceStrokeColor(value: string | null | undefined): string {
  const raw = (value ?? '').trim();
  const hex = raw.startsWith('#') ? raw.slice(1) : raw;
  if (/^[0-9a-fA-F]{3}$/.test(hex)) {
    return `#${hex[0]}${hex[0]}${hex[1]}${hex[1]}${hex[2]}${hex[2]}`.toUpperCase();
  }
  if (/^[0-9a-fA-F]{6}$/.test(hex)) {
    return `#${hex.toUpperCase()}`;
  }
  return DEFAULT_RECOIL_TRACE_STROKE_COLOR;
}

export const DEFAULT_HUD_BACKGROUND_COLOR = '#00000000';

export function clampHudBackgroundColor(value: string | null | undefined): string {
  const raw = (value ?? '').trim();
  const hex = raw.startsWith('#') ? raw.slice(1) : raw;
  if (!/^[0-9a-fA-F]+$/.test(hex)) return DEFAULT_HUD_BACKGROUND_COLOR;
  if (hex.length === 3) {
    return `#${hex[0]}${hex[0]}${hex[1]}${hex[1]}${hex[2]}${hex[2]}FF`.toUpperCase();
  }
  if (hex.length === 4) {
    return `#${hex[0]}${hex[0]}${hex[1]}${hex[1]}${hex[2]}${hex[2]}${hex[3]}${hex[3]}`.toUpperCase();
  }
  if (hex.length === 6) {
    return `#${hex.toUpperCase()}FF`;
  }
  if (hex.length === 8) {
    return `#${hex.toUpperCase()}`;
  }
  return DEFAULT_HUD_BACKGROUND_COLOR;
}

export function hudBackgroundRgbHex(value: string | null | undefined): string {
  return clampHudBackgroundColor(value).slice(0, 7);
}

export function hudBackgroundAlpha(value: string | null | undefined): number {
  return parseInt(clampHudBackgroundColor(value).slice(7, 9), 16) / 255;
}

export function composeHudBackgroundColor(
  rgbHex: string | null | undefined,
  alpha01: number,
): string {
  const rgb = hudBackgroundRgbHex(rgbHex);
  const alpha = Number.isFinite(alpha01) ? Math.min(1, Math.max(0, alpha01)) : 0;
  const byte = Math.round(alpha * 255)
    .toString(16)
    .padStart(2, '0')
    .toUpperCase();
  return `${rgb}${byte}`;
}

/** 由用户偏好系数计算固定字号（不随窗口尺寸变化） */
export function computeHudStatFontSizes(userScale = 1): HudStatFontSizes {
  const scale = clampHudStatTextScale(userScale);
  return {
    labelPx: clamp(Math.round(HUD_STAT_LABEL_BASE_PX * scale), HUD_STAT_LABEL_MIN_PX, HUD_STAT_LABEL_MAX_PX),
    valuePx: clamp(Math.round(HUD_STAT_VALUE_BASE_PX * scale), HUD_STAT_VALUE_MIN_PX, HUD_STAT_VALUE_MAX_PX),
  };
}
