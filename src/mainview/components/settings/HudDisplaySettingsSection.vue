<script setup lang="ts">
import {
  AppWindow,
  Check,
  ExternalLink,
  Gamepad2,
  Info,
  Monitor,
  Loader2,
} from 'lucide-vue-next';
import { isGameBarWidgetReady } from '@core/gamebar-widget/types';
import { computed } from 'vue';
import { useI18n } from 'vue-i18n';
import type { GameDisplayMode } from '../../composables/useHudEnvironmentState';
import type { useGameBarWidget } from '../../composables/useGameBarWidget';
import { openExternalUrl } from '../../native';
import GameBarShortcutKbd from '../gamebar-widget/GameBarShortcutKbd.vue';
import GameBarWidgetInstallSection from '../gamebar-widget/GameBarWidgetInstallSection.vue';

const XBOX_GAME_BAR_STORE_URL = 'ms-windows-store://pdp/?productid=9NZKPSTSNW4P';
const XBOX_GAME_BAR_SETTINGS_URL = 'ms-settings:gaming-gamebar';

const props = defineProps<{
  mode: GameDisplayMode | null;
  widget: ReturnType<typeof useGameBarWidget>;
}>();

const emit = defineEmits<{ changeMode: [mode: GameDisplayMode] }>();
const { t } = useI18n();

const gameBarInstalled = computed(() => props.widget.status.value?.gameBarInstalled === true);
const gameBarChecking = computed(() => props.widget.statusRefreshing.value && !props.widget.status.value);
const widgetReady = computed(() =>
  isGameBarWidgetReady(props.widget.status.value, props.widget.connectionStatus.value),
);

function requestMode(mode: GameDisplayMode) {
  if (props.mode !== mode) emit('changeMode', mode);
}
</script>

<template>
  <div class="space-y-5">
    <section>
      <div class="px-1">
        <h3 class="text-balance text-[14px] font-semibold text-fg">{{ t('hudEnvironment.globalMode') }}</h3>
        <p class="mt-1 text-pretty text-[12px] leading-relaxed text-fg-muted">
          {{ t('hudEnvironment.globalModeDescription') }}
        </p>
      </div>

      <div class="mt-4 grid gap-3 sm:grid-cols-2">
        <button
          type="button"
          class="group flex min-h-22 items-center gap-3 rounded-lg bg-surface px-4 py-3 text-left transition-[background-color,box-shadow,scale] duration-180 active:scale-[0.96]"
          :class="mode === 'exclusiveFullscreen'
            ? 'bg-accent/6 shadow-[0_0_0_1px_rgba(74,144,226,0.45),0_4px_12px_rgba(74,144,226,0.10)]'
            : 'shadow-[0_0_0_1px_rgba(0,0,0,0.07),0_1px_2px_-1px_rgba(0,0,0,0.06),0_2px_4px_rgba(0,0,0,0.04)] hover:bg-elevated hover:shadow-[0_0_0_1px_rgba(0,0,0,0.11),0_3px_8px_rgba(0,0,0,0.06)]'"
          :aria-pressed="mode === 'exclusiveFullscreen'"
          @click="requestMode('exclusiveFullscreen')"
        >
          <span
            class="flex h-10 w-10 shrink-0 items-center justify-center rounded-lg transition-[background-color,color] duration-180"
            :class="mode === 'exclusiveFullscreen' ? 'bg-accent text-white' : 'bg-accent/9 text-accent'"
          >
            <Monitor class="h-[18px] w-[18px]" aria-hidden="true" />
          </span>
          <span class="min-w-0 flex-1">
            <span class="block text-[13px] font-semibold text-fg">{{ t('hudEnvironment.fullscreen') }}</span>
            <span class="mt-0.5 block text-pretty text-[11px] leading-relaxed text-fg-muted">
              {{ t('hudEnvironment.fullscreenDescription') }}
            </span>
          </span>
          <span
            class="flex h-5 w-5 shrink-0 items-center justify-center rounded-full shadow-[inset_0_0_0_1px_rgba(0,0,0,0.12)] transition-[background-color,color,box-shadow] duration-180"
            :class="mode === 'exclusiveFullscreen' ? 'bg-accent text-white shadow-none' : 'bg-surface text-transparent'"
            aria-hidden="true"
          >
            <Check class="h-3 w-3" />
          </span>
        </button>

        <button
          type="button"
          class="group flex min-h-22 items-center gap-3 rounded-lg bg-surface px-4 py-3 text-left transition-[background-color,box-shadow,scale] duration-180 active:scale-[0.96]"
          :class="mode === 'windowed'
            ? 'bg-accent/6 shadow-[0_0_0_1px_rgba(74,144,226,0.45),0_4px_12px_rgba(74,144,226,0.10)]'
            : 'shadow-[0_0_0_1px_rgba(0,0,0,0.07),0_1px_2px_-1px_rgba(0,0,0,0.06),0_2px_4px_rgba(0,0,0,0.04)] hover:bg-elevated hover:shadow-[0_0_0_1px_rgba(0,0,0,0.11),0_3px_8px_rgba(0,0,0,0.06)]'"
          :aria-pressed="mode === 'windowed'"
          @click="requestMode('windowed')"
        >
          <span
            class="flex h-10 w-10 shrink-0 items-center justify-center rounded-lg transition-[background-color,color] duration-180"
            :class="mode === 'windowed' ? 'bg-accent text-white' : 'bg-accent/9 text-accent'"
          >
            <AppWindow class="h-[18px] w-[18px]" aria-hidden="true" />
          </span>
          <span class="min-w-0 flex-1">
            <span class="block text-[13px] font-semibold text-fg">{{ t('hudEnvironment.windowed') }}</span>
            <span class="mt-0.5 block text-pretty text-[11px] leading-relaxed text-fg-muted">
              {{ t('hudEnvironment.windowedDescription') }}
            </span>
          </span>
          <span
            class="flex h-5 w-5 shrink-0 items-center justify-center rounded-full shadow-[inset_0_0_0_1px_rgba(0,0,0,0.12)] transition-[background-color,color,box-shadow] duration-180"
            :class="mode === 'windowed' ? 'bg-accent text-white shadow-none' : 'bg-surface text-transparent'"
            aria-hidden="true"
          >
            <Check class="h-3 w-3" />
          </span>
        </button>
      </div>
    </section>

    <Transition name="display-mode-panel" mode="out-in">
      <section
        v-if="mode === 'exclusiveFullscreen'"
        key="fullscreen"
        class="space-y-3"
      >
        <header class="flex items-start gap-3 px-1 py-1">
          <div class="flex h-9 w-9 shrink-0 items-center justify-center rounded-lg bg-accent/10 text-accent">
            <Gamepad2 class="h-4 w-4" aria-hidden="true" />
          </div>
          <div class="min-w-0">
            <h3 class="text-[14px] font-semibold text-fg">{{ t('hudEnvironment.widgetManagement') }}</h3>
            <p class="mt-0.5 text-pretty text-[12px] text-fg-muted">{{ t('hudEnvironment.widgetManagementDescription') }}</p>
          </div>
        </header>

        <div class="space-y-3">
          <div
            class="rounded-lg px-4 py-3.5 transition-[background-color,box-shadow] duration-180"
            :class="gameBarInstalled
              ? 'bg-emerald-500/6 shadow-[0_0_0_1px_rgba(16,185,129,0.28),0_1px_2px_-1px_rgba(0,0,0,0.05),0_2px_4px_rgba(0,0,0,0.03)]'
              : 'bg-surface shadow-[0_0_0_1px_rgba(0,0,0,0.06),0_1px_2px_-1px_rgba(0,0,0,0.06),0_2px_4px_rgba(0,0,0,0.04)]'"
          >
            <div class="flex flex-wrap items-start justify-between gap-3">
              <div class="flex min-w-0 flex-1 items-start gap-3.5">
                <span
                  class="flex h-7 w-7 shrink-0 items-center justify-center rounded-full text-[12px] font-bold"
                  :class="gameBarInstalled ? 'bg-emerald-500/15 text-emerald-700' : 'bg-accent/12 text-accent'"
                >
                  <Check v-if="gameBarInstalled" class="h-3.5 w-3.5" stroke-width="2.5" aria-hidden="true" />
                  <template v-else>1</template>
                </span>
                <div class="min-w-0">
                  <p class="text-[13px] font-semibold text-fg">{{ t('hudEnvironment.preflight.gameBarTitle') }}</p>
                  <p class="mt-1 text-pretty text-[12px] leading-relaxed text-fg-muted">
                    {{ gameBarChecking
                      ? t('hudEnvironment.gameBarChecking')
                      : gameBarInstalled
                        ? t('hudEnvironment.preflight.gameBarComplete')
                        : t('hudEnvironment.preflight.gameBarAction') }}
                  </p>
                </div>
              </div>
              <span
                class="inline-flex shrink-0 items-center gap-1 rounded-full px-2.5 py-1 text-[11px] font-semibold"
                :class="gameBarInstalled ? 'bg-emerald-500/12 text-emerald-700' : 'bg-warning/12 text-amber-700'"
              >
                <Loader2 v-if="gameBarChecking" class="h-3 w-3 animate-spin" aria-hidden="true" />
                {{ gameBarChecking ? t('hudEnvironment.detecting') : gameBarInstalled ? t('hudEnvironment.ready') : t('hudEnvironment.notInstalled') }}
              </span>
            </div>
            <div class="mt-3 flex flex-wrap gap-2 sm:pl-10.5">
              <button
                type="button"
                class="inline-flex min-h-10 items-center gap-2 rounded-lg bg-surface pl-3.5 pr-3 text-[12px] font-medium text-fg-secondary shadow-[0_0_0_1px_rgba(0,0,0,0.07),0_1px_2px_rgba(0,0,0,0.04)] transition-[background-color,color,box-shadow,scale] duration-150 hover:bg-elevated hover:text-fg active:scale-[0.96]"
                @click="openExternalUrl(XBOX_GAME_BAR_SETTINGS_URL)"
              >
                {{ t('hudEnvironment.openGameBarSettings') }}
                <ExternalLink class="h-3.5 w-3.5" aria-hidden="true" />
              </button>
              <button
                v-if="!gameBarInstalled"
                type="button"
                class="inline-flex min-h-10 items-center gap-2 rounded-lg bg-accent pl-3.5 pr-3 text-[12px] font-semibold text-white transition-[background-color,scale] duration-150 hover:bg-accent-hover active:scale-[0.96]"
                @click="openExternalUrl(XBOX_GAME_BAR_STORE_URL)"
              >
                {{ t('hudEnvironment.openMicrosoftStore') }}
                <ExternalLink class="h-3.5 w-3.5" aria-hidden="true" />
              </button>
            </div>
          </div>

          <GameBarWidgetInstallSection
            :widget="widget"
            :show-step-number="true"
            :game-bar-installed-assumed="gameBarInstalled"
          />

          <div
            class="rounded-lg px-4 py-3.5 shadow-[0_0_0_1px_rgba(0,0,0,0.06),0_1px_2px_-1px_rgba(0,0,0,0.06),0_2px_4px_rgba(0,0,0,0.04)] transition-[background-color,box-shadow] duration-180"
            :class="widgetReady
              ? 'bg-accent/5 shadow-[0_0_0_1px_rgba(74,144,226,0.22),0_2px_6px_rgba(74,144,226,0.06)]'
              : 'bg-surface'"
          >
            <div class="flex flex-wrap items-start justify-between gap-3">
              <div class="flex min-w-0 flex-1 items-start gap-3.5">
                <span
                  class="flex h-7 w-7 shrink-0 items-center justify-center rounded-full text-[12px] font-bold transition-[background-color,color] duration-180"
                  :class="widgetReady ? 'bg-accent/14 text-accent' : 'bg-elevated text-fg-muted'"
                >3</span>
                <div class="min-w-0">
                  <p class="text-[13px] font-semibold text-fg">{{ t('hudEnvironment.preflight.usageTitle') }}</p>
                  <p v-if="!widgetReady" class="mt-1 text-pretty text-[12px] leading-relaxed text-fg-muted">
                    {{ t('hudEnvironment.preflight.usagePending') }}
                  </p>
                  <p v-else class="mt-1 flex flex-wrap items-center gap-x-1 text-pretty text-[12px] leading-relaxed text-fg-muted">
                    <span>{{ t('hudEnvironment.preflight.openWith') }}</span>
                    <GameBarShortcutKbd :shortcut="widget.status.value?.gameBarOpenShortcut" size="sm" />
                    <span>{{ t('hudEnvironment.preflight.pinWidget') }}</span>
                  </p>
                </div>
              </div>
              <span
                class="inline-flex shrink-0 items-center rounded-full px-2.5 py-1 text-[11px] font-semibold transition-[background-color,color] duration-180"
                :class="widgetReady ? 'bg-accent/12 text-accent' : 'bg-elevated text-fg-muted'"
              >
                {{ widgetReady ? t('hudEnvironment.preflight.nextStep') : t('hudEnvironment.preflight.waitingForInstall') }}
              </span>
            </div>

            <div
              v-if="widgetReady"
              class="mt-3 sm:pl-10.5"
            >
              <div class="flex items-start gap-2.5 rounded-md bg-elevated/65 px-3 py-2.5 text-[11px] leading-relaxed text-fg-muted">
                <Info class="mt-0.5 h-3.5 w-3.5 shrink-0 text-fg-secondary" aria-hidden="true" />
                <p class="text-pretty">
                  {{ t('hudEnvironment.preflight.fullscreenOptimizationPrefix') }}
                  <strong class="font-semibold">cs2.exe</strong>
                  {{ t('hudEnvironment.preflight.fullscreenOptimizationSuffix') }}
                </p>
              </div>
            </div>
          </div>
        </div>
      </section>

      <section
        v-else-if="mode === 'windowed'"
        key="windowed"
        class="rounded-lg bg-surface px-5 py-4 shadow-[0_0_0_1px_rgba(0,0,0,0.06),0_1px_2px_-1px_rgba(0,0,0,0.06),0_2px_4px_rgba(0,0,0,0.04)]"
      >
        <div class="flex min-w-0 items-start gap-3">
          <div class="flex h-9 w-9 shrink-0 items-center justify-center rounded-lg bg-emerald-500/10 text-emerald-700">
            <Check class="h-4 w-4" aria-hidden="true" />
          </div>
          <div class="min-w-0">
            <h3 class="text-balance text-[14px] font-semibold text-fg">{{ t('hudEnvironment.floatingHudReadyTitle') }}</h3>
            <p class="mt-0.5 text-pretty text-[12px] leading-relaxed text-fg-muted">
              {{ t('hudEnvironment.floatingHudReadyDescription') }}
            </p>
          </div>
        </div>

        <p class="mt-3 border-t border-border-subtle pt-3 text-pretty text-[11px] leading-relaxed text-fg-muted sm:ml-12">
          {{ t('hudEnvironment.floatingHudCompatibilityDescription') }}
        </p>
      </section>

      <section
        v-else
        key="unset"
        class="rounded-lg bg-surface p-5 shadow-[0_0_0_1px_rgba(0,0,0,0.06),0_1px_2px_-1px_rgba(0,0,0,0.06),0_2px_4px_rgba(0,0,0,0.04)]"
      >
        <p class="text-pretty text-[12px] leading-relaxed text-fg-muted">{{ t('hudEnvironment.unsetDescription') }}</p>
      </section>
    </Transition>
  </div>
</template>
