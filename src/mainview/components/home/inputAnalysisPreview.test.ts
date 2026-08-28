import { describe, expect, it } from 'vitest';
import {
  createRecoilPreviewPoints,
  previewLoopProgress,
  shouldUseInputAnalysisDemo,
} from './inputAnalysisPreview';

describe('input analysis home previews', () => {
  it('keeps demo data visible while the independent recorder is stopped', () => {
    expect(shouldUseInputAnalysisDemo('demo', false, false)).toBe(true);
    expect(shouldUseInputAnalysisDemo('result', false, true)).toBe(true);
  });

  it('switches to real waiting and live states after recording starts', () => {
    expect(shouldUseInputAnalysisDemo('waiting', true, false)).toBe(false);
    expect(shouldUseInputAnalysisDemo('starting', true, false)).toBe(false);
    expect(shouldUseInputAnalysisDemo('live', true, true)).toBe(false);
  });

  it('draws, holds, and loops the preview deterministically', () => {
    expect(previewLoopProgress(0, 1_000, 400)).toBe(0);
    expect(previewLoopProgress(500, 1_000, 400)).toBe(0.5);
    expect(previewLoopProgress(1_200, 1_000, 400)).toBe(1);
    expect(previewLoopProgress(1_400, 1_000, 400)).toBe(0);
  });

  it('uses raw-input sized demo movement without a separate visual scale', () => {
    const points = createRecoilPreviewPoints(240, 1_520, 0.35);
    const endpoint = points.at(-1)!;
    const horizontalSpan = Math.max(...points.map((point) => Math.abs(point.x)));

    expect(points[0]).toEqual({ t: 0, x: 0, y: 0 });
    expect(horizontalSpan).toBeGreaterThan(200);
    expect(endpoint.y).toBeGreaterThan(1_400);
  });
});
