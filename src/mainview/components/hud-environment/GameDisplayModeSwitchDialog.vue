<script setup lang="ts">
import { AlertTriangle, Loader2, X } from 'lucide-vue-next';
import { onMounted, onUnmounted } from 'vue';
import { useI18n } from 'vue-i18n';
import type { GameDisplayMode } from '../../composables/useHudEnvironmentState';

const props = defineProps<{
  open: boolean;
  targetMode: GameDisplayMode | null;
  runningCount: number;
  busy: boolean;
  failedModules: string[];
}>();

const emit = defineEmits<{ cancel: []; confirm: [] }>();
const { t } = useI18n();

function onKeydown(event: KeyboardEvent) {
  if (event.key === 'Escape' && props.open && !props.busy) emit('cancel');
}

onMounted(() => window.addEventListener('keydown', onKeydown));
onUnmounted(() => window.removeEventListener('keydown', onKeydown));
</script>

<template>
  <Teleport to="body">
    <Transition name="hud-environment-dialog">
      <div
        v-if="open"
        class="fixed inset-0 z-230 flex items-center justify-center bg-fg/30 p-4"
        role="presentation"
      >
        <button
          type="button"
          class="absolute inset-0 cursor-default border-0 bg-transparent p-0 appearance-none"
          :disabled="busy"
          :aria-label="t('common.cancel')"
          @click="emit('cancel')"
        />
        <section
          class="hud-environment-dialog__panel relative z-10 w-full max-w-[420px] overflow-hidden rounded-lg bg-surface shadow-[0_0_0_1px_rgba(0,0,0,0.07),0_18px_60px_rgba(24,24,27,0.16)]"
          role="alertdialog"
          aria-modal="true"
          aria-labelledby="display-mode-switch-title"
        >
          <div class="flex items-start gap-3 px-5 pb-4 pt-5">
            <div class="flex h-9 w-9 shrink-0 items-center justify-center rounded-lg bg-warning/12 text-amber-700">
              <AlertTriangle class="h-4 w-4" aria-hidden="true" />
            </div>
            <div class="min-w-0 flex-1">
              <h2 id="display-mode-switch-title" class="text-balance text-[16px] font-semibold text-fg">
                {{ t('hudEnvironment.switchTitle') }}
              </h2>
              <p class="mt-1 text-pretty text-[12px] leading-relaxed text-fg-muted">
                {{ t('hudEnvironment.switchDescription', { count: runningCount }) }}
              </p>
            </div>
            <button
              type="button"
              class="-mr-2 -mt-2 flex h-10 w-10 shrink-0 items-center justify-center rounded-lg text-fg-muted transition-[background-color,color,scale] duration-150 hover:bg-elevated hover:text-fg active:scale-[0.96] disabled:opacity-50"
              :disabled="busy"
              :aria-label="t('common.close')"
              @click="emit('cancel')"
            >
              <X class="h-4 w-4" aria-hidden="true" />
            </button>
          </div>

          <div
            v-if="failedModules.length"
            class="mx-5 mb-4 rounded-lg bg-danger/6 px-3.5 py-3 shadow-[inset_0_0_0_1px_rgba(245,34,45,0.16)]"
            role="alert"
          >
            <p class="text-pretty text-[12px] font-medium text-danger">{{ t('hudEnvironment.stopFailed') }}</p>
            <p class="mt-1 text-[11px] text-fg-secondary">{{ failedModules.join('、') }}</p>
          </div>

          <footer class="flex justify-end gap-2 border-t border-border-subtle bg-elevated/45 px-5 py-4">
            <button
              type="button"
              class="min-h-10 rounded-lg px-4 text-[13px] font-medium text-fg-secondary transition-[background-color,color,scale] duration-150 hover:bg-elevated hover:text-fg active:scale-[0.96] disabled:opacity-50"
              :disabled="busy"
              @click="emit('cancel')"
            >
              {{ t('common.cancel') }}
            </button>
            <button
              type="button"
              class="inline-flex min-h-10 items-center gap-2 rounded-lg bg-accent pl-4 pr-3.5 text-[13px] font-semibold text-white transition-[background-color,scale] duration-150 hover:bg-accent-hover active:scale-[0.96] disabled:cursor-not-allowed disabled:opacity-50"
              :disabled="busy"
              @click="emit('confirm')"
            >
              <Loader2 v-if="busy" class="h-4 w-4 animate-spin" aria-hidden="true" />
              {{ busy ? t('hudEnvironment.stopping') : t('hudEnvironment.stopAndSwitch') }}
            </button>
          </footer>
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
