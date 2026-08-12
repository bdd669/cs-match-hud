<script setup lang="ts">
import { computed } from 'vue';
import { ChartColumn, Crosshair, Info, Layers, LineChart, Lock, LockOpen } from 'lucide-vue-next';
import HudDisplaySettingsControls from './HudDisplaySettingsControls.vue';
import type { useCounterStrafing } from '../../composables/useCounterStrafing';
import { localize as l } from '../../i18n';

const props = defineProps<{
  cs: ReturnType<typeof useCounterStrafing>;
}>();

const snapshot = props.cs.snapshot;
const assessmentSnapshot = props.cs.assessmentSnapshot;
const settings = props.cs.settings;
const busy = props.cs.busy;

const switchTrackClass =
  'relative inline-block h-5 w-9 shrink-0 rounded-full bg-slate-300 transition-colors duration-150 after:absolute after:top-0.5 after:left-0.5 after:h-4 after:w-4 after:rounded-full after:bg-white after:shadow-sm after:transition-transform after:duration-150 peer-checked:bg-accent peer-checked:after:translate-x-4 peer-focus-visible:ring-2 peer-focus-visible:ring-accent/40 peer-disabled:opacity-50';

const panels = computed(() => [
  {
    key: 'assessment',
    title: l('急停评估', 'Counter-strafing'),
    description: l('左右、前后切换时的急停图表', 'Counter-strafe timing chart'),
    icon: LineChart,
    visible: () => assessmentSnapshot.value.hudVisible,
    toggle: () => props.cs.toggleAssessmentHud(),
    locate: () => props.cs.locateHud('assessment'),
    locked: () => settings.value.assessmentHudLocked,
    toggleLock: () =>
      props.cs.applySettings({ assessmentHudLocked: !settings.value.assessmentHudLocked }),
  },
  {
    key: 'shooting',
    title: l('开枪稳定', 'Shooting stability'),
    description: l('开枪时的稳定程度直方图', 'Movement error at shot time'),
    icon: ChartColumn,
    visible: () => snapshot.value.hudVisible,
    toggle: () => props.cs.toggleHud(),
    locate: () => props.cs.locateHud('shooting'),
    locked: () => settings.value.hudLocked,
    toggleLock: () => props.cs.applySettings({ hudLocked: !settings.value.hudLocked }),
  },
] as const);

const visibleCount = computed(() => panels.value.filter((panel) => panel.visible()).length);
</script>

<template>
  <div class="grid items-start gap-4 lg:grid-cols-[minmax(0,1.05fr)_minmax(380px,0.95fr)]">
    <section class="order-2 overflow-hidden rounded-lg bg-surface shadow-[0_0_0_1px_rgb(15_23_42/0.06),0_2px_8px_rgb(15_23_42/0.04)]" aria-labelledby="floating-huds-title">
      <header class="border-b border-border-subtle px-4 py-3.5">
        <div class="flex items-center justify-between gap-3">
          <div class="flex min-w-0 items-center gap-2">
            <Layers class="size-4 shrink-0 text-accent" aria-hidden="true" />
            <h4 id="floating-huds-title" class="text-[13px] font-semibold text-fg">{{ l('悬浮窗管理', 'Floating HUDs') }}</h4>
          </div>
          <span class="shrink-0 text-[10px] font-medium tabular-nums text-fg-muted">
            {{ l(`已显示 ${visibleCount} / 2`, `${visibleCount} / 2 visible`) }}
          </span>
        </div>
        <p class="mt-1 text-pretty text-[10px] leading-relaxed text-fg-muted">
          {{ l('分别控制两个 HUD 的显示、位置与鼠标穿透。', 'Control visibility, position, and click-through for each HUD.') }}
        </p>
      </header>

      <div class="p-4">
        <div class="divide-y divide-border-subtle overflow-hidden rounded-lg bg-elevated/35 shadow-[inset_0_0_0_1px_var(--color-border-subtle)]">
          <section
            v-for="panel in panels"
            :key="panel.key"
            class="grid min-h-20 gap-3 px-3.5 py-3 transition-colors duration-150 hover:bg-elevated/45 sm:grid-cols-[minmax(0,1fr)_auto] sm:items-center"
          >
            <div class="flex min-w-0 flex-1 items-center gap-2.5">
              <component
                :is="panel.icon"
                class="size-4 shrink-0 transition-colors duration-150"
                :class="panel.visible() ? 'text-accent' : 'text-fg-muted'"
                aria-hidden="true"
              />
              <div class="min-w-0">
                <h5 class="text-[11px] font-semibold text-fg">{{ panel.title }}</h5>
                <p class="mt-0.5 text-pretty text-[10px] leading-relaxed text-fg-muted">{{ panel.description }}</p>
              </div>
            </div>

            <div class="flex shrink-0 items-center justify-end gap-1 sm:justify-start">
              <button
                type="button"
                class="inline-flex min-h-10 cursor-pointer items-center justify-center gap-1.5 rounded-lg px-2 text-[10px] font-medium text-fg-secondary transition-[background-color,color,scale] duration-150 hover:bg-surface hover:text-fg focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent/35 active:not-disabled:scale-[0.96] disabled:cursor-not-allowed disabled:opacity-35"
                :disabled="busy || !panel.visible()"
                :aria-label="l(`定位${panel.title}`, `Locate ${panel.title}`)"
                :title="panel.visible() ? l('定位悬浮窗', 'Locate HUD') : l('请先显示悬浮窗', 'Show the HUD first')"
                @click="panel.locate()"
              >
                <Crosshair class="size-3.5" aria-hidden="true" />
                <span>{{ l('定位', 'Locate') }}</span>
              </button>

              <button
                type="button"
                class="inline-flex min-h-10 cursor-pointer items-center justify-center gap-1.5 rounded-lg px-2 text-[10px] font-medium transition-[background-color,color,scale] duration-150 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent/35 active:not-disabled:scale-[0.96] disabled:cursor-not-allowed disabled:opacity-50"
                :class="panel.locked() ? 'bg-accent/10 text-accent hover:bg-accent/15' : 'text-fg-secondary hover:bg-surface hover:text-fg'"
                :disabled="busy"
                :aria-label="panel.locked() ? l(`解锁${panel.title}`, `Unlock ${panel.title}`) : l(`锁定${panel.title}`, `Lock ${panel.title}`)"
                :aria-pressed="panel.locked()"
                :title="panel.locked() ? l('解锁并允许拖动', 'Unlock and allow dragging') : l('锁定并启用鼠标穿透', 'Lock and enable click-through')"
                @click="panel.toggleLock()"
              >
                <component :is="panel.locked() ? Lock : LockOpen" class="size-3.5" aria-hidden="true" />
                <span>{{ panel.locked() ? l('已锁定', 'Locked') : l('可拖动', 'Movable') }}</span>
              </button>

              <span class="mx-1 h-5 w-px shrink-0 bg-border-subtle" aria-hidden="true" />

              <label
                class="inline-flex min-h-10 cursor-pointer items-center gap-2 rounded-lg px-1.5 text-[10px] font-medium text-fg-secondary focus-within:ring-2 focus-within:ring-accent/35"
                :class="busy ? 'pointer-events-none cursor-not-allowed opacity-50' : ''"
              >
                <span>{{ l('显示', 'Show') }}</span>
                <span class="relative inline-flex shrink-0 items-center">
                  <input
                    type="checkbox"
                    class="peer sr-only"
                    :checked="panel.visible()"
                    :disabled="busy"
                    :aria-label="panel.visible() ? l(`隐藏${panel.title}`, `Hide ${panel.title}`) : l(`显示${panel.title}`, `Show ${panel.title}`)"
                    @change="panel.toggle()"
                  />
                  <span :class="switchTrackClass" aria-hidden="true" />
                </span>
              </label>
            </div>
          </section>
        </div>

        <div class="mt-3 flex items-start gap-2 px-1 text-pretty text-[10px] leading-relaxed text-fg-muted">
          <Info class="mt-0.5 size-3.5 shrink-0" aria-hidden="true" />
          <p>{{ l('可拖动时能移动和调整大小；锁定后自动开启鼠标穿透。', 'Move and resize while unlocked; locking enables click-through.') }}</p>
        </div>
      </div>
    </section>

    <HudDisplaySettingsControls class="order-1" :cs="cs" :disabled="busy" />
  </div>
</template>
