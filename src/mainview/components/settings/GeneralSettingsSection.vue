<script setup lang="ts">
import { Filter, FolderOpen, Loader2, RotateCcw, ShieldAlert } from 'lucide-vue-next';
import { computed, ref } from 'vue';
import { useI18n } from 'vue-i18n';
import { useCounterStrafing } from '../../composables/useCounterStrafing';
import RestoreDefaultsDialog from './RestoreDefaultsDialog.vue';

const { t } = useI18n();
const {
  settings,
  gsiStatus,
  busy,
  error,
  setGsiEnhancementEnabled,
  repairGsiConfig,
  chooseGsiDirectory,
  openGsiConfigLocation,
  restoreAllDefaults,
} = useCounterStrafing();

const resetDialogOpen = ref(false);

async function confirmRestoreDefaults() {
  if (await restoreAllDefaults()) resetDialogOpen.value = false;
}

const configurationFailed = computed(() =>
  settings.value.gsiEnhancementEnabled
  && ['notConfigured', 'portConflict', 'error'].includes(gsiStatus.value.connectionState),
);

const fallbackText = computed(() => (
  gsiStatus.value.connectionState === 'portConflict'
    ? t('generalSettings.filterPortConflict')
    : t('generalSettings.filterSetupFailed')
));

const showRecoveryActions = computed(() => (
  settings.value.gsiEnhancementEnabled
  && !busy.value
  && (Boolean(error.value) || configurationFailed.value)
));

const configDisplayText = computed(() => {
  if (!settings.value.gsiEnhancementEnabled) return t('generalSettings.configDisabled');
  if (busy.value) return t('generalSettings.filterConfiguring');
  if (showRecoveryActions.value) return error.value || fallbackText.value;
  return gsiStatus.value.configPath || t('generalSettings.configPending');
});
</script>

<template>
  <section class="space-y-3" :aria-label="t('settings.general')">
    <div class="overflow-hidden rounded-lg border border-border bg-surface shadow-sm">
      <label
        class="flex min-h-20 cursor-pointer items-center gap-3.5 px-5 py-4 transition-colors duration-180 hover:bg-elevated/45"
        :class="busy ? 'cursor-not-allowed opacity-60' : ''"
      >
        <span class="flex h-9 w-9 shrink-0 items-center justify-center rounded-lg bg-accent/10 text-accent">
          <Filter class="h-4 w-4" aria-hidden="true" />
        </span>
        <span class="min-w-0 flex-1">
          <span class="block text-[13px] font-semibold text-fg">
            {{ t('generalSettings.filterInvalidData') }}
          </span>
          <span class="mt-0.5 block text-pretty text-[11px] leading-relaxed text-fg-muted">
            {{ t('generalSettings.filterInvalidDataDesc') }}
          </span>
        </span>
        <span class="relative inline-flex h-10 shrink-0 items-center">
          <input
            type="checkbox"
            class="peer sr-only"
            :checked="settings.gsiEnhancementEnabled"
            :disabled="busy"
            :aria-label="t('generalSettings.filterInvalidData')"
            @change="setGsiEnhancementEnabled(($event.target as HTMLInputElement).checked)"
          />
          <span
            class="relative inline-block h-6 w-11 rounded-full bg-slate-300 transition-colors duration-200 after:absolute after:left-0.5 after:top-0.5 after:h-5 after:w-5 after:rounded-full after:bg-white after:shadow-sm after:transition-transform after:duration-200 peer-checked:bg-accent peer-checked:after:translate-x-5 peer-focus-visible:ring-2 peer-focus-visible:ring-accent/40 peer-disabled:opacity-60"
            aria-hidden="true"
          />
        </span>
      </label>

      <div class="border-t border-border-subtle px-5 py-2">
        <div class="flex h-10 min-w-0 items-center gap-2">
          <span class="shrink-0 text-[11px] text-fg-muted">
            {{ t('generalSettings.configFile') }}
          </span>
          <button
            type="button"
            class="group flex h-10 min-w-0 flex-1 items-center justify-end gap-1.5 rounded-lg px-2 text-right text-fg-muted outline-none transition-[background-color,color,scale] duration-150 focus-visible:ring-2 focus-visible:ring-accent/35 enabled:cursor-pointer enabled:hover:bg-elevated/70 enabled:hover:text-fg-secondary enabled:active:scale-[0.96] disabled:cursor-default disabled:opacity-65"
            :class="showRecoveryActions ? 'text-amber-700 dark:text-amber-400' : ''"
            :disabled="!settings.gsiEnhancementEnabled || busy"
            :title="configDisplayText"
            :aria-label="gsiStatus.configPath ? t('generalSettings.openConfigLocation') : t('generalSettings.selectCs2Folder')"
            @click="openGsiConfigLocation()"
          >
            <Loader2 v-if="busy" class="h-3.5 w-3.5 shrink-0 animate-spin text-accent" aria-hidden="true" />
            <ShieldAlert v-else-if="showRecoveryActions" class="h-3.5 w-3.5 shrink-0" aria-hidden="true" />
            <code class="truncate text-[10px] font-normal">
              {{ configDisplayText }}
            </code>
            <FolderOpen
              v-if="!busy && !showRecoveryActions"
              class="h-3.5 w-3.5 shrink-0 transition-colors duration-150 group-enabled:group-hover:text-accent"
              aria-hidden="true"
            />
          </button>
          <button
            v-if="showRecoveryActions"
            type="button"
            class="inline-flex h-10 w-10 shrink-0 cursor-pointer items-center justify-center rounded-lg text-fg-muted outline-none transition-[background-color,color,scale] duration-150 hover:bg-elevated hover:text-fg active:scale-[0.96] focus-visible:ring-2 focus-visible:ring-accent/35"
            :title="t('common.retry')"
            :aria-label="t('common.retry')"
            @click="repairGsiConfig()"
          >
            <RotateCcw class="h-3.5 w-3.5" aria-hidden="true" />
          </button>
          <button
            v-if="showRecoveryActions"
            type="button"
            class="inline-flex h-10 w-10 shrink-0 cursor-pointer items-center justify-center rounded-lg text-fg-muted outline-none transition-[background-color,color,scale] duration-150 hover:bg-elevated hover:text-fg active:scale-[0.96] focus-visible:ring-2 focus-visible:ring-accent/35"
            :title="t('generalSettings.selectCs2Folder')"
            :aria-label="t('generalSettings.selectCs2Folder')"
            @click="chooseGsiDirectory()"
          >
            <FolderOpen class="h-3.5 w-3.5" aria-hidden="true" />
          </button>
        </div>
      </div>
    </div>

    <div class="overflow-hidden rounded-lg border border-border bg-surface shadow-sm">
      <div class="flex items-start gap-3.5 px-5 py-4">
        <span class="flex h-9 w-9 shrink-0 items-center justify-center rounded-lg bg-accent/10 text-accent">
          <RotateCcw class="h-4 w-4" aria-hidden="true" />
        </span>
        <div class="min-w-0 flex-1">
          <h3 class="text-[13px] font-semibold text-fg">{{ t('generalSettings.resetAll') }}</h3>
          <p class="mt-0.5 text-pretty text-[11px] leading-relaxed text-fg-muted">
            {{ t('generalSettings.resetAllDesc') }}
          </p>
        </div>
        <button
          type="button"
          class="inline-flex h-10 shrink-0 cursor-pointer items-center justify-center rounded-lg border border-border bg-elevated px-3.5 text-[12px] font-semibold text-fg-secondary transition-[background-color,color,scale] duration-150 hover:bg-muted hover:text-fg active:scale-[0.96] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent/35 disabled:cursor-not-allowed disabled:opacity-50"
          :disabled="busy"
          @click="resetDialogOpen = true"
        >
          {{ t('generalSettings.resetAll') }}
        </button>
      </div>
    </div>

    <RestoreDefaultsDialog
      :open="resetDialogOpen"
      :busy="busy"
      @cancel="resetDialogOpen = false"
      @confirm="confirmRestoreDefaults()"
    />
  </section>
</template>
