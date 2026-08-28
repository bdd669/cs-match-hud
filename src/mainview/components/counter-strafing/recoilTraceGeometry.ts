import type { TracePoint } from '@core/counter-strafing/types';

export interface TraceProjection {
  originX: number;
  originY: number;
  countsPerPixel: number;
}

export function createTraceProjection(
  width: number,
  height: number,
  countsPerPixel: number,
): TraceProjection {
  const safeScale = Number.isFinite(countsPerPixel)
    ? Math.min(64, Math.max(2, countsPerPixel))
    : 16;
  return {
    originX: width / 2,
    originY: height * 0.15,
    countsPerPixel: safeScale,
  };
}

export function projectTracePoint(
  point: Pick<TracePoint, 'x' | 'y'>,
  projection: TraceProjection,
): [number, number] {
  return [
    projection.originX + point.x / projection.countsPerPixel,
    projection.originY + point.y / projection.countsPerPixel,
  ];
}
