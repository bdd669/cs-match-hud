<script setup lang="ts">
import { computed, ref } from 'vue';
import { useI18n } from 'vue-i18n';
import type { HudModuleDefinition, HudModuleId } from '../modules/hudModules';
import { showToast } from '../composables/useCopyFeedback';
import type { GameDisplayMode } from '../composables/useHudEnvironmentState';
import HudModuleCard from '../components/home/HudModuleCard.vue';
import HudDataClearDialog from '../components/home/HudDataClearDialog.vue';
import WorkbenchGlobalBar from '../components/home/WorkbenchGlobalBar.vue';
import WorkbenchDiagnosticFooter from '../components/home/WorkbenchDiagnosticFooter.vue';

const props = defineProps<{
  modules: readonly HudModuleDefinition[];
  gameDisplayMode?: GameDisplayMode | null;
}>();

const emit = defineEmits<{
  open: [id: HudModuleId];
  openDisplaySettings: [];
  openLayoutSettings: [];
}>();

const { t } = useI18n();

const clearTarget = ref<HudModuleDefinition | null>(null);
const busyBatch = ref(false);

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

async function handleBatchStart() {
  if (busyBatch.value) return;
  busyBatch.value = true;
  try {
    for (const mod of props.modules) {
      if (!mod.controller.listening.value) {
        const res = await mod.controller.start();
        if (!res.ok && res.reason !== 'display-mode-required') {
          showToast(res.error, 'warning');
        }
      }
    }
  } finally {
    busyBatch.value = false;
  }
}

async function handleBatchStop() {
  if (busyBatch.value) return;
  busyBatch.value = true;
  try {
    for (const mod of props.modules) {
      if (mod.controller.listening.value) {
        const res = await mod.controller.stop();
        if (!res.ok) {
          showToast(res.error, 'warning');
        }
      }
    }
  } finally {
    busyBatch.value = false;
  }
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
    <div class="mx-auto flex min-h-full w-full max-w-295 flex-col gap-4 p-4 sm:p-6">
      <!-- 全局状态与主控顶栏 -->
      <WorkbenchGlobalBar
        :modules="modules"
        :running-count="runningCount"
        :busy-batch="busyBatch"
        @batch-start="handleBatchStart"
        @batch-stop="handleBatchStop"
        @open-hud-layout="emit('openLayoutSettings')"
      />

      <!-- 主内容区：小巧精致的 Flex 换行卡片流 -->
      <main class="flex flex-1 flex-wrap items-start gap-4" :aria-label="t('home.moduleList')">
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
      </main>

      <!-- 底部运行环境诊断通道栏 -->
      <WorkbenchDiagnosticFooter
        :game-display-mode="gameDisplayMode ?? null"
        @open-display-settings="emit('openDisplaySettings')"
      />
    </div>

    <!-- 清除数据确认弹窗 -->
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
