import { describe, expect, it } from 'vitest';
import { createTraceProjection, projectTracePoint } from './recoilTraceGeometry';

describe('recoil trace projection', () => {
  it('keeps a fixed raw-count scale across traces', () => {
    const projection = createTraceProjection(360, 200, 16);
    const origin = projectTracePoint({ x: 0, y: 0 }, projection);
    const short = projectTracePoint({ x: 0, y: 400 }, projection);
    const long = projectTracePoint({ x: 0, y: 2_000 }, projection);
    expect(long[1] - origin[1]).toBeCloseTo((short[1] - origin[1]) * 5, 8);
  });

  it('does not change scale when the viewport grows', () => {
    const small = createTraceProjection(360, 200, 16);
    const large = createTraceProjection(720, 400, 16);
    const point = { x: 320, y: 640 };
    expect(projectTracePoint(point, small)[0] - small.originX)
      .toBe(projectTracePoint(point, large)[0] - large.originX);
    expect(projectTracePoint(point, small)[1] - small.originY)
      .toBe(projectTracePoint(point, large)[1] - large.originY);
  });
});
