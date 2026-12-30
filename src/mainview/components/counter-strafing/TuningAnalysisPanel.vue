<script setup lang="ts">
import { computed, reactive, ref, watch } from 'vue';
import { Download, FileJson, Keyboard, SlidersHorizontal } from 'lucide-vue-next';
import { save } from '@tauri-apps/plugin-dialog';
import type { CounterStrafingAssessmentRecord } from '@core/counter-strafing/types';
import { exportCounterStrafingTuningSamples } from '@core/counter-strafing/native';
import {
  analyzeTuningByDirection,
  analyzeTuningRecords,
  buildTuningCsv,
  buildTuningJson,
  EMPTY_TUNING_PROFILE,
  tuningExportFileName,
  type TuningExportKeyLabels,
  type TuningKeyRole,
  type TuningProfile,
  type TuningRecommendation,
} from '@core/counter-strafing/tuning';
import { localize as l } from '../../i18n';
import { isTauriRuntime } from '../../native';
import { showToast } from '../../composables/useCopyFeedback';

const props = defineProps<{
  records: CounterStrafingAssessmentRecord[];
  keyLabels: TuningExportKeyLabels;
}>();

const STORAGE_KEY = 'cs-match-hud-tuning-profile-v1';
const roles: TuningKeyRole[] = ['left', 'right', 'forward', 'back'];

function cloneEmptyProfile(): TuningProfile {
  return JSON.parse(JSON.stringify(EMPTY_TUNING_PROFILE)) as TuningProfile;
}

function loadProfile(): TuningProfile {
  const fallback = cloneEmptyProfile();
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) return fallback;
    const parsed = JSON.parse(raw) as Partial<TuningProfile>;
    return {
      keyboardModel: typeof parsed.keyboardModel === 'string' ? parsed.keyboardModel : '',
      pollingHz: typeof parsed.pollingHz === 'number' ? parsed.pollingHz : null,
      notes: typeof parsed.notes === 'string' ? parsed.notes : '',
      keys: {
        left: { ...fallback.keys.left, ...parsed.keys?.left },
        right: { ...fallback.keys.right, ...parsed.keys?.right },
        forward: { ...fallback.keys.forward, ...parsed.keys?.forward },
        back: { ...fallback.keys.back, ...parsed.keys?.back },
      },
    };
  } catch {
    return fallback;
  }
}

const profile = reactive<TuningProfile>(loadProfile());
const exporting = ref<'csv' | 'json' | null>(null);

watch(
  profile,
  () => {
    try {
      localStorage.setItem(STORAGE_KEY, JSON.stringify(profile));
    } catch {
      // Profile persistence is a convenience; export still uses current values.
    }
  },
  { deep: true },
);

const overall = computed(() => analyzeTuningRecords(props.records));
const directions = computed(() => analyzeTuningByDirection(props.records));

function roleLabel(role: TuningKeyRole): string {
  const names: Record<TuningKeyRole, string> = {
    left: l('左移', 'Left'),
    right: l('右移', 'Right'),
    forward: l('前进', 'Forward'),
    back: l('后退', 'Back'),
  };
  return `${props.keyLabels[role]} · ${names[role]}`;
}

function parseOptionalNumber(raw: string, min: number, max: number): number | null {
  if (!raw.trim()) return null;
  const value = Number(raw);
  if (!Number.isFinite(value)) return null;
  return Math.min(max, Math.max(min, value));
}

function updatePolling(raw: string) {
  const value = parseOptionalNumber(raw, 125, 8000);
  profile.pollingHz = value === null ? null : Math.round(value);
}

function updateKeyValue(
  role: TuningKeyRole,
  field: 'actuationMm' | 'rapidTriggerMm',
  raw: string,
) {
  profile.keys[role][field] = parseOptionalNumber(raw, 0.01, 4);
}

function recommendationText(recommendation: TuningRecommendation): string {
  switch (recommendation) {
    case 'early':
      return l(
        '重叠偏多：反向键触发调深，或原键 RT 调小',
        'Too much overlap: deepen the opposite key or reduce release RT',
      );
    case 'late':
      return l(
        '空档偏多：反向键触发调浅，或原键 RT 调大',
        'Too much gap: shallow the opposite key or increase release RT',
      );
    case 'balanced':
      return l(
        '中位数接近 0：优先比较 ±10ms 命中率和 IQR',
        'Median is near 0: compare ±10ms rate and IQR next',
      );
    default:
      return l('样本不足：至少 30 次再判断，建议 100 次以上', 'Need at least 30 samples; 100+ recommended');
  }
}

function signedMs(value: number): string {
  return `${value > 0 ? '+' : ''}${value.toFixed(1)} ms`;
}

async function exportSamples(extension: 'csv' | 'json') {
  if (!props.records.length || exporting.value) return;
  exporting.value = extension;
  const exportedAt = new Date();
  const fileName = tuningExportFileName(extension, profile, exportedAt);
  const content = extension === 'csv'
    ? buildTuningCsv(props.records, profile, props.keyLabels, exportedAt)
    : buildTuningJson(props.records, profile, props.keyLabels, exportedAt);

  try {
    if (isTauriRuntime) {
      const path = await save({
        defaultPath: fileName,
        filters: [{ name: extension.toUpperCase(), extensions: [extension] }],
      });
      if (!path) return;
      await exportCounterStrafingTuningSamples(path, content);
    } else {
      const url = URL.createObjectURL(
        new Blob([content], {
          type: extension === 'csv' ? 'text/csv;charset=utf-8' : 'application/json',
        }),
      );
      const anchor = document.createElement('a');
      anchor.href = url;
      anchor.download = fileName;
      anchor.click();
      URL.revokeObjectURL(url);
    }
    showToast(l(`已导出 ${props.records.length} 条调参样本`, `Exported ${props.records.length} tuning samples`));
  } catch (error) {
    showToast(
      error instanceof Error ? error.message : l('导出失败，请重试', 'Export failed. Try again.'),
      'error',
    );
  } finally {
    exporting.value = null;
  }
}

const inputClass =
  'w-full rounded-lg border border-border bg-base px-2.5 py-2 text-[12px] text-fg outline-none transition-[border-color,box-shadow] focus:border-accent focus:ring-2 focus:ring-accent/15';
const labelClass = 'mb-1 block text-[11px] font-medium text-fg-muted';
</script>

<template>
  <section class="overflow-hidden rounded-lg border border-border bg-surface shadow-sm">
    <header class="flex flex-wrap items-start gap-3 border-b border-border-subtle bg-linear-to-r from-emerald-500/6 via-surface to-surface px-5 py-4">
      <div class="flex h-9 w-9 shrink-0 items-center justify-center rounded-lg bg-emerald-500/10 text-emerald-600">
        <SlidersHorizontal class="h-4 w-4" aria-hidden="true" />
      </div>
      <div class="min-w-0 flex-1">
        <h3 class="text-[15px] font-semibold text-fg">{{ l('磁轴调参分析', 'Magnetic-switch tuning') }}</h3>
        <p class="mt-0.5 text-[12px] leading-relaxed text-fg-muted">
          {{ l('填入本批样本对应的触发键程和 RT，再导出。换一组参数前先清空样本，避免不同参数混在一起。', 'Enter the actuation and RT used for this batch, then export. Clear samples before changing settings so batches do not mix.') }}
        </p>
      </div>
      <div class="flex shrink-0 gap-2">
        <button
          type="button"
          class="inline-flex cursor-pointer items-center gap-1.5 rounded-lg border border-border bg-base px-3 py-2 text-[12px] font-medium text-fg transition-colors hover:bg-elevated disabled:cursor-not-allowed disabled:opacity-50"
          :disabled="!records.length || exporting !== null"
          @click="exportSamples('csv')"
        >
          <Download class="h-3.5 w-3.5" aria-hidden="true" />
          CSV
        </button>
        <button
          type="button"
          class="inline-flex cursor-pointer items-center gap-1.5 rounded-lg border border-border bg-base px-3 py-2 text-[12px] font-medium text-fg transition-colors hover:bg-elevated disabled:cursor-not-allowed disabled:opacity-50"
          :disabled="!records.length || exporting !== null"
          @click="exportSamples('json')"
        >
          <FileJson class="h-3.5 w-3.5" aria-hidden="true" />
          JSON
        </button>
      </div>
    </header>

    <div class="space-y-4 p-5">
      <div class="grid gap-3 sm:grid-cols-[minmax(0,1fr)_8rem_minmax(0,1fr)]">
        <label>
          <span :class="labelClass">{{ l('键盘型号', 'Keyboard model') }}</span>
          <span class="relative block">
            <Keyboard class="pointer-events-none absolute left-2.5 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-fg-muted" aria-hidden="true" />
            <input v-model="profile.keyboardModel" :class="[inputClass, 'pl-8']" type="text" placeholder="Wooting 80HE" />
          </span>
        </label>
        <label>
          <span :class="labelClass">{{ l('回报率 Hz', 'Polling Hz') }}</span>
          <input
            :class="inputClass"
            type="number"
            min="125"
            max="8000"
            step="125"
            placeholder="1000"
            :value="profile.pollingHz ?? ''"
            @change="updatePolling(($event.target as HTMLInputElement).value)"
          />
        </label>
        <label>
          <span :class="labelClass">{{ l('本批备注', 'Batch notes') }}</span>
          <input v-model="profile.notes" :class="inputClass" type="text" :placeholder="l('如：训练图，AK，A/D 急停', 'e.g. training map, AK, A/D stops')" />
        </label>
      </div>

      <div class="overflow-x-auto rounded-lg border border-border-subtle">
        <table class="w-full min-w-[34rem] text-left text-[12px]">
          <thead class="bg-elevated/60 text-fg-muted">
            <tr>
              <th class="px-3 py-2 font-medium">{{ l('按键', 'Key') }}</th>
              <th class="px-3 py-2 font-medium">{{ l('触发键程 mm', 'Actuation mm') }}</th>
              <th class="px-3 py-2 font-medium">RT mm</th>
            </tr>
          </thead>
          <tbody>
            <tr v-for="role in roles" :key="role" class="border-t border-border-subtle">
              <td class="px-3 py-2 font-medium text-fg">{{ roleLabel(role) }}</td>
              <td class="px-3 py-1.5">
                <input
                  :class="inputClass"
                  type="number"
                  min="0.01"
                  max="4"
                  step="0.01"
                  placeholder="0.30"
                  :value="profile.keys[role].actuationMm ?? ''"
                  @change="updateKeyValue(role, 'actuationMm', ($event.target as HTMLInputElement).value)"
                />
              </td>
              <td class="px-3 py-1.5">
                <input
                  :class="inputClass"
                  type="number"
                  min="0.01"
                  max="4"
                  step="0.01"
                  placeholder="0.10"
                  :value="profile.keys[role].rapidTriggerMm ?? ''"
                  @change="updateKeyValue(role, 'rapidTriggerMm', ($event.target as HTMLInputElement).value)"
                />
              </td>
            </tr>
          </tbody>
        </table>
      </div>

      <div v-if="records.length" class="space-y-3">
        <div class="grid grid-cols-2 gap-2 sm:grid-cols-4">
          <div class="rounded-lg border border-border-subtle bg-elevated/40 px-3 py-2.5">
            <p class="text-[10px] font-medium text-fg-muted">{{ l('中位数', 'Median') }}</p>
            <p class="mt-1 text-[15px] font-bold tabular-nums text-fg">{{ signedMs(overall.medianMs) }}</p>
          </div>
          <div class="rounded-lg border border-border-subtle bg-elevated/40 px-3 py-2.5">
            <p class="text-[10px] font-medium text-fg-muted">{{ l('绝对误差中位数', 'Median abs. error') }}</p>
            <p class="mt-1 text-[15px] font-bold tabular-nums text-fg">{{ overall.medianAbsMs.toFixed(1) }} ms</p>
          </div>
          <div class="rounded-lg border border-border-subtle bg-elevated/40 px-3 py-2.5">
            <p class="text-[10px] font-medium text-fg-muted">IQR</p>
            <p class="mt-1 text-[15px] font-bold tabular-nums text-fg">{{ overall.iqrMs.toFixed(1) }} ms</p>
          </div>
          <div class="rounded-lg border border-border-subtle bg-elevated/40 px-3 py-2.5">
            <p class="text-[10px] font-medium text-fg-muted">±10 ms</p>
            <p class="mt-1 text-[15px] font-bold tabular-nums text-fg">{{ overall.within10Rate.toFixed(1) }}%</p>
          </div>
        </div>

        <div class="overflow-x-auto rounded-lg border border-border-subtle">
          <table class="w-full min-w-[46rem] text-left text-[12px] tabular-nums">
            <thead class="bg-elevated/60 text-fg-muted">
              <tr>
                <th class="px-3 py-2 font-medium">{{ l('方向', 'Direction') }}</th>
                <th class="px-3 py-2 font-medium">{{ l('样本', 'Samples') }}</th>
                <th class="px-3 py-2 font-medium">{{ l('中位数', 'Median') }}</th>
                <th class="px-3 py-2 font-medium">IQR</th>
                <th class="px-3 py-2 font-medium">±2 / ±5 / ±10 ms</th>
                <th class="px-3 py-2 font-medium">{{ l('原键按住中位数', 'Median hold') }}</th>
                <th class="px-3 py-2 font-medium">{{ l('判断', 'Guidance') }}</th>
              </tr>
            </thead>
            <tbody>
              <tr v-for="group in directions" :key="`${group.axis}-${group.fromKey}-${group.toKey}`" class="border-t border-border-subtle">
                <td class="whitespace-nowrap px-3 py-2.5 font-semibold text-fg">{{ group.fromKey }} → {{ group.toKey }}</td>
                <td class="px-3 py-2.5 text-fg-secondary">{{ group.count }}</td>
                <td class="px-3 py-2.5 text-fg-secondary">{{ signedMs(group.medianMs) }}</td>
                <td class="px-3 py-2.5 text-fg-secondary">{{ group.iqrMs.toFixed(1) }} ms</td>
                <td class="whitespace-nowrap px-3 py-2.5 text-fg-secondary">
                  {{ group.within2Rate.toFixed(0) }}% / {{ group.within5Rate.toFixed(0) }}% / {{ group.within10Rate.toFixed(0) }}%
                </td>
                <td class="px-3 py-2.5 text-fg-secondary">
                  {{ group.medianHoldMs === null ? '—' : `${group.medianHoldMs.toFixed(0)} ms` }}
                </td>
                <td class="min-w-52 px-3 py-2.5 text-fg-secondary">{{ recommendationText(group.recommendation) }}</td>
              </tr>
            </tbody>
          </table>
        </div>
      </div>

      <p v-else class="rounded-lg border border-dashed border-border px-4 py-3 text-[12px] text-fg-muted">
        {{ l('暂无急停样本。开始记录并完成方向切换后，这里会按方向给出中位数、波动和调参判断。', 'No samples yet. Direction medians, spread and tuning guidance will appear after recording.') }}
      </p>
    </div>
  </section>
</template>
