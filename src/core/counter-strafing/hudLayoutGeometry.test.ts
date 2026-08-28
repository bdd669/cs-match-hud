import { describe, expect, it } from 'vitest';
import {
  GAMEBAR_DESIGN_HEIGHT,
  GAMEBAR_DESIGN_WIDTH,
  anyRectsOverlap,
  letterboxOrigin,
  migrateRectToFixedCanvas,
  rectToUv,
  uniformScale,
  uvToRect,
} from './hudLayoutGeometry';

const defaultModules = [
  { u: 0, v: 0, width: GAMEBAR_DESIGN_WIDTH, height: 108 },
  { u: 0, v: 108 / (GAMEBAR_DESIGN_HEIGHT - 64), width: GAMEBAR_DESIGN_WIDTH, height: 64 },
  { u: 0, v: 1, width: GAMEBAR_DESIGN_WIDTH, height: 64 },
];

describe('hudLayoutGeometry', () => {
  it('容器或运行时尺寸变化不改写固定画布矩形', () => {
    const placement = { u: 0.25, v: 0.4, width: 180, height: 80 };
    const baseline = uvToRect(placement);
    for (const [viewWidth, viewHeight] of [[360, 236], [720, 472], [1280, 236], [220, 400]] as const) {
      const scale = uniformScale(viewWidth, viewHeight);
      const origin = letterboxOrigin(viewWidth, viewHeight, scale);
      expect(uvToRect(placement)).toEqual(baseline);
      expect(origin.x + GAMEBAR_DESIGN_WIDTH * scale).toBeLessThanOrEqual(viewWidth + 1e-9);
      expect(origin.y + GAMEBAR_DESIGN_HEIGHT * scale).toBeLessThanOrEqual(viewHeight + 1e-9);
    }
  });

  it('任意宽高下 Uniform 变换与 Viewbox 一致', () => {
    const cases = [
      [360, 236, 1],
      [720, 472, 2],
      [720, 236, 1],
      [180, 236, 0.5],
      [1920, 1080, 1080 / 236],
    ] as const;
    for (const [width, height, expected] of cases) {
      expect(uniformScale(width, height)).toBeCloseTo(expected);
      const origin = letterboxOrigin(width, height, expected);
      expect(origin.x).toBeCloseTo((width - GAMEBAR_DESIGN_WIDTH * expected) / 2);
      expect(origin.y).toBeCloseTo((height - GAMEBAR_DESIGN_HEIGHT * expected) / 2);
    }
  });

  it('拖拽往返无漂移', () => {
    const placement = { u: 0.35, v: 0.8, width: 200, height: 96 };
    const rect = uvToRect(placement);
    const roundTrip = rectToUv(rect);
    expect(roundTrip.u).toBeCloseTo(placement.u);
    expect(roundTrip.v).toBeCloseTo(placement.v);
    expect(roundTrip.width).toBe(placement.width);
    expect(roundTrip.height).toBe(placement.height);
    expect(uvToRect(roundTrip)).toEqual(rect);
  });

  it('默认三模块不重叠且铺满 360×236', () => {
    const rects = defaultModules.map((module) => uvToRect(module));
    expect(anyRectsOverlap(rects)).toBe(false);
    expect(rects[0]).toMatchObject({ x: 0, y: 0, width: 360, height: 108 });
    expect(rects[1]).toMatchObject({ x: 0, y: 108, width: 360, height: 64 });
    expect(rects[2]).toMatchObject({ x: 0, y: 172, width: 360, height: 64 });
  });

  it('旧可变画布等比居中映射到固定画布', () => {
    const mapped = migrateRectToFixedCanvas(
      { x: 0, y: 0, width: 1920, height: 1080 },
      1920,
      1080,
    );
    expect(mapped.width).toBe(GAMEBAR_DESIGN_WIDTH);
    expect(mapped.height).toBeCloseTo(202.5);
    expect(mapped.x).toBeCloseTo(0);
    expect(mapped.y).toBeCloseTo(16.75);
  });
});
