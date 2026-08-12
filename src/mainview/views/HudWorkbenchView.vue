<script setup lang="ts">
import { computed, ref } from 'vue';
import { useI18n } from 'vue-i18n';
import { Activity } from 'lucide-vue-next';
import type { HudModuleDefinition, HudModuleId } from '../modules/hudModules';
import { showToast } from '../composables/useCopyFeedback';
import HudModuleCard from '../components/home/HudModuleCard.vue';
import HudDataClearDialog from '../components/home/HudDataClearDialog.vue';

const props = defineProps<{
  modules: readonly HudModuleDefinition[];
}>();

const emit = defineEmits<{
  open: [id: HudModuleId];
}>();

const { t } = useI18n();
const clearTarget = ref<HudModuleDefinition | null>(null);

const runningCount = computed(
  () => props.modules.filter((module) => module.controller.listening.value).length,
);

async function toggleModule(module: HudModuleDefinition) {
  const result = module.controller.listening.value
    ? await module.controller.stop()
    : await module.controller.start();

  if (result.ok || result.reason === 'display-mode-required') return;
  showToast(result.error, 'warning');
}

function requestClear(module: HudModuleDefinition) {
  if (!module.data?.hasData.value || module.data.busy.value) return;
  clearTarget.value = module;
}

async function confirmClear() {
  const module = clearTarget.value;
  if (!module?.data) return;
  const result = await module.data.clear();
  if (result.ok) {
    clearTarget.value = null;
    showToast(t('home.clearSuccess', { name: t(module.titleKey) }));
    return;
  }
  showToast(result.error, 'error');
}
</script>

<template>
  <div class="h-full overflow-y-auto bg-base">
    <div class="mx-auto flex min-h-full w-full max-w-[1120px] flex-col px-6 py-5">
      <header class="workbench-enter workbench-enter--header flex min-h-11 flex-wrap items-end justify-between gap-4">
        <div class="min-w-0">
          <h1 class="text-[20px] font-semibold leading-tight text-fg">{{ t('home.title') }}</h1>
          <p class="mt-1 text-[12px] leading-relaxed text-fg-muted">{{ t('home.description') }}</p>
        </div>

        <div
          class="flex min-h-8 shrink-0 items-center gap-2 rounded-full bg-surface px-3 text-[11px] text-fg-muted shadow-[0_0_0_1px_rgb(15_23_42/0.06)]"
          role="status"
        >
          <Activity class="size-3.5" :class="runningCount ? 'text-emerald-600' : 'text-fg-muted'" aria-hidden="true" />
          <span class="tabular-nums">
            {{ runningCount ? t('home.runningCount', { count: runningCount }) : t('home.allStopped') }}
          </span>
        </div>
      </header>

      <section class="mt-4 flex-1" :aria-label="t('home.moduleList')">
        <div class="grid gap-4">
          <HudModuleCard
            v-for="(module, index) in modules"
            :key="module.id"
            class="workbench-enter"
            :class="`workbench-enter--card-${Math.min(index + 1, 3)}`"
            :module="module"
            @open="emit('open', $event)"
            @toggle="toggleModule"
            @clear="requestClear"
          />
        </div>
      </section>
    </div>

    <HudDataClearDialog
      :open="Boolean(clearTarget)"
      :module-name="clearTarget ? t(clearTarget.titleKey) : ''"
      :listening="clearTarget?.controller.listening ?? false"
      :busy="clearTarget?.data?.busy ?? false"
      @cancel="clearTarget = null"
      @confirm="confirmClear"
    />
  </div>
</template>
