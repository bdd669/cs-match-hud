<script setup lang="ts">
import { computed, onMounted, ref } from 'vue';
import {
  BarChart3,
  CircleStop,
  Eraser,
  Eye,
  Gauge,
  Keyboard,
  BookOpen,
  LayoutDashboard,
  Loader2,
  Play,
  Settings2,
  MoveHorizontal,
} from 'lucide-vue-next';
import {
  airCurrentCoordinationRate,
  airRecordCoordinationRate,
  airSessionCoordinationRate,
  type AirStrafeSyncRecord,
  type AirStrafeSyncSnapshot,
  type BindingRole,
} from '@core/counter-strafing/types';
import { clampHudBackgroundColor } from '@core/counter-strafing/hudDisplay';
import AirStrafeSyncDataGuide from '../components/counter-strafing/AirStrafeSyncDataGuide.vue';
import AirStrafeSyncMeter from '../components/counter-strafing/AirStrafeSyncMeter.vue';
import HudBackgroundColorField from '../components/counter-strafing/HudBackgroundColorField.vue';
import SettingsCard from '../components/settings/SettingsCard.vue';
import { airStrafeSyncSession } from '../composables/useAirStrafeSyncSession';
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

const EMPTY: AirStrafeSyncSnapshot = {
  modelVersion: 2,
  revision: 0,
  listening: false,
  active: false,
  inputOnly: true,
  currentSyncRate: 0,
  currentCoordinationRate: 0,
  currentCoverageRate: 0,
  currentAccelCount: 0,
  elapsedMs: 0,
  inferredWindowMs: 755,
  directionState: 'idle',
  lastRecord: null,
  sessionSyncRate: 0,
  sessionCoordinationRate: 0,
  sessionCoverageRate: 0,
  sessionAccelCount: 0,
  validJumpCount: 0,
  droppedInputEvents: 0,
  recentRecords: [],
};

const cs = useCounterStrafing();
const environment = useHudEnvironmentState();
const activeTab = ref<Tab>('overview');
const airSync = computed(() => airStrafeSyncSession.snapshot.value ?? EMPTY);
const currentCoordination = computed(() => airCurrentCoordinationRate(airSync.value));
const sessionCoordination = computed(() => airSessionCoordinationRate(airSync.value));
const recording = airStrafeSyncSession.listening;
const busy = airStrafeSyncSession.busy;
const clearBusy = airStrafeSyncSession.clearBusy;
const error = airStrafeSyncSession.error;
const bindingRoles: BindingRole[] = ['left', 'right', 'jumpPrimary', 'jumpSecondary'];
onMounted(() => void airStrafeSyncSession.initialize());

const tabs = computed(() => [
  { id: 'overview' as const, label: l('同步面板', 'Sync recorder'), icon: LayoutDashboard },
  { id: 'statistics' as const, label: l('跳跃统计', 'Jump statistics'), icon: BarChart3 },
  { id: 'input' as const, label: l('输入设置', 'Input settings'), icon: Keyboard },
  { id: 'hud' as const, label: l('HUD 设置', 'HUD settings'), icon: Settings2 },
  { id: 'guide' as const, label: l('说明', 'Guide'), icon: BookOpen },
]);

const activeMeta = computed(() => tabs.value.find((tab) => tab.id === activeTab.value)!);
const sourceLabel = computed(() => airSync.value.inputOnly
  ? l('仅输入推算', 'Input-only estimate')
  : l('GSI 辅助确认', 'GSI assisted'));
const recorderHint = computed(() => {
  if (!recording.value) return l('记录器已停止', 'Recorder stopped');
  if ((airSync.value.inputDiagnostics?.receivedEvents ?? 0) === 0) return l('未收到 Raw Input，请检查管理员权限', 'No Raw Input received; check administrator permissions');
  if (airSync.value.contextAllowed === false) return l('当前未检测到可记录的 CS2 前台对局；切回游戏后会自动开始采集', 'No recordable foreground CS2 match is detected; capture resumes automatically in game');
  if (airSync.value.active) return l('正在推算本次空中输入窗口', 'Scoring the current inferred air window');
  return '';
});
const headerDesc = computed(() =>
  activeTab.value === 'guide'
    ? l('空中加速同步率的功能说明与指标释义', 'How air acceleration sync and its metrics work')
    : recorderHint.value,
);

const roleLabels = computed<Record<BindingRole, string>>(() => ({
  forward: l('前进', 'Forward'),
  back: l('后退', 'Back'),
  left: l('左移 / A', 'Move left / A'),
  right: l('右移 / D', 'Move right / D'),
  crouch: l('蹲下', 'Crouch'),
  fire: l('开火', 'Fire'),
  jumpPrimary: l('跳跃主绑定', 'Primary jump'),
  jumpSecondary: l('跳跃副绑定', 'Secondary jump'),
}));

function bindingLabel(role: BindingRole): string {
  return cs.settings.value.keyMap[role].label;
}

function formatRate(rate: number | null | undefined): string {
  return rate == null || !Number.isFinite(rate) ? '—' : `${Math.round(rate * 100)}%`;
}

function formatSwitchOffset(record: AirStrafeSyncRecord): string {
  if (!record.switchSampleCount || record.switchOffsetMs == null) return '—';
  const rounded = Math.round(record.switchOffsetMs);
  return `${rounded > 0 ? '+' : ''}${rounded} ms`;
}

function formatSwitchError(record: AirStrafeSyncRecord): string {
  if (record.modelVersion === 2 && !record.switchSampleCount) return '—';
  return `${Math.round(record.switchErrorMs)} ms`;
}

async function toggleRecording() {
  try {
    if (recording.value) {
      await airStrafeSyncSession.stop();
      return;
    }
    if (!environment.hudHost.value) {
      environment.requestDisplayModeDialog();
      return;
    }
    await airStrafeSyncSession.start(environment.hudHost.value === 'desktopOverlay');
  } catch (cause) {
    showToast(localizeErrorMessage(cause), 'error');
  }
}

async function clearStatistics() {
  try {
    await airStrafeSyncSession.clear();
    showToast(l('同步率统计已清空', 'Air sync statistics cleared'));
  } catch (cause) {
    showToast(localizeErrorMessage(cause), 'error');
  }
}

function toggleCapture(role: BindingRole) {
  if (cs.snapshot.value.capturingBinding === role) cs.cancelCapture();
  else cs.beginCapture(role);
}

function patchNumber(key: 'airSyncWindowMs' | 'airSyncNoiseThreshold', raw: string) {
  const value = Number(raw);
  if (!Number.isFinite(value)) return;
  cs.patchNumberSetting(key, String(key === 'airSyncNoiseThreshold' ? Math.max(2, value) : value));
}

function setHudVisible(visible: boolean) {
  void cs.applySettings({ airStrafeSyncHudVisible: visible });
}

function setHudBackgroundColor(value: string) {
  void cs.applySettings(
    { airStrafeSyncHudBackgroundColor: clampHudBackgroundColor(value) },
    { debounceMs: 120 },
  );
}
</script>

<template>
  <div class="flex h-full min-h-0 bg-base">
    <aside class="flex w-55 shrink-0 flex-col border-r border-border bg-surface" :aria-label="l('同步率导航', 'Air sync navigation')">
      <div class="border-b border-border px-4 py-4">
        <div class="flex items-center gap-2.5">
          <div class="flex size-8 items-center justify-center rounded-lg bg-violet-500/12 text-violet-600">
            <MoveHorizontal class="size-4" aria-hidden="true" />
          </div>
          <div class="min-w-0">
            <h1 class="truncate text-[14px] font-semibold text-fg">{{ l('空中加速同步率', 'Air acceleration sync') }}</h1>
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
            <p v-if="headerDesc" class="mt-1 text-[12px] text-fg-muted">{{ headerDesc }}</p>
          </div>
          <span class="rounded-md border border-border bg-surface px-2.5 py-1.5 text-[10px] font-medium" :class="recording ? 'text-success' : 'text-fg-muted'">{{ sourceLabel }}</span>
        </div>
      </header>

      <div class="mx-auto w-full max-w-5xl space-y-5 px-6 py-6">
        <div v-if="error" class="rounded-lg border border-danger/20 bg-danger/5 px-4 py-3 text-[12px] text-danger">{{ error }}</div>

        <template v-if="activeTab === 'overview'">
          <section class="grid min-h-84 overflow-hidden rounded-lg border border-border bg-slate-950 shadow-sm md:grid-cols-[minmax(0,1.25fr)_minmax(17rem,.75fr)]">
            <div class="flex items-center justify-center px-5 py-8">
              <AirStrafeSyncMeter class="h-24 w-full max-w-80" :snapshot="airSync" />
            </div>
            <div class="border-t border-white/8 px-5 py-5 text-white md:border-l md:border-t-0">
              <p class="text-[11px] font-semibold text-white/80">{{ l('纯输入协调代理', 'Input coordination proxy') }}</p>
              <div class="mt-4 space-y-3 text-[11px] leading-relaxed text-white/62">
                <p>{{ l('左转只按 A、右转只按 D 记为协调。24ms 滚动滤波抑制微抖，A/D 会按当前空中输入点亮。', 'A left turn with A only, or a right turn with D only, counts as coordinated. A 24ms rolling filter suppresses micro-jitter while A/D reflect the current input.') }}</p>
                <p>{{ l('中间大数字是有效转向内的协调率；推算有效率还会把没有明确转向的窗口时间计入分母。两者都是 Raw Input 代理，不是社区服基于速度增益计算的真值 Sync。', 'The center number is coordination during valid turns. Estimated effectiveness also includes window time without a clear turn. Both are Raw Input proxies, not server truth Sync computed from velocity gain.') }}</p>
              </div>
              <div class="mt-5 grid grid-cols-2 gap-3 text-[10px] tabular-nums text-white/50">
                <div>
                  <p>{{ l('本次加速', 'This jump accels') }}</p>
                  <p class="mt-1 text-[16px] font-semibold text-white">{{ airSync.currentAccelCount }}</p>
                </div>
                <div>
                  <p>{{ l('本次协调率', 'Jump coordination') }}</p>
                  <p class="mt-1 text-[16px] font-semibold text-white">{{ formatRate(currentCoordination) }}</p>
                </div>
                <div>
                  <p>{{ l('有效转向覆盖', 'Turn coverage') }}</p>
                  <p class="mt-1 text-[16px] font-semibold text-white">{{ Math.round(airSync.currentCoverageRate * 100) }}%</p>
                </div>
                <div>
                  <p>{{ l('推算有效率', 'Estimated effective') }}</p>
                  <p class="mt-1 text-[16px] font-semibold text-white">{{ Math.round(airSync.currentSyncRate * 100) }}%</p>
                </div>
              </div>
            </div>
          </section>

          <div class="grid gap-3 sm:grid-cols-2 lg:grid-cols-5">
            <div v-for="item in [
              [l('有效跳跃', 'Rated jumps'), airSync.validJumpCount],
              [l('会话协调率', 'Session coordination'), formatRate(sessionCoordination)],
              [l('会话推算有效率', 'Session estimated effective'), `${Math.round(airSync.sessionSyncRate * 100)}%`],
              [l('加速次数', 'Accels'), airSync.sessionAccelCount],
              [l('会话覆盖率', 'Session coverage'), `${Math.round(airSync.sessionCoverageRate * 100)}%`],
            ]" :key="item[0]" class="rounded-lg border border-border bg-surface px-4 py-3 shadow-sm">
              <p class="text-[10px] text-fg-muted">{{ item[0] }}</p>
              <p class="mt-1 text-[18px] font-semibold tabular-nums text-fg">{{ item[1] }}</p>
            </div>
          </div>
        </template>

        <SettingsCard v-else-if="activeTab === 'statistics'" :title="l('最近跳跃', 'Recent jumps')" :description="l('覆盖率不足 15% 或有效转向不足 100ms 的跳跃保留记录，但不计入会话平均', 'Jumps below 15% coverage or 100ms of valid turning remain visible but are excluded from the session average')" :icon="BarChart3">
          <div v-if="airSync.recentRecords.length" class="overflow-hidden rounded-lg border border-border">
            <div v-for="(record, index) in [...airSync.recentRecords].reverse()" :key="record.timestampMs" class="border-b border-border-subtle px-3.5 py-3 last:border-b-0">
              <div class="flex flex-wrap items-center justify-between gap-3">
                <div class="min-w-44 flex-1">
                  <p class="text-[12px] font-medium" :class="record.rated ? 'text-fg' : 'text-warning'">#{{ airSync.recentRecords.length - index }} · {{ record.rated ? l('有效评分', 'Rated') : l('未评分', 'Unrated') }}</p>
                  <p class="mt-0.5 max-w-72 truncate text-[10px] text-fg-muted">{{ record.invalidReason ?? l('Raw Input 推算', 'Raw Input estimate') }}</p>
                </div>
                <div class="grid grid-cols-4 gap-x-4 text-right text-[10px] tabular-nums text-fg-muted">
                  <span>{{ l('协调', 'Coord.') }}</span><span>{{ l('有效', 'Effective') }}</span><span>{{ l('覆盖', 'Coverage') }}</span><span>{{ l('加速', 'Accels') }}</span>
                  <strong class="text-[12px] font-semibold text-fg-secondary">{{ formatRate(airRecordCoordinationRate(record)) }}</strong>
                  <strong class="text-[12px] font-semibold text-fg-secondary">{{ formatRate(record.syncRate) }}</strong>
                  <strong class="text-[12px] font-semibold text-fg-secondary">{{ formatRate(record.coverageRate) }}</strong>
                  <strong class="text-[12px] font-semibold text-fg-secondary">×{{ record.accelCount }}</strong>
                </div>
              </div>
              <div class="mt-2 grid grid-cols-2 gap-x-4 gap-y-1 border-t border-border-subtle pt-2 text-[10px] tabular-nums text-fg-muted sm:grid-cols-5">
                <span>{{ l('切键偏移', 'Switch offset') }} <b class="font-medium text-fg-secondary">{{ formatSwitchOffset(record) }}</b></span>
                <span>{{ l('绝对误差', 'Abs. error') }} <b class="font-medium text-fg-secondary">{{ formatSwitchError(record) }}</b></span>
                <span>{{ l('漏切', 'Misses') }} <b class="font-medium text-fg-secondary">{{ record.missedSwitchCount ?? 0 }}</b></span>
                <span>Overlap <b class="font-medium text-fg-secondary">{{ formatRate(record.overlapRate ?? 0) }}</b></span>
                <span>Dead air <b class="font-medium text-fg-secondary">{{ formatRate(record.deadAirRate ?? 0) }}</b></span>
              </div>
            </div>
          </div>
          <div v-else class="flex min-h-32 flex-col items-center justify-center rounded-lg border border-dashed border-border text-center">
            <MoveHorizontal class="size-5 text-fg-muted" aria-hidden="true" />
            <p class="mt-2 text-[12px] text-fg-muted">{{ l('触发跳跃后，等待推算窗口结束即可生成记录', 'Trigger jump and wait for the inferred window to complete') }}</p>
          </div>
          <button type="button" class="inline-flex h-9 items-center gap-2 rounded-lg border border-danger/25 bg-danger/5 px-3 text-[11px] font-medium text-danger hover:bg-danger/10 disabled:opacity-40" :disabled="!airSync.recentRecords.length || clearBusy" @click="clearStatistics">
            <Loader2 v-if="clearBusy" class="size-3.5 animate-spin" />
            <Eraser v-else class="size-3.5" />
            {{ l('清空同步率统计', 'Clear sync statistics') }}
          </button>
        </SettingsCard>

        <template v-else-if="activeTab === 'input'">
          <SettingsCard :title="l('方向与跳跃绑定', 'Movement and jump bindings')" :description="l('这些输入由全局唯一 Raw Input 监听采集，本模块只消费与同步率有关的事件', 'The single Raw Input listener collects these bindings; this module consumes only sync-related events')" :icon="Keyboard">
            <div class="grid gap-3 sm:grid-cols-2">
              <button v-for="role in bindingRoles" :key="role" type="button" class="flex min-h-14 items-center justify-between rounded-lg border px-3.5 text-left transition-colors" :class="cs.snapshot.value.capturingBinding === role ? 'border-accent bg-accent/8' : 'border-border bg-elevated/30 hover:bg-elevated'" :disabled="cs.busy.value" @click="toggleCapture(role)">
                <span class="text-[11px] font-medium text-fg-secondary">{{ roleLabels[role] }}</span>
                <span class="rounded-md border border-border bg-base px-2 py-1 text-[11px] font-semibold text-fg">{{ cs.snapshot.value.capturingBinding === role ? l('请按键…', 'Press a key…') : bindingLabel(role) }}</span>
              </button>
            </div>
          </SettingsCard>

          <SettingsCard :title="l('推算参数', 'Inference parameters')" :description="l('参数只影响空中加速同步率，不影响急停或压枪轨迹计算', 'These values affect only air acceleration sync, not counter-strafe or recoil analysis')" :icon="Gauge">
            <label class="flex min-h-14 items-center justify-between gap-4 rounded-lg border border-border bg-elevated/30 px-4">
              <span><span class="block text-[12px] font-medium text-fg">{{ l('推算空中窗口', 'Inferred air window') }}</span><span class="mt-0.5 block text-[10px] text-fg-muted">{{ l('同高度标准跳跃默认 755ms', 'Default 755ms for a standard same-height jump') }}</span></span>
              <span class="flex items-center gap-2"><input class="input-no-spin h-9 w-24 rounded-lg border border-border bg-base px-2 text-right text-[12px] tabular-nums text-fg outline-none focus:border-accent" type="number" min="200" max="2000" step="5" :value="cs.settings.value.airSyncWindowMs" @input="patchNumber('airSyncWindowMs', ($event.target as HTMLInputElement).value)" /><span class="w-6 text-[10px] text-fg-muted">ms</span></span>
            </label>
            <label class="flex min-h-14 items-center justify-between gap-4 rounded-lg border border-border bg-elevated/30 px-4">
              <span><span class="block text-[12px] font-medium text-fg">{{ l('鼠标噪声阈值', 'Mouse noise threshold') }}</span><span class="mt-0.5 block text-[10px] text-fg-muted">{{ l('24ms 滚动水平位移的进入与反向阈值', 'Enter/reversal threshold for 24ms rolling horizontal motion') }}</span></span>
              <span class="flex items-center gap-2"><input class="input-no-spin h-9 w-24 rounded-lg border border-border bg-base px-2 text-right text-[12px] tabular-nums text-fg outline-none focus:border-accent" type="number" min="2" max="32" step="1" :value="cs.settings.value.airSyncNoiseThreshold" @input="patchNumber('airSyncNoiseThreshold', ($event.target as HTMLInputElement).value)" /><span class="w-6 text-[10px] text-fg-muted">raw</span></span>
            </label>
          </SettingsCard>
        </template>

        <SettingsCard v-else-if="activeTab === 'hud'" :title="l('同步率 HUD', 'Air sync HUD')" :description="l('控制本模块悬浮显示；位置和尺寸由全局布局统一管理', 'Control this overlay; position and size are managed in the global layout')" :icon="Eye">
          <div class="rounded-lg border border-border bg-elevated/30 px-4 py-3">
            <HudBackgroundColorField
              :model-value="cs.settings.value.airStrafeSyncHudBackgroundColor"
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
            <input class="size-4 accent-accent" type="checkbox" :checked="cs.settings.value.airStrafeSyncHudVisible" @change="setHudVisible(($event.target as HTMLInputElement).checked)" />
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

        <AirStrafeSyncDataGuide v-else />
      </div>
    </div>
  </div>
</template>
