<script setup lang="ts">
import { AppWindow, Monitor, X } from 'lucide-vue-next';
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
        class="hud-environment-dialog__root fixed inset-0 z-220 flex items-center justify-center bg-fg/30 p-4"
        role="presentation"
      >
        <button
          type="button"
          class="absolute inset-0 cursor-default border-0 bg-transparent p-0 appearance-none"
          :aria-label="t('hudEnvironment.later')"
          @click="emit('dismiss')"
        />
        <section
          class="hud-environment-dialog__panel relative z-10 w-full max-w-[560px] rounded-lg bg-surface p-2 shadow-[0_0_0_1px_rgba(0,0,0,0.07),0_18px_60px_rgba(24,24,27,0.16)]"
          role="dialog"
          aria-modal="true"
          aria-labelledby="game-display-mode-title"
        >
          <div class="rounded-md bg-base px-5 pb-5 pt-4">
            <div class="flex items-start justify-between gap-4">
              <div class="min-w-0">
                <h2 id="game-display-mode-title" class="text-balance text-[18px] font-semibold text-fg">
                  {{ t('hudEnvironment.chooseTitle') }}
                </h2>
                <p class="mt-1 text-pretty text-[12px] leading-relaxed text-fg-muted">
                  {{ t('hudEnvironment.chooseDescription') }}
                </p>
              </div>
              <button
                type="button"
                class="-mr-1 -mt-1 flex h-10 w-10 shrink-0 items-center justify-center rounded-lg text-fg-muted transition-[background-color,color,scale] duration-150 hover:bg-elevated hover:text-fg active:scale-[0.96]"
                :aria-label="t('common.close')"
                @click="emit('dismiss')"
              >
                <X class="h-4 w-4" aria-hidden="true" />
              </button>
            </div>

            <div class="mt-5 grid gap-3 sm:grid-cols-2">
              <button
                type="button"
                class="group min-h-31 rounded-lg bg-surface p-4 text-left shadow-[0_0_0_1px_rgba(0,0,0,0.06),0_1px_2px_-1px_rgba(0,0,0,0.06),0_2px_4px_rgba(0,0,0,0.04)] transition-[background-color,box-shadow,scale] duration-180 hover:bg-accent/3 hover:shadow-[0_0_0_1px_rgba(74,144,226,0.35),0_5px_14px_rgba(0,0,0,0.07)] active:scale-[0.96]"
                @click="emit('select', 'exclusiveFullscreen')"
              >
                <span class="flex h-9 w-9 items-center justify-center rounded-lg bg-accent/10 text-accent">
                  <Monitor class="h-4 w-4" aria-hidden="true" />
                </span>
                <span class="mt-3 block text-[14px] font-semibold text-fg">{{ t('hudEnvironment.fullscreen') }}</span>
                <span class="mt-1 block text-pretty text-[12px] leading-relaxed text-fg-muted">
                  {{ t('hudEnvironment.fullscreenDescription') }}
                </span>
              </button>

              <button
                type="button"
                class="group min-h-31 rounded-lg bg-surface p-4 text-left shadow-[0_0_0_1px_rgba(0,0,0,0.06),0_1px_2px_-1px_rgba(0,0,0,0.06),0_2px_4px_rgba(0,0,0,0.04)] transition-[background-color,box-shadow,scale] duration-180 hover:bg-accent/3 hover:shadow-[0_0_0_1px_rgba(74,144,226,0.35),0_5px_14px_rgba(0,0,0,0.07)] active:scale-[0.96]"
                @click="emit('select', 'windowed')"
              >
                <span class="flex h-9 w-9 items-center justify-center rounded-lg bg-emerald-500/10 text-emerald-700">
                  <AppWindow class="h-4 w-4" aria-hidden="true" />
                </span>
                <span class="mt-3 block text-[14px] font-semibold text-fg">{{ t('hudEnvironment.windowed') }}</span>
                <span class="mt-1 block text-pretty text-[12px] leading-relaxed text-fg-muted">
                  {{ t('hudEnvironment.windowedDescription') }}
                </span>
              </button>
            </div>

            <div class="mt-4 flex justify-center">
              <button
                type="button"
                class="min-h-10 rounded-lg px-4 text-[12px] font-medium text-fg-muted transition-[background-color,color,scale] duration-150 hover:bg-elevated hover:text-fg-secondary active:scale-[0.96]"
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
  transition: opacity 180ms ease-out;
}

.hud-environment-dialog-enter-from,
.hud-environment-dialog-leave-to {
  opacity: 0;
}

.hud-environment-dialog-enter-active .hud-environment-dialog__panel,
.hud-environment-dialog-leave-active .hud-environment-dialog__panel {
  transition: opacity 220ms cubic-bezier(0.2, 0, 0, 1), transform 220ms cubic-bezier(0.2, 0, 0, 1);
}

.hud-environment-dialog-enter-from .hud-environment-dialog__panel,
.hud-environment-dialog-leave-to .hud-environment-dialog__panel {
  opacity: 0;
  transform: translateY(10px) scale(0.96);
}

@media (prefers-reduced-motion: reduce) {
  .hud-environment-dialog-enter-active,
  .hud-environment-dialog-leave-active,
  .hud-environment-dialog-enter-active .hud-environment-dialog__panel,
  .hud-environment-dialog-leave-active .hud-environment-dialog__panel {
    transition-duration: 0ms;
  }
}
</style>
