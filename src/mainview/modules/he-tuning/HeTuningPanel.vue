<script setup lang="ts">
import {
  ChevronDown,
  ClipboardCopy,
  Download,
  History,
  Keyboard,
  Play,
  ShieldAlert,
  SlidersHorizontal,
  Trash2,
  TriangleAlert,
} from 'lucide-vue-next';
import { computed, ref } from 'vue';
import { useI18n } from 'vue-i18n';
import type { DirectionMetrics, KeyboardProfile } from '@core/he-tuning';
import SettingsCard from '../../components/settings/SettingsCard.vue';
import SettingsToggle from '../../components/settings/SettingsToggle.vue';
import { useHeTuningSession } from './useHeTuningSession';

const { t } = useI18n();
const session = useHeTuningSession();
const {
  profile,
  history,
  roundIndex,
  excludeVertical,
  filterShortHold,
  metrics,
  diff,
  previewMarkdown,
} = session;

const previewOpen = ref(false);
const clearConfirming = ref(false);

const inputClass =
  'w-full rounded-lg border border-border bg-base px-3 py-2 text-[13px] text-fg outline-none transition-[border-color,box-shadow] duration-200 placeholder:text-fg-muted focus:border-accent focus:ring-2 focus:ring-accent/15';
const numberInputClass = `${inputClass} input-no-spin tabular-nums`;
const labelClass = 'mb-1.5 block text-[12px] font-medium text-fg-secondary';

type NumberField = 'apMm' | 'rtUpMm' | 'rtDownMm' | 'topDeadzoneMm' | 'bottomDeadzoneMm';

function updateNumber(field: NumberField, event: Event) {
  const raw = (event.target as HTMLInputElement).value.trim();
  const value = raw === '' ? null : Number(raw);
  profile.value[field] = value !== null && Number.isFinite(value) ? value : null;
}

function numberValue(field: NumberField): string {
  const value = profile.value[field];
  return value === null ? '' : String(value);
}

function updateText(field: 'keyboardModel' | 'switchInfo' | 'userFeedback', event: Event) {
  profile.value[field] = (event.target as HTMLInputElement | HTMLTextAreaElement).value;
}

const directionCards = computed(() => [
  { key: 'leftToRight', label: t('heTuning.leftToRight'), metrics: metrics.value.leftToRight },
  { key: 'rightToLeft', label: t('heTuning.rightToLeft'), metrics: metrics.value.rightToLeft },
]);

function formatMs(value: number | null): string {
  return value === null ? t('heTuning.noData') : `${value.toFixed(1)}ms`;
}

function formatSignedMs(value: number | null): string {
  if (value === null) return t('heTuning.noData');
  return `${value > 0 ? '+' : ''}${value.toFixed(1)}ms`;
}

function overlapText(item: DirectionMetrics): string {
  return `${item.overlapRate.toFixed(1)}% · P50 ${formatMs(item.overlapP50Ms)} · P90 ${formatMs(item.overlapP90Ms)}`;
}

function gapText(item: DirectionMetrics): string {
  return `${item.gapRate.toFixed(1)}% · P50 ${formatMs(item.gapP50Ms)} · P90 ${formatMs(item.gapP90Ms)}`;
}

const historyReversed = computed(() => [...history.value].reverse());

function historyDate(iso: string): string {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return '';
  const pad = (value: number) => String(value).padStart(2, '0');
  return `${date.getMonth() + 1}/${date.getDate()} ${pad(date.getHours())}:${pad(date.getMinutes())}`;
}

function onClearHistory() {
  if (!clearConfirming.value) {
    clearConfirming.value = true;
    return;
  }
  session.clearRoundHistory();
  clearConfirming.value = false;
}

const crtOptions: { value: KeyboardProfile['crtStatus']; labelKey: string }[] = [
  { value: 'on', labelKey: 'heTuning.crtOn' },
  { value: 'off', labelKey: 'heTuning.crtOff' },
  { value: 'unknown', labelKey: 'heTuning.crtUnknown' },
];
</script>

<template>
  <div class="space-y-5">
    <!-- 顶部状态与告警 -->
    <section class="overflow-hidden rounded-lg border border-border bg-surface shadow-sm">
      <div class="flex flex-wrap items-center gap-x-6 gap-y-3 px-5 py-4">
        <div>
          <p class="text-[10px] font-medium uppercase tracking-wide text-fg-muted">
            {{ t('heTuning.round', { n: roundIndex }) }}
          </p>
          <p class="mt-0.5 text-[20px] font-bold tabular-nums leading-none text-fg">
            {{ metrics.sampleCount }}
            <span class="text-[12px] font-medium text-fg-muted">{{ t('heTuning.validSamples') }}</span>
          </p>
        </div>
        <div>
          <p class="text-[10px] font-medium uppercase tracking-wide text-fg-muted">
            {{ t('heTuning.filtered') }}
          </p>
          <p class="mt-0.5 text-[13px] font-semibold tabular-nums text-fg-secondary">
            {{ t('heTuning.filteredVertical') }} {{ metrics.filteredVerticalCount }}
            · {{ t('heTuning.filteredShortHold') }} {{ metrics.filteredShortHoldCount }}
          </p>
        </div>
        <div>
          <p class="text-[10px] font-medium uppercase tracking-wide text-fg-muted">
            {{ t('heTuning.perfectRate') }}
          </p>
          <p class="mt-0.5 text-[13px] font-semibold tabular-nums text-fg-secondary">
            {{ metrics.perfectStopRate.toFixed(1) }}%
          </p>
        </div>
        <button
          type="button"
          class="ml-auto inline-flex cursor-pointer items-center gap-2 rounded-lg bg-accent px-3.5 py-2 text-[12px] font-semibold text-white transition-[background-color,scale] duration-150 hover:bg-accent-hover active:scale-[0.96]"
          @click="session.startNewRound()"
        >
          <Play class="size-3.5 fill-current" aria-hidden="true" />
          {{ t('heTuning.startNewRound') }}
        </button>
      </div>
      <div class="grid gap-3 border-t border-border-subtle px-5 py-4 sm:grid-cols-2">
        <SettingsToggle
          v-model="excludeVertical"
          :label="t('heTuning.excludeVertical')"
          :description="t('heTuning.excludeVerticalDesc')"
        />
        <SettingsToggle
          v-model="filterShortHold"
          :label="t('heTuning.filterShortHold')"
          :description="t('heTuning.filterShortHoldDesc')"
        />
      </div>
      <div
        v-if="metrics.socdSuspected"
        class="flex items-start gap-2.5 border-t border-danger/25 bg-danger/10 px-5 py-3.5"
        role="alert"
      >
        <ShieldAlert class="mt-0.5 h-4 w-4 shrink-0 text-danger" aria-hidden="true" />
        <p class="text-[12px] font-medium leading-relaxed text-danger">
          {{ t('heTuning.socdWarning') }}
        </p>
      </div>
      <div
        v-else-if="metrics.lowSampleWarning"
        class="flex items-start gap-2.5 border-t border-warning/30 bg-warning/5 px-5 py-3.5"
      >
        <TriangleAlert class="mt-0.5 h-4 w-4 shrink-0 text-warning" aria-hidden="true" />
        <p class="text-[12px] leading-relaxed text-warning">
          {{ t('heTuning.lowSampleWarning') }}
        </p>
      </div>
    </section>

    <div class="grid items-start gap-5 lg:grid-cols-2">
      <!-- 左侧：磁轴参数表单 -->
      <SettingsCard
        :title="t('heTuning.profileTitle')"
        :description="t('heTuning.profileDesc')"
        :icon="Keyboard"
      >
        <p class="text-[11px] font-semibold uppercase tracking-wide text-fg-muted">
          {{ t('heTuning.required') }}
        </p>
        <div>
          <label :class="labelClass" for="he-keyboard-model">{{ t('heTuning.keyboardModel') }}</label>
          <input
            id="he-keyboard-model"
            :class="inputClass"
            type="text"
            :value="profile.keyboardModel"
            :placeholder="t('heTuning.keyboardModelPlaceholder')"
            @input="updateText('keyboardModel', $event)"
          />
        </div>
        <div class="grid grid-cols-3 gap-3">
          <div>
            <label :class="labelClass" for="he-ap">{{ t('heTuning.apMm') }}</label>
            <input
              id="he-ap"
              :class="numberInputClass"
              type="number"
              min="0"
              step="0.01"
              :value="numberValue('apMm')"
              @input="updateNumber('apMm', $event)"
            />
          </div>
          <div>
            <label :class="labelClass" for="he-rt-up">{{ t('heTuning.rtUpMm') }}</label>
            <input
              id="he-rt-up"
              :class="numberInputClass"
              type="number"
              min="0"
              step="0.01"
              :value="numberValue('rtUpMm')"
              @input="updateNumber('rtUpMm', $event)"
            />
          </div>
          <div>
            <label :class="labelClass" for="he-rt-down">{{ t('heTuning.rtDownMm') }}</label>
            <input
              id="he-rt-down"
              :class="numberInputClass"
              type="number"
              min="0"
              step="0.01"
              :value="numberValue('rtDownMm')"
              @input="updateNumber('rtDownMm', $event)"
            />
          </div>
        </div>

        <p class="pt-1 text-[11px] font-semibold uppercase tracking-wide text-fg-muted">
          {{ t('heTuning.optional') }}
        </p>
        <div>
          <label :class="labelClass" for="he-switch-info">{{ t('heTuning.switchInfo') }}</label>
          <input
            id="he-switch-info"
            :class="inputClass"
            type="text"
            :value="profile.switchInfo"
            :placeholder="t('heTuning.switchInfoPlaceholder')"
            @input="updateText('switchInfo', $event)"
          />
        </div>
        <div>
          <span :class="labelClass">{{ t('heTuning.crt') }}</span>
          <div class="grid grid-cols-3 gap-2" role="radiogroup" :aria-label="t('heTuning.crt')">
            <button
              v-for="option in crtOptions"
              :key="option.value"
              type="button"
              role="radio"
              :aria-checked="profile.crtStatus === option.value"
              class="cursor-pointer rounded-lg border px-3 py-2 text-[12px] font-medium transition-colors duration-200"
              :class="
                profile.crtStatus === option.value
                  ? 'border-accent bg-accent/10 text-accent'
                  : 'border-border bg-surface text-fg-secondary hover:bg-elevated hover:text-fg'
              "
              @click="profile.crtStatus = option.value"
            >
              {{ t(option.labelKey) }}
            </button>
          </div>
        </div>
        <div class="grid grid-cols-2 gap-3">
          <div>
            <label :class="labelClass" for="he-top-deadzone">{{ t('heTuning.topDeadzone') }}</label>
            <input
              id="he-top-deadzone"
              :class="numberInputClass"
              type="number"
              min="0"
              step="0.01"
              :value="numberValue('topDeadzoneMm')"
              @input="updateNumber('topDeadzoneMm', $event)"
            />
          </div>
          <div>
            <label :class="labelClass" for="he-bottom-deadzone">{{ t('heTuning.bottomDeadzone') }}</label>
            <input
              id="he-bottom-deadzone"
              :class="numberInputClass"
              type="number"
              min="0"
              step="0.01"
              :value="numberValue('bottomDeadzoneMm')"
              @input="updateNumber('bottomDeadzoneMm', $event)"
            />
          </div>
        </div>
        <div>
          <label :class="labelClass" for="he-feedback">{{ t('heTuning.userFeedback') }}</label>
          <textarea
            id="he-feedback"
            :class="inputClass"
            rows="3"
            :value="profile.userFeedback"
            :placeholder="t('heTuning.userFeedbackPlaceholder')"
            @input="updateText('userFeedback', $event)"
          />
        </div>
      </SettingsCard>

      <!-- 右侧：指标预览与历史对比 -->
      <div class="space-y-5">
        <SettingsCard
          :title="t('heTuning.metricsTitle')"
          :description="t('heTuning.metricsDesc')"
          :icon="SlidersHorizontal"
        >
          <div class="grid gap-3 sm:grid-cols-2">
            <div
              v-for="card in directionCards"
              :key="card.key"
              class="rounded-lg border border-border-subtle bg-elevated/50 px-4 py-3.5"
            >
              <div class="flex items-baseline justify-between gap-2">
                <p class="text-[13px] font-semibold text-fg">{{ card.label }}</p>
                <p class="text-[11px] tabular-nums text-fg-muted">
                  {{ card.metrics.count }} {{ t('heTuning.samples') }}
                </p>
              </div>
              <p class="mt-2 text-[11px] text-fg-muted">
                {{ t('heTuning.signedP50') }}
                <span class="ml-1 text-[15px] font-semibold tabular-nums text-fg">
                  {{ formatSignedMs(card.metrics.signedDiffP50Ms) }}
                </span>
              </p>
              <dl class="mt-2.5 space-y-1.5 text-[12px]">
                <div class="flex items-baseline justify-between gap-2">
                  <dt class="shrink-0 text-fg-muted">{{ t('heTuning.overlap') }}</dt>
                  <dd class="text-right font-medium tabular-nums text-fg-secondary">
                    {{ overlapText(card.metrics) }}
                  </dd>
                </div>
                <div class="flex items-baseline justify-between gap-2">
                  <dt class="shrink-0 text-fg-muted">{{ t('heTuning.gap') }}</dt>
                  <dd class="text-right font-medium tabular-nums text-fg-secondary">
                    {{ gapText(card.metrics) }}
                  </dd>
                </div>
              </dl>
            </div>
          </div>

          <div class="rounded-lg border border-border-subtle bg-elevated/50 px-4 py-3.5">
            <p class="text-[12px] font-semibold text-fg">{{ t('heTuning.diffTitle') }}</p>
            <p v-if="diff.isFirstRound" class="mt-1.5 text-[12px] text-fg-muted">
              {{ t('heTuning.noPrevious') }}
            </p>
            <ul v-else class="mt-1.5 space-y-1 text-[12px] leading-relaxed text-fg-secondary">
              <li v-for="line in diff.lines" :key="line" class="tabular-nums">{{ line }}</li>
            </ul>
          </div>
        </SettingsCard>

        <SettingsCard :title="t('heTuning.historyTitle')" :icon="History">
          <template #default>
            <p v-if="historyReversed.length === 0" class="text-[12px] text-fg-muted">
              {{ t('heTuning.historyEmpty') }}
            </p>
            <ul v-else class="divide-y divide-border-subtle">
              <li
                v-for="item in historyReversed"
                :key="item.sessionId"
                class="flex items-baseline justify-between gap-3 py-2 text-[12px]"
              >
                <span class="font-medium text-fg">
                  {{ t('heTuning.round', { n: item.roundIndex }) }}
                  <span class="ml-1.5 font-normal text-fg-muted">{{ historyDate(item.createdAtIso) }}</span>
                </span>
                <span class="tabular-nums text-fg-secondary">
                  {{ item.metrics.sampleCount }} {{ t('heTuning.samples') }}
                  · {{ item.metrics.perfectStopRate.toFixed(1) }}%
                  <span v-if="item.profile.keyboardModel" class="text-fg-muted">
                    · {{ item.profile.keyboardModel }}
                  </span>
                </span>
              </li>
            </ul>
            <button
              v-if="historyReversed.length > 0"
              type="button"
              class="inline-flex cursor-pointer items-center gap-1.5 rounded-lg border px-3 py-1.5 text-[12px] font-medium transition-colors duration-200"
              :class="
                clearConfirming
                  ? 'border-danger/40 bg-danger/10 text-danger'
                  : 'border-border text-fg-secondary hover:bg-elevated hover:text-fg'
              "
              @click="onClearHistory"
            >
              <Trash2 class="size-3.5" aria-hidden="true" />
              {{ clearConfirming ? t('heTuning.clearHistoryConfirm') : t('heTuning.clearHistory') }}
            </button>
          </template>
        </SettingsCard>
      </div>
    </div>

    <!-- 底部操作与预览 -->
    <section class="overflow-hidden rounded-lg border border-border bg-surface shadow-sm">
      <div class="flex flex-wrap items-center gap-3 px-5 py-4">
        <button
          type="button"
          class="inline-flex cursor-pointer items-center gap-2 rounded-lg bg-accent px-4 py-2.5 text-[13px] font-semibold text-white transition-[background-color,scale] duration-150 hover:bg-accent-hover active:scale-[0.96]"
          @click="session.copyPrompt()"
        >
          <ClipboardCopy class="size-4" aria-hidden="true" />
          {{ t('heTuning.copyPrompt') }}
        </button>
        <button
          type="button"
          class="inline-flex cursor-pointer items-center gap-2 rounded-lg border border-border px-4 py-2.5 text-[13px] font-medium text-fg-secondary transition-[background-color,color,scale] duration-150 hover:bg-elevated hover:text-fg active:scale-[0.96]"
          @click="session.downloadMarkdown()"
        >
          <Download class="size-4" aria-hidden="true" />
          {{ t('heTuning.downloadMarkdown') }}
        </button>
        <button
          type="button"
          class="ml-auto inline-flex cursor-pointer items-center gap-1.5 rounded-lg px-3 py-2 text-[12px] font-medium text-fg-secondary transition-colors duration-200 hover:bg-elevated hover:text-fg"
          :aria-expanded="previewOpen"
          @click="previewOpen = !previewOpen"
        >
          {{ t('heTuning.previewPrompt') }}
          <ChevronDown
            class="size-3.5 transition-transform duration-200"
            :class="previewOpen ? 'rotate-180' : ''"
            aria-hidden="true"
          />
        </button>
      </div>
      <div v-if="previewOpen" class="border-t border-border-subtle px-5 py-4">
        <pre
          class="max-h-96 overflow-auto whitespace-pre-wrap rounded-lg border border-border-subtle bg-base px-4 py-3.5 text-[12px] leading-relaxed text-fg-secondary"
        >{{ previewMarkdown }}</pre>
      </div>
    </section>
  </div>
</template>
