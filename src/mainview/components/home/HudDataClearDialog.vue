<script setup lang="ts">
import { DatabaseZap, Loader2, X } from 'lucide-vue-next';
import { onMounted, onUnmounted } from 'vue';
import { useI18n } from 'vue-i18n';

const props = defineProps<{
  open: boolean;
  moduleName: string;
  listening: boolean;
  busy: boolean;
}>();

const emit = defineEmits<{
  cancel: [];
  confirm: [];
}>();

const { t } = useI18n();

function cancel() {
  if (!props.busy) emit('cancel');
}

function onKeydown(event: KeyboardEvent) {
  if (event.key === 'Escape' && props.open) cancel();
}

onMounted(() => window.addEventListener('keydown', onKeydown));
onUnmounted(() => window.removeEventListener('keydown', onKeydown));
</script>

<template>
  <Teleport to="body">
    <Transition name="hud-clear-dialog">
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
          @click="cancel"
        />
        <section
          class="hud-clear-dialog__panel relative z-10 w-full max-w-[408px] overflow-hidden rounded-lg bg-surface shadow-[0_0_0_1px_rgba(15,23,42,0.08),0_20px_64px_rgba(15,23,42,0.16)]"
          role="alertdialog"
          aria-modal="true"
          aria-labelledby="hud-data-clear-title"
        >
          <div class="flex items-start gap-3 px-5 pb-4 pt-5">
            <div class="flex size-9 shrink-0 items-center justify-center rounded-lg bg-danger/8 text-danger">
              <DatabaseZap class="size-4" aria-hidden="true" />
            </div>
            <div class="min-w-0 flex-1">
              <h2 id="hud-data-clear-title" class="text-[16px] font-semibold text-fg">
                {{ t('home.clearDialogTitle', { name: moduleName }) }}
              </h2>
              <p class="mt-1.5 text-pretty text-[12px] leading-relaxed text-fg-secondary">
                {{ t('home.clearDialogDescription') }}
              </p>
              <p v-if="listening" class="mt-1 text-[11px] leading-relaxed text-fg-muted">
                {{ t('home.clearDialogListening') }}
              </p>
            </div>
            <button
              type="button"
              class="-mr-2 -mt-2 flex size-10 shrink-0 cursor-pointer items-center justify-center rounded-lg text-fg-muted transition-[background-color,color] duration-150 hover:bg-elevated hover:text-fg focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent/35 disabled:cursor-not-allowed disabled:opacity-50"
              :disabled="busy"
              :aria-label="t('common.close')"
              @click="cancel"
            >
              <X class="size-4" aria-hidden="true" />
            </button>
          </div>

          <footer class="flex justify-end gap-2 border-t border-border-subtle bg-elevated/45 px-5 py-4">
            <button
              type="button"
              class="min-h-10 cursor-pointer rounded-lg px-4 text-[13px] font-medium text-fg-secondary transition-[background-color,color] duration-150 hover:bg-elevated hover:text-fg focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent/35 disabled:cursor-not-allowed disabled:opacity-50"
              :disabled="busy"
              @click="cancel"
            >
              {{ t('common.cancel') }}
            </button>
            <button
              type="button"
              class="inline-flex min-h-10 min-w-[104px] cursor-pointer items-center justify-center gap-2 rounded-lg bg-danger px-4 text-[13px] font-semibold text-white transition-[background-color] duration-150 hover:bg-danger/90 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-danger/35 disabled:cursor-not-allowed disabled:opacity-50"
              :disabled="busy"
              @click="emit('confirm')"
            >
              <Loader2 v-if="busy" class="size-4 animate-spin" aria-hidden="true" />
              {{ t('home.clearData') }}
            </button>
          </footer>
        </section>
      </div>
    </Transition>
  </Teleport>
</template>

<style scoped>
.hud-clear-dialog-enter-active,
.hud-clear-dialog-leave-active {
  transition: opacity 180ms ease-out;
}

.hud-clear-dialog-enter-from,
.hud-clear-dialog-leave-to {
  opacity: 0;
}

.hud-clear-dialog-enter-active .hud-clear-dialog__panel,
.hud-clear-dialog-leave-active .hud-clear-dialog__panel {
  transition: opacity 200ms cubic-bezier(0.2, 0, 0, 1), transform 200ms cubic-bezier(0.2, 0, 0, 1);
}

.hud-clear-dialog-enter-from .hud-clear-dialog__panel,
.hud-clear-dialog-leave-to .hud-clear-dialog__panel {
  opacity: 0;
  transform: translateY(8px) scale(0.97);
}

@media (prefers-reduced-motion: reduce) {
  .hud-clear-dialog-enter-active,
  .hud-clear-dialog-leave-active,
  .hud-clear-dialog-enter-active .hud-clear-dialog__panel,
  .hud-clear-dialog-leave-active .hud-clear-dialog__panel {
    transition-duration: 0ms;
  }
}
</style>
