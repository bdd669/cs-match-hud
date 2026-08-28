<script setup lang="ts">
import { computed, onMounted, ref } from 'vue';
import {
  BarChart3,
  ChartSpline,
  Check,
  CircleStop,
  Eraser,
  Eye,
  Keyboard,
  BookOpen,
  LayoutDashboard,
  Loader2,
  MousePointer2,
  Play,
  Settings2,
} from 'lucide-vue-next';
import type { BindingRole } from '@core/counter-strafing/types';
import {
  clampHudBackgroundColor,
  clampRecoilTraceStrokeColor,
  clampRecoilTraceStrokeWidth,
  DEFAULT_RECOIL_TRACE_STROKE_COLOR,
  RECOIL_TRACE_STROKE_WIDTH_MAX,
  RECOIL_TRACE_STROKE_WIDTH_MIN,
} from '@core/counter-strafing/hudDisplay';
import RecoilTraceChart from '../components/counter-strafing/RecoilTraceChart.vue';
import RecoilTraceDataGuide from '../components/counter-strafing/RecoilTraceDataGuide.vue';
import HudBackgroundColorField from '../components/counter-strafing/HudBackgroundColorField.vue';
import SettingsCard from '../components/settings/SettingsCard.vue';
import { recoilTraceSession } from '../composables/useRecoilTraceSession';
import { useCounterStrafing } from '../composables/useCounterStrafing';
import { showToast } from '../composables/useCopyFeedback';
import { useHudEnvironmentState } from '../composables/useHudEnvironmentState';
import type { useGameBarWidget } from '../composables/useGameBarWidget';
import { localize as l, localizeErrorMessage } from '../i18n';

defineProps<{
  visible?: boolean;
  entryHudId?: string;
  widget: ReturnType<typeof useGameBarWidget>;
}>();

const emit = defineEmits<{
  openHudDisplaySettings: [];
  openHudLayoutSettings: [];
}>();

type Tab = 'overview' | 'statistics' | 'input' | 'hud' | 'guide';

const cs = useCounterStrafing();
const environment = useHudEnvironmentState();
const activeTab = ref<Tab>('overview');
const recoil = computed(() => recoilTraceSession.snapshot.value);
const displayedTrace = computed(() => recoil.value?.liveTrace ?? recoil.value?.lastTrace ?? null);
const recording = recoilTraceSession.listening;
const busy = recoilTraceSession.busy;
const clearBusy = recoilTraceSession.clearBusy;
const error = recoilTraceSession.error;
const fireRole: BindingRole = 'fire';
onMounted(() => void recoilTraceSession.initialize());

const tabs = computed(() => [
  { id: 'overview' as const, label: l('记录面板', 'Recorder'), icon: LayoutDashboard },
  { id: 'statistics' as const, label: l('轨迹统计', 'Trace statistics'), icon: BarChart3 },
  { id: 'input' as const, label: l('开火绑定', 'Fire binding'), icon: Keyboard },
  { id: 'hud' as const, label: l('HUD 设置', 'HUD settings'), icon: Settings2 },
  { id: 'guide' as const, label: l('说明', 'Guide'), icon: BookOpen },
]);

const activeMeta = computed(() => tabs.value.find((tab) => tab.id === activeTab.value)!);
const sourceLabel = computed(() => (
  recoil.value?.inputOnly === false
    ? l('GSI 辅助确认', 'GSI assisted')
    : l('仅输入推算', 'Input-only estimate')
));
const recorderHint = computed(() => {
  if (!recording.value) return l('记录器已停止', 'Recorder stopped');
  if ((recoil.value.inputDiagnostics?.receivedEvents ?? 0) === 0) return l('未收到 Raw Input，请检查管理员权限', 'No Raw Input received; check administrator permissions');
  if (recoil.value?.contextAllowed === false) return l('当前未检测到可记录的 CS2 前台对局；切回游戏后会自动开始采集', 'No recordable foreground CS2 match is detected; capture resumes automatically in game');
  if (recoil.value?.active) return l('正在采集本次开火输入', 'Capturing the current firing segment');
  if (recoil.value?.invalidReason) return recoil.value.invalidReason;
  return cs.settings.value.gsiEnhancementEnabled
    ? l('等待 CS2 前台中的开火输入', 'Waiting for fire input while CS2 is foreground')
    : l('等待开火输入', 'Waiting for fire input');
});
const headerDesc = computed(() =>
  activeTab.value === 'guide'
    ? l('压枪轨迹的功能说明与指标释义', 'How recoil traces and their metrics work')
    : recorderHint.value,
);

function bindingLabel(): string {
  return cs.settings.value.keyMap.fire.label;
}

async function toggleRecording() {
  try {
    if (recording.value) {
      await recoilTraceSession.stop();
      return;
    }
    if (!environment.hudHost.value) {
      environment.requestDisplayModeDialog();
      return;
    }
    await recoilTraceSession.start(environment.hudHost.value === 'desktopOverlay');
  } catch (cause) {
    showToast(localizeErrorMessage(cause), 'error');
  }
}

async function clearStatistics() {
  try {
    await recoilTraceSession.clear();
    showToast(l('压枪轨迹统计已清空', 'Recoil trace statistics cleared'));
  } catch (cause) {
    showToast(localizeErrorMessage(cause), 'error');
  }
}

function toggleFireCapture() {
  if (cs.snapshot.value.capturingBinding === fireRole) cs.cancelCapture();
  else cs.beginCapture(fireRole);
}

function setHudVisible(visible: boolean) {
  void cs.applySettings({ recoilTraceHudVisible: visible });
}

function setTraceScale(value: number) {
  void cs.applySettings(
    { recoilTraceCountsPerPixel: Math.min(64, Math.max(2, value)) },
    { debounceMs: 120 },
  );
}

function setTraceStrokeWidth(value: number) {
  void cs.applySettings(
    { recoilTraceStrokeWidth: clampRecoilTraceStrokeWidth(value) },
    { debounceMs: 120 },
  );
}

function setTraceStrokeColor(value: string) {
  void cs.applySettings(
    { recoilTraceStrokeColor: clampRecoilTraceStrokeColor(value) },
    { debounceMs: 120 },
  );
}

function setHudBackgroundColor(value: string) {
  void cs.applySettings(
    { recoilTraceHudBackgroundColor: clampHudBackgroundColor(value) },
    { debounceMs: 120 },
  );
}

const TRACE_COLOR_PRESETS = computed(() => [
  { color: DEFAULT_RECOIL_TRACE_STROKE_COLOR, label: l('默认青', 'Default cyan') },
  { color: '#38BDF8', label: l('天蓝', 'Sky') },
  { color: '#7DD3FC', label: l('浅青', 'Ice') },
  { color: '#F8FAFC', label: l('白', 'White') },
  { color: '#FBBF24', label: l('琥珀', 'Amber') },
  { color: '#FB7185', label: l('玫红', 'Rose') },
  { color: '#C4B5FD', label: l('淡紫', 'Violet') },
]);
const selectedTraceColor = computed(() =>
  TRACE_COLOR_PRESETS.value.find((preset) => preset.color === cs.settings.value.recoilTraceStrokeColor) ?? null,
);
</script>

<template>
  <div class="flex h-full min-h-0 bg-base">
    <aside class="flex w-55 shrink-0 flex-col border-r border-border bg-surface" :aria-label="l('压枪轨迹导航', 'Recoil trace navigation')">
      <div class="border-b border-border px-4 py-4">
        <div class="flex items-center gap-2.5">
          <div class="flex size-8 items-center justify-center rounded-lg bg-amber-500/12 text-amber-600">
            <ChartSpline class="size-4" aria-hidden="true" />
          </div>
          <div class="min-w-0">
            <h1 class="truncate text-[14px] font-semibold text-fg">{{ l('压枪轨迹', 'Recoil trace') }}</h1>
            <p class="mt-0.5 text-[10px] text-fg-muted">{{ l('独立记录与统计', 'Independent recorder') }}</p>
          </div>
        </div>
      </div>

      <nav class="flex-1 space-y-1 overflow-y-auto p-3">
        <button
          v-for="tab in tabs"
          :key="tab.id"
          type="button"
          class="flex w-full cursor-pointer items-center gap-3 rounded-lg px-3 py-2.5 text-left transition-colors duration-150"
          :class="activeTab === tab.id ? 'bg-accent/10 text-accent' : 'text-fg-secondary hover:bg-elevated hover:text-fg'"
          @click="activeTab = tab.id"
        >
          <component :is="tab.icon" class="size-4 shrink-0" aria-hidden="true" />
          <span class="text-[13px] font-medium">{{ tab.label }}</span>
        </button>
      </nav>

      <div class="border-t border-border p-3">
        <button
          type="button"
          class="inline-flex h-10 w-full cursor-pointer items-center justify-center gap-2 rounded-lg text-[12px] font-semibold transition-[background-color,color,scale] duration-150 active:scale-[0.96] disabled:cursor-not-allowed disabled:opacity-50"
          :class="recording ? 'border border-danger/25 bg-danger/10 text-danger hover:bg-danger/15' : 'bg-accent text-white hover:bg-accent-hover'"
          :disabled="busy"
          @click="toggleRecording"
        >
          <Loader2 v-if="busy" class="size-3.5 animate-spin" aria-hidden="true" />
          <CircleStop v-else-if="recording" class="size-3.5" aria-hidden="true" />
          <Play v-else class="size-3.5 fill-current" aria-hidden="true" />
          {{ recording ? l('停止记录', 'Stop recording') : l('开始记录', 'Start recording') }}
        </button>
      </div>
    </aside>

    <div class="min-h-0 min-w-0 flex-1 overflow-y-auto">
      <header class="sticky top-0 z-10 border-b border-border bg-base/90 px-6 py-5 backdrop-blur-sm">
        <div class="flex flex-wrap items-center justify-between gap-3">
          <div>
            <h2 class="text-[18px] font-semibold text-fg">{{ activeMeta.label }}</h2>
            <p class="mt-1 text-[12px] text-fg-muted">{{ headerDesc }}</p>
          </div>
          <span class="rounded-md border border-border bg-surface px-2.5 py-1.5 text-[10px] font-medium" :class="recording ? 'text-success' : 'text-fg-muted'">
            {{ sourceLabel }}
          </span>
        </div>
      </header>

      <div class="mx-auto w-full max-w-5xl space-y-5 px-6 py-6">
        <div v-if="error" class="rounded-lg border border-danger/20 bg-danger/5 px-4 py-3 text-[12px] text-danger">{{ error }}</div>

        <template v-if="activeTab === 'overview'">
          <section class="overflow-hidden rounded-lg border border-border bg-slate-950 shadow-sm">
            <div class="flex items-center justify-between border-b border-white/8 px-4 py-3 text-white">
              <div>
                <p class="text-[12px] font-semibold">{{ l('鼠标按下至松开的原始路径', 'Raw path from mouse press to release') }}</p>
                <p class="mt-0.5 text-[10px] text-white/45">{{ l('原始鼠标计数，不代表弹着点或真实弹道', 'Raw mouse counts, not bullet impacts or the real trajectory') }}</p>
              </div>
              <span class="text-[10px] tabular-nums text-white/50">{{ recoil?.sessionSampleCount ?? 0 }} {{ l('次完整输入段', 'segments') }}</span>
            </div>
            <div class="h-84 p-4">
              <RecoilTraceChart
                :trace="displayedTrace"
                :average="recoil?.averageTrace ?? []"
                :samples="recoil?.recentTraces ?? []"
                :counts-per-pixel="cs.settings.value.recoilTraceCountsPerPixel"
                :stroke-width="cs.settings.value.recoilTraceStrokeWidth"
                :stroke-color="cs.settings.value.recoilTraceStrokeColor"
              />
            </div>
          </section>

          <div class="grid gap-3 sm:grid-cols-2 lg:grid-cols-4">
            <div v-for="item in [
              [l('会话样本', 'Session samples'), recoil?.sessionSampleCount ?? 0],
              [l('水平离散', 'Horizontal spread'), `${Math.round(recoil?.horizontalDispersion ?? 0)} raw`],
              [l('纵向补偿', 'Vertical input'), `${Math.round(recoil?.verticalCompensation ?? 0)} raw`],
              [l('重复性', 'Repeatability'), `${Math.round((recoil?.repeatability ?? 0) * 100)}%`],
            ]" :key="item[0]" class="rounded-lg border border-border bg-surface px-4 py-3 shadow-sm">
              <p class="text-[10px] text-fg-muted">{{ item[0] }}</p>
              <p class="mt-1 text-[18px] font-semibold tabular-nums text-fg">{{ item[1] }}</p>
            </div>
          </div>
        </template>

        <SettingsCard
          v-else-if="activeTab === 'statistics'"
          :title="l('本次会话轨迹', 'Session traces')"
          :description="l('平均轨迹合并本次会话中所有完整且未损坏的鼠标输入段', 'The average combines every complete, undamaged mouse-input segment in this session')"
          :icon="BarChart3"
        >
          <div v-if="recoil?.recentTraces.length" class="overflow-hidden rounded-lg border border-border">
            <div v-for="(record, index) in [...recoil.recentTraces].reverse()" :key="record.timestampMs" class="grid grid-cols-[1fr_auto_auto] items-center gap-3 border-b border-border-subtle px-3.5 py-3 last:border-b-0">
              <div class="min-w-0">
                <p class="truncate text-[12px] font-medium text-fg">#{{ recoil.recentTraces.length - index }}</p>
                <p class="mt-0.5 text-[10px] text-fg-muted">
                  {{ record.inputOnly ? l('仅输入推算', 'Input only') : l('GSI 辅助尾段确认', 'GSI tail confirmation') }}
                  <span v-if="(record.trimmedTailMs ?? 0) > 0.5">
                    · {{ l(`已裁剪 ${Math.round(record.trimmedTailMs ?? 0)} ms`, `Trimmed ${Math.round(record.trimmedTailMs ?? 0)} ms`) }}
                  </span>
                </p>
              </div>
              <span class="text-[11px] tabular-nums text-fg-secondary">{{ Math.round(record.durationMs) }} ms</span>
              <span class="text-[11px] tabular-nums text-fg-secondary">{{ Math.round(record.totalX) }}, {{ Math.round(record.totalY) }}</span>
            </div>
          </div>
          <div v-else class="flex min-h-32 flex-col items-center justify-center rounded-lg border border-dashed border-border text-center">
            <MousePointer2 class="size-5 text-fg-muted" aria-hidden="true" />
            <p class="mt-2 text-[12px] text-fg-muted">{{ l('完成一次按下并松开开火键的输入段后显示', 'Complete one fire press-and-release segment to see it here') }}</p>
          </div>
          <button type="button" class="inline-flex h-9 items-center gap-2 rounded-lg border border-danger/25 bg-danger/5 px-3 text-[11px] font-medium text-danger hover:bg-danger/10 disabled:opacity-40" :disabled="!recoil?.sessionSampleCount || clearBusy" @click="clearStatistics">
            <Loader2 v-if="clearBusy" class="size-3.5 animate-spin" />
            <Eraser v-else class="size-3.5" />
            {{ l('清空压枪轨迹统计', 'Clear recoil statistics') }}
          </button>
        </SettingsCard>

        <SettingsCard
          v-else-if="activeTab === 'input'"
          :title="l('开火输入', 'Fire input')"
          :description="l('该页面只配置压枪轨迹的触发键；采集仍复用全局唯一 Raw Input 监听', 'This page configures the recoil trigger while keeping the single shared Raw Input listener')"
          :icon="Keyboard"
        >
          <button type="button" class="flex min-h-14 w-full items-center justify-between rounded-lg border px-4 text-left transition-colors" :class="cs.snapshot.value.capturingBinding === fireRole ? 'border-accent bg-accent/8' : 'border-border bg-elevated/30 hover:bg-elevated'" :disabled="cs.busy.value" @click="toggleFireCapture">
            <span>
              <span class="block text-[12px] font-medium text-fg">{{ l('开火键', 'Fire binding') }}</span>
              <span class="mt-0.5 block text-[10px] text-fg-muted">{{ l('按下开始，松开后完成一个轨迹样本', 'Press to start and release to complete a trace') }}</span>
            </span>
            <span class="rounded-md border border-border bg-base px-2.5 py-1.5 text-[11px] font-semibold text-fg">
              {{ cs.snapshot.value.capturingBinding === fireRole ? l('请按键…', 'Press a key…') : bindingLabel() }}
            </span>
          </button>
        </SettingsCard>

        <template v-else-if="activeTab === 'hud'">
          <SettingsCard :title="l('压枪轨迹 HUD', 'Recoil trace HUD')" :description="l('控制本模块悬浮显示；位置和尺寸由全局布局统一管理', 'Control this overlay; position and size are managed in the global layout')" :icon="Eye">
            <label class="block rounded-lg border border-border bg-elevated/30 px-4 py-3">
              <span class="flex items-center justify-between gap-4">
                <span class="text-[12px] font-medium text-fg">{{ l('轨迹比例尺', 'Trace scale') }}</span>
                <span class="text-[11px] tabular-nums text-fg-secondary">{{ cs.settings.value.recoilTraceCountsPerPixel }} raw / px</span>
              </span>
              <input class="mt-3 w-full accent-accent" type="range" min="2" max="64" step="1" :value="cs.settings.value.recoilTraceCountsPerPixel" @input="setTraceScale(Number(($event.target as HTMLInputElement).value))" />
              <span class="mt-1 block text-[10px] text-fg-muted">{{ l('实时、历史、平均和 Widget 轨迹共用同一固定比例', 'Live, history, average, and Widget traces use the same fixed scale') }}</span>
            </label>
            <label class="block rounded-lg border border-border bg-elevated/30 px-4 py-3">
              <span class="flex items-center justify-between gap-4">
                <span class="text-[12px] font-medium text-fg">{{ l('轨迹粗细', 'Trace thickness') }}</span>
                <span class="text-[11px] tabular-nums text-fg-secondary">{{ cs.settings.value.recoilTraceStrokeWidth.toFixed(1) }} px</span>
              </span>
              <input
                class="mt-3 w-full accent-accent"
                type="range"
                :min="RECOIL_TRACE_STROKE_WIDTH_MIN"
                :max="RECOIL_TRACE_STROKE_WIDTH_MAX"
                step="0.1"
                :value="cs.settings.value.recoilTraceStrokeWidth"
                @input="setTraceStrokeWidth(Number(($event.target as HTMLInputElement).value))"
              />
            </label>
            <div class="rounded-lg border border-border bg-elevated/30 px-4 py-3">
              <span class="flex items-center justify-between gap-4">
                <span class="text-[12px] font-medium text-fg">{{ l('轨迹颜色', 'Trace color') }}</span>
                <span class="text-[11px] font-medium tabular-nums text-fg-secondary">{{ cs.settings.value.recoilTraceStrokeColor }}</span>
              </span>
              <div class="mt-3 flex items-center gap-2.5">
                <span
                  class="size-9 shrink-0 rounded-lg border border-black/10 shadow-[0_1px_2px_rgb(0_0_0/0.08)]"
                  :style="{ backgroundColor: cs.settings.value.recoilTraceStrokeColor }"
                  aria-hidden="true"
                />
                <span class="min-w-0">
                  <span class="block text-[10px] font-medium text-fg">{{ l('当前', 'Current') }}</span>
                  <span class="mt-0.5 block text-[10px] text-fg-muted">{{ selectedTraceColor?.label ?? l('自定义', 'Custom') }}</span>
                </span>
              </div>
              <span class="mt-3 block text-[10px] font-medium text-fg-muted">{{ l('预设', 'Presets') }}</span>
              <div class="mt-1.5 flex flex-wrap items-center gap-1">
                <button
                  v-for="preset in TRACE_COLOR_PRESETS"
                  :key="preset.color"
                  type="button"
                  class="relative inline-flex size-10 items-center justify-center rounded-lg transition-[background-color,scale] duration-150 hover:bg-elevated/80 active:scale-[0.96]"
                  :class="cs.settings.value.recoilTraceStrokeColor === preset.color ? 'bg-accent/10' : ''"
                  :aria-label="preset.label"
                  :aria-pressed="cs.settings.value.recoilTraceStrokeColor === preset.color"
                  @click="setTraceStrokeColor(preset.color)"
                >
                  <span class="relative size-7 overflow-hidden rounded-full border border-black/10 shadow-sm" :style="{ backgroundColor: preset.color }">
                    <span
                      v-if="cs.settings.value.recoilTraceStrokeColor === preset.color"
                      class="absolute inset-0 flex items-center justify-center bg-black/25"
                    >
                      <Check class="size-3.5 text-white drop-shadow-sm" aria-hidden="true" />
                    </span>
                  </span>
                </button>
              </div>
              <label class="mt-2 flex min-h-10 cursor-pointer items-center gap-2.5 rounded-lg px-1 transition-colors duration-150 hover:bg-elevated/60">
                <span class="relative inline-flex size-7 shrink-0 overflow-hidden rounded-md border border-black/10 shadow-sm">
                  <input
                    class="absolute inset-0 cursor-pointer opacity-0"
                    type="color"
                    :value="cs.settings.value.recoilTraceStrokeColor"
                    :aria-label="l('自定义轨迹颜色', 'Custom trace color')"
                    @input="setTraceStrokeColor(($event.target as HTMLInputElement).value)"
                  />
                  <span class="block size-full" :style="{ backgroundColor: cs.settings.value.recoilTraceStrokeColor }" />
                </span>
                <span class="min-w-0">
                  <span class="block text-[11px] font-medium text-fg">{{ l('自定义颜色', 'Custom color') }}</span>
                  <span class="mt-0.5 block text-[10px] text-fg-muted">{{ l('打开系统取色器', 'Open the system color picker') }}</span>
                </span>
              </label>
              <span class="mt-2 block text-[10px] text-fg-muted">{{ l('桌面 HUD、Game Bar 与记录面板共用同一颜色和粗细', 'Desktop HUD, Game Bar, and the recorder share the same color and thickness') }}</span>
            </div>
            <div class="rounded-lg border border-border bg-elevated/30 px-4 py-3">
              <HudBackgroundColorField
                :model-value="cs.settings.value.recoilTraceHudBackgroundColor"
                :label="l('自定义背景颜色', 'Custom background color')"
                :description="l('默认全透明。桌面悬浮窗与 Game Bar 共用。', 'Fully transparent by default. Shared by the desktop overlay and Game Bar.')"
                @update:model-value="setHudBackgroundColor"
              />
            </div>
            <label class="flex min-h-14 items-center justify-between gap-4 rounded-lg border border-border bg-elevated/30 px-4">
              <span>
                <span class="block text-[12px] font-medium text-fg">{{ l('记录时显示 HUD', 'Show HUD while recording') }}</span>
                <span class="mt-0.5 block text-[10px] text-fg-muted">{{ environment.hudHost.value === 'gameBarWidget' ? 'Game Bar Widget' : l('独立桌面悬浮窗', 'Independent desktop overlay') }}</span>
              </span>
              <input class="size-4 accent-accent" type="checkbox" :checked="cs.settings.value.recoilTraceHudVisible" @change="setHudVisible(($event.target as HTMLInputElement).checked)" />
            </label>
            <div class="grid gap-2 sm:grid-cols-2">
              <button type="button" class="inline-flex h-10 items-center justify-center gap-2 rounded-lg border border-border bg-surface text-[11px] font-medium text-fg-secondary transition-[background-color,color,scale] duration-150 hover:bg-elevated hover:text-fg active:scale-[0.96]" @click="emit('openHudLayoutSettings')">
                <LayoutDashboard class="size-4" />
                {{ l('HUD 布局', 'HUD layout') }}
              </button>
              <button type="button" class="inline-flex h-10 items-center justify-center gap-2 rounded-lg border border-border bg-surface text-[11px] font-medium text-fg-secondary transition-[background-color,color,scale] duration-150 hover:bg-elevated hover:text-fg active:scale-[0.96]" @click="emit('openHudDisplaySettings')">
                <Eye class="size-4" />
                {{ l('显示模式设置', 'Display mode settings') }}
              </button>
            </div>
          </SettingsCard>
        </template>

        <RecoilTraceDataGuide v-else />
      </div>
    </div>
  </div>
</template>
