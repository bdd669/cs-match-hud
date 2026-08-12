<script setup lang="ts">
import {
  AppWindow,
  Monitor,
  Play,
  Power,
  RotateCcw,
  Square,
} from 'lucide-vue-next';
import { computed } from 'vue';
import CounterStrafingHudSettings from './CounterStrafingHudSettings.vue';
import GameBarWidgetDisplaySettings from './GameBarWidgetDisplaySettings.vue';
import { useHudEnvironmentState } from '../../composables/useHudEnvironmentState';
import type { useCounterStrafing } from '../../composables/useCounterStrafing';
import type { useGameBarWidget } from '../../composables/useGameBarWidget';
import { localize as l } from '../../i18n';

const props = defineProps<{
  cs: ReturnType<typeof useCounterStrafing>;
  widget: ReturnType<typeof useGameBarWidget>;
}>();

const emit = defineEmits<{
  openHudDisplaySettings: [];
  chooseDisplayMode: [];
}>();

const environment = useHudEnvironmentState();
const snapshot = props.cs.snapshot;
const busy = props.cs.busy;
const recordingBusy = props.cs.recordingBusy;

const hasAnyRecords = computed(
  () =>
    props.cs.assessmentSnapshot.value.records.length > 0 ||
    snapshot.value.shotRecords.length > 0,
);

const recordSessionSummary = computed(() => {
  const assessmentCount = props.cs.assessmentSnapshot.value.records.length;
  const shotCount = snapshot.value.shotRecords.length;
  if (!assessmentCount && !shotCount) return null;
  const parts: string[] = [];
  if (assessmentCount) parts.push(l(`${assessmentCount} 次急停`, `${assessmentCount} counter-strafes`));
  if (shotCount) parts.push(l(`${shotCount} 次开枪`, `${shotCount} shots`));
  return l(`本次已记录 ${parts.join('、')}`, `Recorded ${parts.join(', ')} this session`);
});

async function toggleListening() {
  await props.cs.toggleListening();
}
</script>

<template>
  <div class="space-y-4">
    <section
      class="rounded-lg bg-surface px-4 py-3.5 shadow-[0_0_0_1px_rgb(15_23_42/0.06),0_2px_8px_rgb(15_23_42/0.05)] transition-[background-color,box-shadow] duration-200"
      :class="snapshot.listening ? 'bg-emerald-500/[0.035] shadow-[0_0_0_1px_rgb(16_185_129/0.22),0_2px_8px_rgb(15_23_42/0.05)]' : ''"
    >
      <div class="flex flex-wrap items-center justify-between gap-3">
        <div class="flex min-w-0 flex-1 items-center gap-3">
          <div
            class="flex size-9 shrink-0 items-center justify-center rounded-lg transition-colors duration-200"
            :class="snapshot.listening ? 'bg-emerald-500/12 text-emerald-700' : 'bg-accent/10 text-accent'"
          >
            <Power class="size-4" aria-hidden="true" />
          </div>
          <div class="min-w-0">
            <div class="flex flex-wrap items-center gap-x-2 gap-y-1">
              <p class="text-[14px] font-semibold leading-snug text-fg">{{ l('记录控制', 'Recording') }}</p>
              <span
                class="inline-flex shrink-0 items-center gap-1.5 rounded-full px-2 py-0.5 text-[10px] font-medium"
                :class="snapshot.listening ? 'bg-emerald-500/12 text-emerald-700' : 'bg-elevated text-fg-muted'"
              >
                <span
                  class="size-1.5 rounded-full"
                  :class="snapshot.listening ? 'bg-emerald-500 animate-pulse' : 'bg-fg-muted/50'"
                  aria-hidden="true"
                />
                {{ snapshot.listening ? l('记录中', 'Recording') : l('未开启', 'Off') }}
              </span>
            </div>
            <p class="mt-0.5 text-[11px] leading-snug text-fg-muted">
              {{
                snapshot.listening
                  ? l('正在采集急停与开枪数据', 'Capturing counter-strafing and shooting data')
                  : l('开启后实时记录急停与开枪稳定', 'Track counter-strafing and shooting stability')
              }}
            </p>
            <div
              class="grid transition-[grid-template-rows] duration-150 ease-out"
              :class="recordSessionSummary && !snapshot.listening ? 'grid-rows-[1fr]' : 'grid-rows-[0fr]'"
            >
              <div class="min-h-0 overflow-hidden">
                <p class="mt-1 text-[10px] font-medium leading-snug text-accent">
                  {{ recordSessionSummary }}
                </p>
              </div>
            </div>
          </div>
        </div>

        <div class="flex shrink-0 items-center gap-2">
          <button
            v-if="hasAnyRecords"
            type="button"
            class="inline-flex min-h-10 cursor-pointer items-center gap-2 whitespace-nowrap rounded-lg px-3 text-[12px] font-medium text-fg-secondary transition-[background-color,color,scale] duration-150 hover:bg-elevated hover:text-fg active:scale-[0.96] disabled:cursor-not-allowed disabled:opacity-50"
            :disabled="busy"
            @click="cs.clearAllRecords()"
          >
            <RotateCcw class="size-3.5 shrink-0" aria-hidden="true" />
            {{ l('清空数据', 'Clear data') }}
          </button>

          <button
            type="button"
            class="inline-flex min-h-10 min-w-28 cursor-pointer items-center justify-center gap-2 rounded-lg px-4 text-[12px] font-semibold transition-[background-color,scale] duration-200 active:scale-[0.96] disabled:cursor-not-allowed disabled:opacity-50"
            :class="snapshot.listening ? 'bg-danger/10 text-danger hover:bg-danger/15' : 'bg-accent text-white hover:bg-accent-hover'"
            :disabled="busy || recordingBusy"
            @click="toggleListening()"
          >
            <component :is="snapshot.listening ? Square : Play" class="size-3.5" aria-hidden="true" />
            {{ snapshot.listening ? l('停止记录', 'Stop recording') : l('开始记录', 'Start recording') }}
          </button>
        </div>
      </div>

    </section>

    <section class="space-y-3">
      <header class="flex flex-wrap items-center justify-between gap-3 px-0.5">
        <div class="min-w-0">
          <h3 class="text-[14px] font-semibold text-fg">
            {{
              environment.hudHost.value === 'gameBarWidget'
                ? l('小组件显示', 'Widget display')
                : l('悬浮 HUD 显示', 'Floating HUD display')
            }}
          </h3>
          <p class="mt-0.5 text-pretty text-[11px] leading-relaxed text-fg-muted">
            {{
              environment.hudHost.value === 'gameBarWidget'
                ? l('设置 Game Bar 中两张图表的内容、顺序与样式', 'Configure chart content, order, and style in Game Bar')
                : l('管理两个桌面悬浮窗，并统一调整 HUD 内容与样式', 'Manage both desktop overlays and their shared content and style')
            }}
          </p>
        </div>
        <span
          v-if="environment.hudHost.value"
          class="inline-flex min-h-7 shrink-0 items-center gap-1.5 rounded-full bg-surface px-2.5 text-[10px] font-medium text-fg-muted shadow-[0_0_0_1px_rgb(15_23_42/0.06)]"
        >
          <component
            :is="environment.hudHost.value === 'gameBarWidget' ? Monitor : AppWindow"
            class="size-3.5 text-accent"
            aria-hidden="true"
          />
          {{ environment.hudHost.value === 'gameBarWidget' ? l('全屏模式', 'Fullscreen') : l('无边框 / 窗口化', 'Borderless / windowed') }}
        </span>
      </header>

      <div>
        <CounterStrafingHudSettings
          v-if="environment.hudHost.value === 'desktopOverlay'"
          :cs="cs"
        />
        <GameBarWidgetDisplaySettings
          v-else-if="environment.hudHost.value === 'gameBarWidget'"
          :cs="cs"
        />
        <div v-else class="flex flex-col items-start gap-3 py-2">
          <p class="text-pretty text-[12px] leading-relaxed text-fg-muted">
            {{ l('选择游戏显示模式后，这里会显示对应的 HUD 外观设置。', 'Choose a game display mode to see the matching HUD appearance settings.') }}
          </p>
          <button
            type="button"
            class="inline-flex min-h-10 cursor-pointer items-center rounded-lg bg-accent px-4 text-[12px] font-semibold text-white transition-[background-color,scale] duration-150 hover:bg-accent-hover active:scale-[0.96]"
            @click="emit('chooseDisplayMode')"
          >
            {{ l('选择显示模式', 'Choose display mode') }}
          </button>
        </div>
      </div>
    </section>
  </div>
</template>
