<script setup lang="ts">
import {
  AppWindow,
  ArrowRight,
  CheckCircle2,
  Monitor,
  Sparkles,
  X,
} from 'lucide-vue-next';
import { onMounted, onUnmounted, watch } from 'vue';
import { useI18n } from 'vue-i18n';
import type { GameDisplayMode } from '../../composables/useHudEnvironmentState';

const props = defineProps<{ open: boolean }>();

const emit = defineEmits<{
  dismiss: [];
  select: [mode: GameDisplayMode];
}>();

const { t } = useI18n();

function onKeydown(event: KeyboardEvent) {
  if (event.key === 'Escape' && props.open) emit('dismiss');
}

onMounted(() => window.addEventListener('keydown', onKeydown));
onUnmounted(() => window.removeEventListener('keydown', onKeydown));

watch(
  () => props.open,
  (open) => { document.body.style.overflow = open ? 'hidden' : ''; },
  { immediate: true },
);

onUnmounted(() => { document.body.style.overflow = ''; });
</script>

<template>
  <Teleport to="body">
    <Transition name="hud-environment-dialog" appear>
      <div
        v-if="open"
        class="hud-environment-dialog__root fixed inset-0 z-220 flex items-center justify-center bg-fg/40 backdrop-blur-md p-4 sm:p-6"
        role="presentation"
      >
        <!-- Backdrop click -->
        <button
          type="button"
          class="absolute inset-0 cursor-default border-0 bg-transparent p-0 appearance-none"
          :aria-label="t('hudEnvironment.later')"
          @click="emit('dismiss')"
        />

        <section
          class="hud-environment-dialog__panel relative z-10 w-full max-w-170 overflow-hidden rounded-2xl bg-surface shadow-[0_0_0_1px_rgba(0,0,0,0.08),0_24px_68px_-12px_rgba(0,0,0,0.22)]"
          role="dialog"
          aria-modal="true"
          aria-labelledby="game-display-mode-title"
        >
          <!-- Header Banner -->
          <div class="relative overflow-hidden bg-linear-to-br from-base via-surface to-accent/5 px-6 pb-5 pt-6 border-b border-border-subtle">
            <!-- Background Glow Decorator -->
            <div class="pointer-events-none absolute -right-12 -top-12 h-44 w-44 rounded-full bg-accent/10 blur-2xl" aria-hidden="true" />

            <div class="relative flex items-start justify-between gap-4">
              <div class="min-w-0">
                <div class="inline-flex items-center gap-1.5 rounded-full bg-accent/10 px-2.5 py-0.5 text-[11px] font-semibold tracking-wide text-accent">
                  <Sparkles class="h-3 w-3" aria-hidden="true" />
                  <span>{{ t('hudEnvironment.chooseEyebrow') }}</span>
                </div>
                <h2 id="game-display-mode-title" class="mt-2 text-balance text-[20px] font-bold tracking-tight text-fg">
                  {{ t('hudEnvironment.chooseTitle') }}
                </h2>
                <p class="mt-1 text-pretty text-[13px] leading-relaxed text-fg-muted">
                  {{ t('hudEnvironment.chooseDescription') }}
                </p>
              </div>

              <button
                type="button"
                class="-mr-2 -mt-2 flex h-9 w-9 shrink-0 items-center justify-center rounded-xl text-fg-muted transition-[background-color,color,transform] duration-150 hover:bg-elevated hover:text-fg active:scale-[0.96]"
                :aria-label="t('common.close')"
                @click="emit('dismiss')"
              >
                <X class="h-4.5 w-4.5" aria-hidden="true" />
              </button>
            </div>
          </div>

          <!-- Body with Two Mode Selection Cards -->
          <div class="p-6 bg-base/50">
            <div class="grid gap-4 sm:grid-cols-2">

              <!-- Exclusive Fullscreen Card -->
              <div
                role="button"
                tabindex="0"
                class="group relative flex flex-col justify-between rounded-xl bg-surface p-5 text-left border border-border/80 shadow-[0_1px_3px_rgba(0,0,0,0.04)] transition-[border-color,box-shadow,transform] duration-200 hover:-translate-y-0.5 hover:border-accent/60 hover:shadow-[0_8px_24px_rgba(74,144,226,0.12),0_4px_16px_rgba(242,92,132,0.06)] active:scale-[0.98] cursor-pointer"
                @click="emit('select', 'exclusiveFullscreen')"
                @keydown.enter.prevent="emit('select', 'exclusiveFullscreen')"
                @keydown.space.prevent="emit('select', 'exclusiveFullscreen')"
              >
                <div>
                  <div class="flex items-center justify-between gap-2">
                    <span class="flex h-11 w-11 items-center justify-center rounded-xl bg-accent/10 text-accent transition-colors duration-200 group-hover:bg-accent group-hover:text-white">
                      <Monitor class="h-5 w-5" aria-hidden="true" />
                    </span>
                    <span class="inline-flex items-center rounded-md bg-accent/10 px-2 py-0.5 text-[11px] font-medium text-accent">
                      {{ t('hudEnvironment.fullscreenBadge') }}
                    </span>
                  </div>

                  <h3 class="mt-4 text-[15px] font-bold text-fg group-hover:text-accent transition-colors duration-200">
                    {{ t('hudEnvironment.fullscreenTitle') }}
                  </h3>
                  <p class="text-[12px] font-medium text-fg-secondary">
                    {{ t('hudEnvironment.fullscreenSubtitle') }}
                  </p>

                  <ul class="mt-3.5 space-y-2 border-t border-border-subtle pt-3 text-[12px] text-fg-muted">
                    <li class="flex items-start gap-2 leading-relaxed">
                      <CheckCircle2 class="mt-0.5 h-3.5 w-3.5 shrink-0 text-accent/70" aria-hidden="true" />
                      <span>{{ t('hudEnvironment.fullscreenFeature1') }}</span>
                    </li>
                    <li class="flex items-start gap-2 leading-relaxed">
                      <CheckCircle2 class="mt-0.5 h-3.5 w-3.5 shrink-0 text-accent/70" aria-hidden="true" />
                      <span>{{ t('hudEnvironment.fullscreenFeature2') }}</span>
                    </li>
                    <li class="flex items-start gap-2 leading-relaxed">
                      <CheckCircle2 class="mt-0.5 h-3.5 w-3.5 shrink-0 text-accent/70" aria-hidden="true" />
                      <span>{{ t('hudEnvironment.fullscreenFeature3') }}</span>
                    </li>
                  </ul>
                </div>

                <div class="mt-5 pt-3 border-t border-border-subtle flex items-center justify-between">
                  <span class="text-[12px] font-semibold text-accent flex items-center gap-1 group-hover:translate-x-0.5 transition-transform duration-200">
                    {{ t('hudEnvironment.selectMode') }}
                    <ArrowRight class="h-3.5 w-3.5" aria-hidden="true" />
                  </span>
                  <span class="text-[11px] text-fg-muted font-medium">Game Bar</span>
                </div>
              </div>

              <!-- Windowed / Borderless Card -->
              <div
                role="button"
                tabindex="0"
                class="group relative flex flex-col justify-between rounded-xl bg-surface p-5 text-left border border-border/80 shadow-[0_1px_3px_rgba(0,0,0,0.04)] transition-[border-color,box-shadow,transform] duration-200 hover:-translate-y-0.5 hover:border-emerald-500/60 hover:shadow-[0_8px_24px_rgba(16,185,129,0.12)] active:scale-[0.98] cursor-pointer"
                @click="emit('select', 'windowed')"
                @keydown.enter.prevent="emit('select', 'windowed')"
                @keydown.space.prevent="emit('select', 'windowed')"
              >
                <div>
                  <div class="flex items-center justify-between gap-2">
                    <span class="flex h-11 w-11 items-center justify-center rounded-xl bg-emerald-500/10 text-emerald-600 transition-colors duration-200 group-hover:bg-emerald-600 group-hover:text-white">
                      <AppWindow class="h-5 w-5" aria-hidden="true" />
                    </span>
                    <span class="inline-flex items-center rounded-md bg-emerald-500/10 px-2 py-0.5 text-[11px] font-medium text-emerald-700">
                      {{ t('hudEnvironment.windowedBadge') }}
                    </span>
                  </div>

                  <h3 class="mt-4 text-[15px] font-bold text-fg group-hover:text-emerald-700 transition-colors duration-200">
                    {{ t('hudEnvironment.windowedTitle') }}
                  </h3>
                  <p class="text-[12px] font-medium text-fg-secondary">
                    {{ t('hudEnvironment.windowedSubtitle') }}
                  </p>

                  <ul class="mt-3.5 space-y-2 border-t border-border-subtle pt-3 text-[12px] text-fg-muted">
                    <li class="flex items-start gap-2 leading-relaxed">
                      <CheckCircle2 class="mt-0.5 h-3.5 w-3.5 shrink-0 text-emerald-600/70" aria-hidden="true" />
                      <span>{{ t('hudEnvironment.windowedFeature1') }}</span>
                    </li>
                    <li class="flex items-start gap-2 leading-relaxed">
                      <CheckCircle2 class="mt-0.5 h-3.5 w-3.5 shrink-0 text-emerald-600/70" aria-hidden="true" />
                      <span>{{ t('hudEnvironment.windowedFeature2') }}</span>
                    </li>
                    <li class="flex items-start gap-2 leading-relaxed">
                      <CheckCircle2 class="mt-0.5 h-3.5 w-3.5 shrink-0 text-emerald-600/70" aria-hidden="true" />
                      <span>{{ t('hudEnvironment.windowedFeature3') }}</span>
                    </li>
                  </ul>
                </div>

                <div class="mt-5 pt-3 border-t border-border-subtle flex items-center justify-between">
                  <span class="text-[12px] font-semibold text-emerald-700 flex items-center gap-1 group-hover:translate-x-0.5 transition-transform duration-200">
                    {{ t('hudEnvironment.selectMode') }}
                    <ArrowRight class="h-3.5 w-3.5" aria-hidden="true" />
                  </span>
                  <span class="text-[11px] text-fg-muted font-medium">{{ t('home.windowedModeShort') }}</span>
                </div>
              </div>

            </div>

            <!-- Later Dismiss Footer -->
            <div class="mt-5 flex justify-center">
              <button
                type="button"
                class="rounded-lg px-3 py-1.5 text-[12px] font-medium text-fg-secondary transition-[background-color,color,transform] duration-150 hover:bg-elevated hover:text-fg active:scale-[0.96]"
                @click="emit('dismiss')"
              >
                {{ t('hudEnvironment.later') }}
              </button>
            </div>
          </div>
        </section>
      </div>
    </Transition>
  </Teleport>
</template>

<style scoped>
.hud-environment-dialog-enter-active,
.hud-environment-dialog-leave-active {
  transition: opacity 220ms ease-out;
}

.hud-environment-dialog-enter-from,
.hud-environment-dialog-leave-to {
  opacity: 0;
}

.hud-environment-dialog-enter-active .hud-environment-dialog__panel,
.hud-environment-dialog-leave-active .hud-environment-dialog__panel {
  transition: opacity 260ms cubic-bezier(0.16, 1, 0.3, 1), transform 260ms cubic-bezier(0.16, 1, 0.3, 1);
}

.hud-environment-dialog-enter-from .hud-environment-dialog__panel,
.hud-environment-dialog-leave-to .hud-environment-dialog__panel {
  opacity: 0;
  transform: translateY(14px) scale(0.97);
}
</style>
