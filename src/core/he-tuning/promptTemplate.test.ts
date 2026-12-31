import { describe, expect, it } from 'vitest';
import type { CounterStrafingAssessmentRecord } from '@core/counter-strafing/types';
import { aggregateHeMetrics } from './aggregator';
import { buildExportFilename, renderTuningPromptMarkdown } from './promptTemplate';
import { createTuningRoundSnapshot } from './storage';
import { DEFAULT_KEYBOARD_PROFILE, type KeyboardProfile } from './types';

function record(diffMs: number): CounterStrafingAssessmentRecord {
  return {
    axis: 'horizontal',
    fromKey: 'A',
    toKey: 'D',
    diffMs,
    timing: diffMs < 0 ? 'early' : 'late',
    timingLabel: '',
    isPerfect: Math.abs(diffMs) <= 2,
    isSuccess: Math.abs(diffMs) <= 10,
    timestampMs: 1000,
    fromRole: 'left',
    toRole: 'right',
    fromHoldMs: 300,
    verticalHeld: false,
  };
}

const profile: KeyboardProfile = {
  keyboardModel: 'Test HE 75',
  apMm: 0.4,
  rtUpMm: 0.2,
  rtDownMm: 0.15,
  switchInfo: '3.4mm 磁玉',
  crtStatus: 'on',
  topDeadzoneMm: 0.1,
  bottomDeadzoneMm: null,
  userFeedback: 'A 切 D 偏粘滞',
};

function snapshot(
  sessionId: string,
  records: CounterStrafingAssessmentRecord[],
  profileOverrides: Partial<KeyboardProfile> = {},
) {
  return createTuningRoundSnapshot({
    sessionId,
    roundIndex: 2,
    profile: { ...profile, ...profileOverrides },
    metrics: aggregateHeMetrics(records, { perfectThresholdMs: 2 }),
    perfectThresholdMs: 2,
    now: new Date(2026, 11, 31, 19, 5),
  });
}

describe('renderTuningPromptMarkdown', () => {
  it('fills profile, metrics, cleaning note and first-round diff', () => {
    const markdown = renderTuningPromptMarkdown(
      snapshot('session-2', Array.from({ length: 20 }, () => record(-18))),
    );
    expect(markdown).toContain('第 2 轮');
    expect(markdown).toContain('**键盘型号**：Test HE 75');
    expect(markdown).toContain('**触发键程 (AP)**：0.4mm');
    expect(markdown).toContain('**连续快速触发 (CRT)**：开启');
    expect(markdown).toContain('0.1mm / 未填写');
    expect(markdown).toContain('有效样本：20 次');
    expect(markdown).toContain('重叠 (Overlap)：占比 100.0% | P50 = 18.0ms | P90 = 18.0ms');
    expect(markdown).toContain('首轮测试，暂无上一轮数据可对比。');
    expect(markdown).not.toContain('SOCD 疑似开启警告**：本轮');
    expect(markdown).not.toMatch(/\b(NaN|undefined|null)\b/);
  });

  it('inserts the SOCD warning block and low-sample tag', () => {
    const records = [
      ...Array.from({ length: 4 }, () => record(-1)),
      ...Array.from({ length: 6 }, () => record(20)),
    ];
    const markdown = renderTuningPromptMarkdown(snapshot('session-2', records));
    expect(markdown).toContain('SOCD 疑似开启警告');
    expect(markdown).toContain('有效样本不足 15 次');
  });

  it('renders the diff section against the previous round', () => {
    const previous = snapshot('session-1', [record(-34)]);
    const current = snapshot('session-2', [record(-18)], { rtUpMm: 0.1 });
    const markdown = renderTuningPromptMarkdown(current, previous);
    expect(markdown).toContain('RT 抬起: 0.2mm -> 0.1mm');
    expect(markdown).toContain('左 → 右重叠 P50: 34.0ms -> 18.0ms');
  });

  it('never emits NaN, null or undefined for empty profile and zero samples', () => {
    const empty = createTuningRoundSnapshot({
      sessionId: 'session-1',
      roundIndex: 1,
      profile: { ...DEFAULT_KEYBOARD_PROFILE },
      metrics: aggregateHeMetrics([], { perfectThresholdMs: 2 }),
      perfectThresholdMs: 2,
      now: new Date(2026, 11, 31, 19, 5),
    });
    const markdown = renderTuningPromptMarkdown(empty);
    expect(markdown).toContain('**键盘型号**：未填写');
    expect(markdown).toContain('P50 = 暂无');
    expect(markdown).not.toMatch(/\b(NaN|undefined|null)\b/);
  });
});

describe('buildExportFilename', () => {
  it('formats round index and local timestamp', () => {
    expect(buildExportFilename(3, new Date(2026, 11, 31, 19, 5)))
      .toBe('he-tuning-round3-20261231-1905.md');
  });
});
