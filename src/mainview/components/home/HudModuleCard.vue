<script setup lang="ts">
import { computed } from 'vue';
import { useI18n } from 'vue-i18n';
import {
  Eraser,
  Loader2,
  Play,
  Settings2,
  Square,
} from 'lucide-vue-next';
import {
  type HudModuleDefinition,
  type HudModuleId,
} from '../../modules/hudModules';

const props = defineProps<{
  module: HudModuleDefinition;
}>();

const emit = defineEmits<{
  open: [id: HudModuleId];
  toggle: [module: HudModuleDefinition];
  clear: [module: HudModuleDefinition];
}>();

const { t } = useI18n();

const hasData = computed(() => props.module.data?.hasData.value ?? false);
const dataBusy = computed(() => props.module.data?.busy.value ?? false);
const primaryLabel = computed(() => {
  if (props.module.controller.status.value === 'starting') return t('home.start');
  if (props.module.controller.status.value === 'stopping') return t('home.stop');
  if (props.module.controller.listening.value) return t('home.stop');
  return t('home.start');
});
</script>

<template>
  <article
    class="hud-module-card grid overflow-hidden rounded-lg bg-surface shadow-[0_0_0_1px_rgb(15_23_42/0.065),0_1px_2px_-1px_rgb(15_23_42/0.07),0_5px_16px_rgb(15_23_42/0.04)] md:h-[184px] md:grid-cols-[minmax(0,1fr)_420px]"
  >
    <div class="flex min-w-0 flex-col p-5">
      <div class="flex h-10 shrink-0 items-center gap-3">
        <div class="flex size-10 shrink-0 items-center justify-center rounded-lg bg-accent/8 text-accent shadow-[inset_0_0_0_1px_rgb(59_130_246/0.08)]">
          <component :is="module.icon" class="size-[18px]" aria-hidden="true" />
        </div>

        <div class="min-w-0 flex-1">
          <p class="text-[9px] font-semibold uppercase leading-none text-fg-muted">{{ t(module.categoryKey) }}</p>
          <h2 class="mt-1 text-balance text-[15px] font-semibold leading-none text-fg">{{ t(module.titleKey) }}</h2>
        </div>
      </div>

      <p
        class="mt-3 max-w-[460px] text-pretty text-[11px] leading-5"
        :class="module.controller.error.value ? 'text-danger' : 'text-fg-secondary'"
        :title="module.controller.error.value ?? t(module.descriptionKey)"
        :role="module.controller.error.value ? 'alert' : undefined"
      >
        {{ module.controller.error.value ?? t(module.descriptionKey) }}
      </p>

      <div class="mt-auto flex h-10 max-w-[390px] items-center gap-2">
        <button
          type="button"
          class="inline-flex h-10 w-[184px] shrink-0 cursor-pointer items-center justify-center gap-2 rounded-md px-4 text-[12px] font-semibold transition-[background-color,color,box-shadow,scale] duration-150 active:enabled:scale-[0.96] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent/35 disabled:cursor-not-allowed disabled:opacity-55"
          :class="module.controller.listening.value ? 'bg-danger/9 text-danger hover:bg-danger/14' : 'bg-accent text-white shadow-sm shadow-accent/15 hover:bg-accent-hover'"
          :disabled="module.controller.busy.value"
          @click="emit('toggle', module)"
        >
          <Loader2 v-if="module.controller.busy.value" class="size-4 animate-spin" aria-hidden="true" />
          <Square v-else-if="module.controller.listening.value" class="size-3.5 fill-current" aria-hidden="true" />
          <Play v-else class="size-4 translate-x-px fill-current" aria-hidden="true" />
          {{ primaryLabel }}
        </button>

        <button
          type="button"
          class="inline-flex h-10 w-[92px] shrink-0 cursor-pointer items-center justify-center gap-1.5 rounded-md bg-elevated/65 px-3 text-[12px] font-medium text-fg-secondary shadow-[inset_0_0_0_1px_rgb(15_23_42/0.055)] transition-[background-color,color,scale] duration-150 hover:bg-elevated hover:text-fg active:scale-[0.96] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent/35"
          @click="emit('open', module.id)"
        >
          <Settings2 class="size-4" aria-hidden="true" />
          {{ t('home.openHud') }}
        </button>
        <button
          type="button"
          class="inline-flex size-10 shrink-0 cursor-pointer items-center justify-center rounded-md bg-elevated/65 text-fg-secondary shadow-[inset_0_0_0_1px_rgb(15_23_42/0.055)] transition-[background-color,color,scale] duration-150 hover:bg-danger/6 hover:text-danger active:enabled:scale-[0.96] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-danger/25 disabled:cursor-not-allowed disabled:opacity-40"
          :disabled="!hasData || dataBusy || !module.data"
          :aria-label="t('home.clearData')"
          :title="t('home.clearData')"
          @click="emit('clear', module)"
        >
          <Loader2 v-if="dataBusy" class="size-4 animate-spin" aria-hidden="true" />
          <Eraser v-else class="size-[17px]" aria-hidden="true" />
        </button>
      </div>
    </div>

    <div class="box-border h-[184px] min-h-[184px] max-h-[184px] w-[420px] min-w-[420px] max-w-[420px] justify-self-end bg-surface p-1">
      <component
        :is="module.preview"
        v-if="module.preview"
        class="h-[176px] min-h-[176px] max-h-[176px] w-full min-w-0 max-w-full overflow-hidden rounded"
        v-bind="module.previewAdapter?.props.value ?? {}"
      />
      <div v-else class="flex h-[176px] min-h-[176px] max-h-[176px] w-full min-w-0 items-center justify-center overflow-hidden rounded bg-[#f8fafc] text-fg-muted">
        <component :is="module.icon" class="size-8" aria-hidden="true" />
      </div>
    </div>
  </article>
</template>
