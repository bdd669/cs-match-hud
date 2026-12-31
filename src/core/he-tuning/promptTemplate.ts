import { computeRoundDiff, formatProfileValue, trimNumber } from './aggregator';
import type { DirectionMetrics, TuningRoundSnapshot } from './types';

function pad2(value: number): string {
  return String(value).padStart(2, '0');
}

export function buildExportFilename(roundIndex: number, date: Date = new Date()): string {
  const safeRound = Number.isFinite(roundIndex) ? Math.max(1, Math.trunc(roundIndex)) : 1;
  const stamp = `${date.getFullYear()}${pad2(date.getMonth() + 1)}${pad2(date.getDate())}`
    + `-${pad2(date.getHours())}${pad2(date.getMinutes())}`;
  return `he-tuning-round${safeRound}-${stamp}.md`;
}

function formatMs(value: number | null | undefined): string {
  return value === null || value === undefined || !Number.isFinite(value)
    ? '暂无'
    : `${value.toFixed(1)}ms`;
}

function formatSignedMs(value: number | null | undefined): string {
  if (value === null || value === undefined || !Number.isFinite(value)) return '暂无';
  return `${value > 0 ? '+' : ''}${value.toFixed(1)}ms`;
}

function formatRate(value: number | null | undefined): string {
  return value === null || value === undefined || !Number.isFinite(value)
    ? '暂无'
    : value.toFixed(1);
}

function formatLocalTime(iso: string): string {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return '未填写';
  return `${date.getFullYear()}-${pad2(date.getMonth() + 1)}-${pad2(date.getDate())}`
    + ` ${pad2(date.getHours())}:${pad2(date.getMinutes())}`;
}

function cleaningNote(snapshot: TuningRoundSnapshot): string {
  const metrics = snapshot.metrics;
  const parts = ['仅保留水平方向切换样本'];
  if (metrics.excludeVertical) {
    parts.push(`已剔除纵向键（W/S）伴随样本 ${metrics.filteredVerticalCount ?? 0} 次`);
  }
  if (metrics.minFromHoldMs > 0) {
    parts.push(
      `已剔除原键按住 < ${trimNumber(metrics.minFromHoldMs)}ms 的样本 ${metrics.filteredShortHoldCount ?? 0} 次（无按住时长字段的旧记录不因此过滤）`,
    );
  }
  return parts.join('；');
}

function directionLines(metrics: DirectionMetrics): { signed: string; overlap: string; gap: string } {
  return {
    signed: formatSignedMs(metrics.signedDiffP50Ms),
    overlap: `占比 ${formatRate(metrics.overlapRate)}% | P50 = ${formatMs(metrics.overlapP50Ms)} | P90 = ${formatMs(metrics.overlapP90Ms)}`,
    gap: `占比 ${formatRate(metrics.gapRate)}% | P50 = ${formatMs(metrics.gapP50Ms)} | P90 = ${formatMs(metrics.gapP90Ms)}`,
  };
}

export function renderTuningPromptMarkdown(
  current: TuningRoundSnapshot,
  previous?: TuningRoundSnapshot | null,
): string {
  const profile = current.profile;
  const metrics = current.metrics;
  const lr = directionLines(metrics.leftToRight);
  const rl = directionLines(metrics.rightToLeft);
  const diff = computeRoundDiff(current, previous);

  const socdWarningBlock = metrics.socdSuspected
    ? [
        '> ⚠️ **SOCD 疑似开启警告**：本轮重叠时长异常接近于零（重叠占比与 P50 触发哨兵阈值），疑似键盘驱动开启了 SOCD / Snap Tap / 优先按键功能。CS2 官方禁止此类功能，且它会使急停数据失真。请先关闭驱动中的 SOCD/优先按键功能后重新测试，不要基于本轮数据调参。',
        '',
      ].join('\n')
    : '';

  const sampleWarningTag = metrics.lowSampleWarning
    ? '，⚠️ 有效样本不足 15 次，统计波动较大，建议继续测试后再导出'
    : '';

  const diffSection = diff.isFirstRound
    ? '首轮测试，暂无上一轮数据可对比。'
    : diff.lines.join('\n');

  const markdown = `你是一位精通 CS2 急停机制与磁轴键盘（Hall Effect）参数调优的硬件与竞技教练。
请根据我提供的【当前键盘参数】与【急停统计数据】，帮我诊断问题并给出下一轮的调参建议。

### 约束规则（请严格遵守）
1. **严格合规**：CS2 官方禁止 SOCD / Snap Tap / 优先按键功能，绝对不要建议开启此类功能，仅针对物理键程与死区调优。
2. **优先排查异常警告**：如果下方数据中包含「SOCD 疑似开启警告」，请先提醒我关闭驱动中的 SOCD/优先按键功能再重测，不要基于失真数据盲目调参。
3. **区分硬件与手法**：如果数据异常属于肌肉记忆问题（如反方向按住过久、开枪过早），请明确指出并给练习建议，不要盲目修改键盘参数。
4. **遵循磁轴硬件特性**：
   - 若我开启了**连续快速触发 (CRT)**，调整连续 ADAD 手感时请优先调整 RT，而非 AP。
   - 若我已将 RT 放宽至 \`>= 0.15mm\` 仍出现主观断触，请提醒我可能是键盘主控方案精度极限或温漂导致，建议加大底部死区或开启驱动稳定模式，不要继续微调 \`0.02mm\`。
   - 结合我的轴体总键程（如有提供）评估参数的相对容错空间。
5. **单变量微调**：每次只建议调整 **1~2 个最关键的参数**，给出明确的数值步长（如 \`0.05mm\` ~ \`0.1mm\`），方便我下一轮做 A/B 对比测试。
6. **关注左右手差异**：如果左→右与右→左数据明显不对称，优先考虑针对单个按键做独立微调。

---
${socdWarningBlock}### 一、当前磁轴参数（第 ${current.roundIndex} 轮 | 记录时间：${formatLocalTime(current.createdAtIso)}）
- **键盘型号**：${formatProfileValue('keyboardModel', profile)}
- **总键程 / 轴体类型**：${formatProfileValue('switchInfo', profile)}
- **触发键程 (AP)**：${formatProfileValue('apMm', profile)}
- **RT 抬起 (Release)**：${formatProfileValue('rtUpMm', profile)}
- **RT 按下 (Press)**：${formatProfileValue('rtDownMm', profile)}
- **连续快速触发 (CRT)**：${formatProfileValue('crtStatus', profile)}
- **顶部 / 底部死区**：${formatProfileValue('topDeadzoneMm', profile)} / ${formatProfileValue('bottomDeadzoneMm', profile)}
- **我的主观手感反馈**：${formatProfileValue('userFeedback', profile)}

---

### 二、本轮急停统计数据（有效样本：${metrics.sampleCount} 次${sampleWarningTag}）
- **采集与清洗口径**：${cleaningNote(current)}（注：原 HUD 已过滤 |diffMs|>120ms 及间隔<50ms 的极端记录，P90 为截断后分布；同键断触与静置误触当前版本暂未自动采集）
- **完美急停率**：${formatRate(metrics.perfectStopRate)}%（当前完美判定阈值：±${trimNumber(current.perfectThresholdMs)}ms）
- **左 → 右（如 A → D）**（${metrics.leftToRight.count} 次 | 整体偏移 P50 = ${lr.signed}）：
  - 重叠 (Overlap)：${lr.overlap}
  - 空档 (Gap)：${lr.gap}
- **右 → 左（如 D → A）**（${metrics.rightToLeft.count} 次 | 整体偏移 P50 = ${rl.signed}）：
  - 重叠 (Overlap)：${rl.overlap}
  - 空档 (Gap)：${rl.gap}

---

### 三、与上一轮的变化对比
${diffSection}

---

### 请按以下格式输出你的建议：
1. **核心瓶颈诊断**（一句话指出当前最大问题是重叠过长、空档过长、硬件底噪还是左右手不对称）
2. **本轮参数修改清单**（表格列出：按键/参数名、当前值、建议值、调整理由）
3. **下一轮测试重点**（我改完参数后，下一轮测试应该重点观察哪项指标的变化）
`;

  return markdown.replace(/\b(NaN|undefined|null)\b/g, '未填写');
}
