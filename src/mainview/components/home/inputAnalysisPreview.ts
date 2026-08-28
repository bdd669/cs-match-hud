import type { HudModulePreviewMode } from '../../modules/hudModules';
import type { TracePoint } from '@core/counter-strafing/types';

export function createRecoilPreviewPoints(
  xScale: number,
  yScale: number,
  phase: number,
): TracePoint[] {
  return Array.from({ length: 64 }, (_, index) => {
    const t = index / 63;
    return {
      t,
      x: (
        Math.sin(t * 9 + phase) * (0.2 + t) - Math.sin(phase) * 0.2
      ) * xScale + Math.sin(t * 21) * 32,
      y: t * yScale + (Math.sin(t * 13 + phase) - Math.sin(phase)) * 28,
    };
  });
}

export function shouldUseInputAnalysisDemo(
  mode: HudModulePreviewMode,
  enabled: boolean,
  _hasRealData: boolean,
): boolean {
  return !enabled || mode === 'demo';
}

export function previewLoopProgress(
  elapsedMs: number,
  drawDurationMs: number,
  holdDurationMs: number,
): number {
  const draw = Math.max(1, drawDurationMs);
  const cycle = draw + Math.max(0, holdDurationMs);
  const position = ((elapsedMs % cycle) + cycle) % cycle;
  return Math.min(1, position / draw);
}
