export const GAMEBAR_DESIGN_WIDTH = 360;
export const GAMEBAR_DESIGN_HEIGHT = 236;
export const GAMEBAR_MODULE_MIN_WIDTH = 120;
export const GAMEBAR_MODULE_MIN_HEIGHT = 64;

export interface GameBarRect {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface GameBarUvPlacement {
  u: number;
  v: number;
  width: number;
  height: number;
}

export function clamp01(value: number): number {
  if (!Number.isFinite(value)) return 0;
  return Math.min(1, Math.max(0, value));
}

export function uniformScale(
  viewWidth: number,
  viewHeight: number,
  designWidth = GAMEBAR_DESIGN_WIDTH,
  designHeight = GAMEBAR_DESIGN_HEIGHT,
): number {
  const width = Math.max(1, viewWidth);
  const height = Math.max(1, viewHeight);
  return Math.min(width / designWidth, height / designHeight);
}

export function letterboxOrigin(
  viewWidth: number,
  viewHeight: number,
  scale: number,
  designWidth = GAMEBAR_DESIGN_WIDTH,
  designHeight = GAMEBAR_DESIGN_HEIGHT,
): { x: number; y: number } {
  return {
    x: (Math.max(1, viewWidth) - designWidth * scale) / 2,
    y: (Math.max(1, viewHeight) - designHeight * scale) / 2,
  };
}

export function uvToRect(
  placement: GameBarUvPlacement,
  canvasWidth = GAMEBAR_DESIGN_WIDTH,
  canvasHeight = GAMEBAR_DESIGN_HEIGHT,
): GameBarRect {
  const width = Math.min(canvasWidth, Math.max(1, placement.width));
  const height = Math.min(canvasHeight, Math.max(1, placement.height));
  const maxX = Math.max(0, canvasWidth - width);
  const maxY = Math.max(0, canvasHeight - height);
  return {
    x: clamp01(placement.u) * maxX,
    y: clamp01(placement.v) * maxY,
    width,
    height,
  };
}

export function rectToUv(
  rect: GameBarRect,
  canvasWidth = GAMEBAR_DESIGN_WIDTH,
  canvasHeight = GAMEBAR_DESIGN_HEIGHT,
): GameBarUvPlacement {
  const width = Math.min(canvasWidth, Math.max(GAMEBAR_MODULE_MIN_WIDTH, rect.width));
  const height = Math.min(canvasHeight, Math.max(GAMEBAR_MODULE_MIN_HEIGHT, rect.height));
  const maxX = Math.max(0, canvasWidth - width);
  const maxY = Math.max(0, canvasHeight - height);
  const x = Math.min(maxX, Math.max(0, rect.x));
  const y = Math.min(maxY, Math.max(0, rect.y));
  return {
    u: maxX > 0 ? x / maxX : 0,
    v: maxY > 0 ? y / maxY : 0,
    width,
    height,
  };
}

export function migrateRectToFixedCanvas(
  rect: GameBarRect,
  sourceWidth: number,
  sourceHeight: number,
  targetWidth = GAMEBAR_DESIGN_WIDTH,
  targetHeight = GAMEBAR_DESIGN_HEIGHT,
): GameBarRect {
  const oldWidth = Math.max(1, sourceWidth);
  const oldHeight = Math.max(1, sourceHeight);
  const scale = uniformScale(targetWidth, targetHeight, oldWidth, oldHeight);
  const origin = letterboxOrigin(targetWidth, targetHeight, scale, oldWidth, oldHeight);
  const width = Math.min(targetWidth, Math.max(GAMEBAR_MODULE_MIN_WIDTH, rect.width * scale));
  const height = Math.min(targetHeight, Math.max(GAMEBAR_MODULE_MIN_HEIGHT, rect.height * scale));
  return {
    x: Math.min(targetWidth - width, Math.max(0, origin.x + rect.x * scale)),
    y: Math.min(targetHeight - height, Math.max(0, origin.y + rect.y * scale)),
    width,
    height,
  };
}

export function rectsOverlap(left: GameBarRect, right: GameBarRect): boolean {
  return left.x < right.x + right.width
    && left.x + left.width > right.x
    && left.y < right.y + right.height
    && left.y + left.height > right.y;
}

export function anyRectsOverlap(rects: GameBarRect[]): boolean {
  return rects.some((left, index) => rects.slice(index + 1).some((right) => rectsOverlap(left, right)));
}
