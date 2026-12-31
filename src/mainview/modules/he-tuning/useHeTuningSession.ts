import { computed, ref, watch } from 'vue';
import type { CounterStrafingAssessmentRecord } from '@core/counter-strafing/types';
import {
  aggregateHeMetrics,
  buildExportFilename,
  clearHistory,
  computeRoundDiff,
  createTuningRoundSnapshot,
  loadHistory,
  loadKeyboardProfile,
  nextRoundIndex,
  renderTuningPromptMarkdown,
  saveKeyboardProfile,
  upsertRoundSnapshot,
  type KeyboardProfile,
  type TuningRoundSnapshot,
} from '@core/he-tuning';
import { localize as l } from '../../i18n';
import { showToast, useCopyFeedback } from '../../composables/useCopyFeedback';
import {
  counterStrafingRuntimeAssessmentSnapshot,
  counterStrafingRuntimeSettings,
  initializeCounterStrafingRuntimeState,
} from '../../composables/useCounterStrafingRuntimeState';

function generateSessionId(): string {
  try {
    return crypto.randomUUID();
  } catch {
    return `he-${Date.now()}-${Math.random().toString(36).slice(2, 10)}`;
  }
}

function recordKey(record: CounterStrafingAssessmentRecord): string {
  return [
    record.timestampMs,
    record.axis,
    record.fromRole ?? record.fromKey,
    record.toRole ?? record.toKey,
    record.diffMs,
  ].join('|');
}

const profile = ref<KeyboardProfile>(loadKeyboardProfile());
const history = ref<TuningRoundSnapshot[]>(loadHistory());
const sessionId = ref(generateSessionId());
const roundIndex = ref(nextRoundIndex(history.value));
const excludeVertical = ref(true);
const minFromHoldMs = ref(120);
// Multiset of record keys present when the current round started; those
// records belong to earlier rounds and are skipped without clearing the
// global HUD history. The initial round has an empty baseline, so existing
// records are included for immediate use.
const baselineKeys = ref<Map<string, number>>(new Map());

watch(profile, (value) => saveKeyboardProfile(value), { deep: true });

const currentRoundRecords = computed<CounterStrafingAssessmentRecord[]>(() => {
  const remainingBaseline = new Map(baselineKeys.value);
  const records: CounterStrafingAssessmentRecord[] = [];
  for (const record of counterStrafingRuntimeAssessmentSnapshot.value.records) {
    const key = recordKey(record);
    const baselineCount = remainingBaseline.get(key) ?? 0;
    if (baselineCount > 0) {
      remainingBaseline.set(key, baselineCount - 1);
      continue;
    }
    records.push(record);
  }
  return records;
});

const perfectThresholdMs = computed(
  () => counterStrafingRuntimeSettings.value.assessmentPerfectThresholdMs,
);

const metrics = computed(() => aggregateHeMetrics(currentRoundRecords.value, {
  leftKeyLabel: counterStrafingRuntimeSettings.value.keyMap.left.label,
  rightKeyLabel: counterStrafingRuntimeSettings.value.keyMap.right.label,
  perfectThresholdMs: perfectThresholdMs.value,
  excludeVertical: excludeVertical.value,
  minFromHoldMs: minFromHoldMs.value,
}));

const previousSnapshot = computed<TuningRoundSnapshot | null>(() => {
  for (let i = history.value.length - 1; i >= 0; i -= 1) {
    if (history.value[i].sessionId !== sessionId.value) return history.value[i];
  }
  return null;
});

function buildCurrentSnapshot(now: Date = new Date()): TuningRoundSnapshot {
  return createTuningRoundSnapshot({
    sessionId: sessionId.value,
    roundIndex: roundIndex.value,
    profile: profile.value,
    metrics: metrics.value,
    perfectThresholdMs: perfectThresholdMs.value,
    now,
  });
}

const currentSnapshot = computed(() => buildCurrentSnapshot());
const diff = computed(() => computeRoundDiff(currentSnapshot.value, previousSnapshot.value));
const previewMarkdown = computed(
  () => renderTuningPromptMarkdown(currentSnapshot.value, previousSnapshot.value),
);

const filterShortHold = computed({
  get: () => minFromHoldMs.value > 0,
  set: (enabled: boolean) => {
    minFromHoldMs.value = enabled ? 120 : 0;
  },
});

function startNewRound(): void {
  const baseline = new Map<string, number>();
  for (const record of counterStrafingRuntimeAssessmentSnapshot.value.records) {
    const key = recordKey(record);
    baseline.set(key, (baseline.get(key) ?? 0) + 1);
  }
  baselineKeys.value = baseline;
  sessionId.value = generateSessionId();
  roundIndex.value = nextRoundIndex(history.value);
}

function persistCurrentRound(now: Date = new Date()): TuningRoundSnapshot {
  const snapshot = buildCurrentSnapshot(now);
  history.value = upsertRoundSnapshot(snapshot);
  return snapshot;
}

async function copyPrompt(): Promise<boolean> {
  const snapshot = persistCurrentRound();
  const markdown = renderTuningPromptMarkdown(snapshot, previousSnapshot.value);
  const { copyText } = useCopyFeedback();
  return copyText(markdown, l('调参提示词已复制，可粘贴给网页 AI', 'Tuning prompt copied'));
}

function downloadMarkdown(): boolean {
  const now = new Date();
  const snapshot = persistCurrentRound(now);
  const markdown = renderTuningPromptMarkdown(snapshot, previousSnapshot.value);
  try {
    const blob = new Blob([markdown], { type: 'text/markdown;charset=utf-8' });
    const url = URL.createObjectURL(blob);
    const anchor = document.createElement('a');
    anchor.href = url;
    anchor.download = buildExportFilename(snapshot.roundIndex, now);
    document.body.appendChild(anchor);
    anchor.click();
    anchor.remove();
    window.setTimeout(() => URL.revokeObjectURL(url), 1000);
    showToast(l('Markdown 文件已导出', 'Markdown file exported'));
    return true;
  } catch {
    showToast(
      l('当前环境无法直接下载文件，请改用「一键复制」', 'Download is unavailable here; use Copy instead'),
      'warning',
    );
    return false;
  }
}

function clearRoundHistory(): void {
  clearHistory();
  history.value = [];
  roundIndex.value = 1;
}

export function useHeTuningSession() {
  void initializeCounterStrafingRuntimeState().catch(() => undefined);
  return {
    profile,
    history,
    sessionId,
    roundIndex,
    excludeVertical,
    minFromHoldMs,
    filterShortHold,
    currentRoundRecords,
    metrics,
    previousSnapshot,
    currentSnapshot,
    diff,
    previewMarkdown,
    startNewRound,
    copyPrompt,
    downloadMarkdown,
    clearRoundHistory,
  };
}
