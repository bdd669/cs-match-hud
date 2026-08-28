<script setup lang="ts">
import { computed, defineAsyncComponent, onMounted, ref, watch } from 'vue';
import CopyToast from './components/CopyToast.vue';
import CloseConfirmDialog from './components/CloseConfirmDialog.vue';
import TitleBar from './components/TitleBar.vue';
import HudWorkbenchView from './views/HudWorkbenchView.vue';
import SettingsView from './views/SettingsView.vue';
import {
  HUD_MODULES,
  getHudModule,
  type HudModuleId,
} from './modules/hudModules';
import { useCloseConfirm } from './composables/useCloseConfirm';
import { useUpdateCheck } from './composables/useUpdateCheck';
import { startupMark } from './utils/startup-metrics';
import { useI18n } from 'vue-i18n';
import GameDisplayModeDialog from './components/hud-environment/GameDisplayModeDialog.vue';
import GameDisplayModeSwitchDialog from './components/hud-environment/GameDisplayModeSwitchDialog.vue';
import { useGameBarWidget } from './composables/useGameBarWidget';
import { useHudEnvironment } from './composables/useHudEnvironment';
import type { GameDisplayMode } from './composables/useHudEnvironmentState';
import {
  createPendingHudDisplayModeSwitch,
  hideHudModuleDesktopOverlays,
  stopHudModulesForDisplayModeSwitch,
  type PendingHudDisplayModeSwitch,
} from './modules/hudDisplayModeSwitch';
import { refreshHomeMapBackgrounds } from './components/home/mapBackgrounds';

startupMark('app setup start');

const UpdateDialog = defineAsyncComponent(() => import('./components/UpdateDialog.vue'));

type AppView = 'home' | 'settings' | 'hud';
type SettingsTab = 'displayMode' | 'general' | 'hudLayout' | 'changelog' | 'about';

const { t } = useI18n();
const currentView = ref<AppView>('home');
const activeHudId = ref<HudModuleId>('counter-strafing');
const hudViewMounted = ref(false);
const activeHud = computed(() => getHudModule(activeHudId.value));
const widget = useGameBarWidget({ autoInit: false });
const environment = useHudEnvironment(widget);
const requestedSettingsTab = ref<SettingsTab>('displayMode');
const settingsNavigationRequestId = ref(0);
const pendingModeSwitch = ref<PendingHudDisplayModeSwitch | null>(null);
const modeSwitchBusy = ref(false);
const failedModeSwitchModules = ref<HudModuleId[]>([]);
const failedModeSwitchNames = computed(() =>
  failedModeSwitchModules.value.map((id) => t(getHudModule(id).titleKey)),
);

const {
  formattedVersion,
  dialogOpen,
  state: updateState,
  isBusy: updateBusy,
  ensureVersion,
  check,
  openDialog,
  closeDialog,
  retryDownload,
} = useUpdateCheck();
const { closeConfirmOpen, cancelClose, confirmClose, onCloseDialogAfterLeave } = useCloseConfirm();

const updateDialogMounted = ref(false);
watch(dialogOpen, (open) => {
  if (open) updateDialogMounted.value = true;
});
watch(
  () => updateState.hasUpdate,
  (hasUpdate) => {
    if (hasUpdate) updateDialogMounted.value = true;
  },
);

function openHud(id: HudModuleId) {
  activeHudId.value = id;
  hudViewMounted.value = true;
  currentView.value = 'hud';
}

function openSettings(tab: SettingsTab = 'displayMode') {
  requestedSettingsTab.value = tab;
  settingsNavigationRequestId.value += 1;
  currentView.value = 'settings';
}

function openHudDisplaySettings() {
  openSettings('displayMode');
}

function openHudLayoutSettings() {
  openSettings('hudLayout');
}

function goHome() {
  const returning = currentView.value !== 'home';
  currentView.value = 'home';
  if (returning) refreshHomeMapBackgrounds();
}

function selectInitialDisplayMode(mode: GameDisplayMode) {
  environment.setGameDisplayMode(mode);
  environment.closeDisplayModeDialog();
}

async function applyDisplayModeChange(mode: GameDisplayMode): Promise<boolean> {
  if (
    environment.gameDisplayMode.value === 'windowed' &&
    mode === 'exclusiveFullscreen'
  ) {
    const result = await hideHudModuleDesktopOverlays(HUD_MODULES);
    if (!result.ok) {
      failedModeSwitchModules.value = result.failedModuleIds;
      return false;
    }
  }
  environment.setGameDisplayMode(mode);
  return true;
}

async function requestDisplayModeChange(mode: GameDisplayMode) {
  if (mode === environment.gameDisplayMode.value) return;
  failedModeSwitchModules.value = [];
  const pending = createPendingHudDisplayModeSwitch(mode, HUD_MODULES);
  if (pending) {
    pendingModeSwitch.value = pending;
    return;
  }
  await applyDisplayModeChange(mode);
}

function cancelModeSwitch() {
  if (modeSwitchBusy.value) return;
  pendingModeSwitch.value = null;
  failedModeSwitchModules.value = [];
}

async function confirmModeSwitch() {
  const pending = pendingModeSwitch.value;
  if (!pending || modeSwitchBusy.value) return;
  modeSwitchBusy.value = true;
  failedModeSwitchModules.value = [];
  try {
    const result = await stopHudModulesForDisplayModeSwitch(pending.moduleIds, HUD_MODULES);
    if (!result.ok) {
      failedModeSwitchModules.value = result.failedModuleIds;
      return;
    }
    if (!await applyDisplayModeChange(pending.mode)) return;
    pendingModeSwitch.value = null;
  } finally {
    modeSwitchBusy.value = false;
  }
}

onMounted(() => {
  startupMark('app mounted');
  requestAnimationFrame(() => {
    requestAnimationFrame(() => startupMark('first interaction ready'));
  });

  void ensureVersion();
  window.setTimeout(() => void check({ silent: true }), 12000);
  void Promise.all(HUD_MODULES.map((module) => module.controller.refresh()));
  if (!environment.gameDisplayMode.value) {
    environment.requestDisplayModeDialog();
  }
});

startupMark('app setup end');
</script>

<template>
  <div class="flex h-full flex-col bg-base">
    <TitleBar
      :view="currentView"
      :version="formattedVersion"
      :has-update="updateState.hasUpdate"
      :island-state="environment.islandState.value"
      @go-home="goHome"
      @open-settings="openSettings"
      @open-update-dialog="openDialog"
      @open-hud-display-settings="openHudDisplaySettings"
    />

    <main class="relative min-h-0 flex-1 overflow-hidden">
      <div
        class="view-shell"
        :class="currentView === 'home' ? 'view-shell--active' : 'view-shell--exit-left'"
        :aria-hidden="currentView !== 'home'"
      >
        <HudWorkbenchView
          class="h-full"
          :modules="HUD_MODULES"
          :game-display-mode="environment.gameDisplayMode.value"
          @open="openHud"
          @open-display-settings="openHudDisplaySettings"
          @open-layout-settings="openHudLayoutSettings"
        />
      </div>

      <div
        class="view-shell"
        :class="currentView === 'settings' ? 'view-shell--active' : 'view-shell--exit-right'"
        :aria-hidden="currentView !== 'settings'"
      >
        <SettingsView
          class="h-full"
          :requested-tab="requestedSettingsTab"
          :navigation-request-id="settingsNavigationRequestId"
          :widget="widget"
          :game-display-mode="environment.gameDisplayMode.value"
          @change-display-mode="requestDisplayModeChange"
        />
      </div>

      <div
        class="view-shell"
        :class="currentView === 'hud' ? 'view-shell--active' : 'view-shell--exit-right'"
        :aria-hidden="currentView !== 'hud'"
      >
        <component
          v-if="hudViewMounted"
          :is="activeHud.view"
          :key="activeHud.id"
          class="h-full"
          :visible="currentView === 'hud'"
          :entry-hud-id="activeHud.id"
          :widget="widget"
          @open-hud-display-settings="openHudDisplaySettings"
          @open-hud-layout-settings="openHudLayoutSettings"
          @choose-display-mode="environment.requestDisplayModeDialog"
        />
      </div>
    </main>

    <CopyToast />
    <GameDisplayModeDialog
      :open="environment.displayModeDialogOpen.value"
      @dismiss="environment.closeDisplayModeDialog"
      @select="selectInitialDisplayMode"
    />
    <GameDisplayModeSwitchDialog
      :open="Boolean(pendingModeSwitch)"
      :target-mode="pendingModeSwitch?.mode ?? null"
      :running-count="pendingModeSwitch?.moduleIds.length ?? 0"
      :busy="modeSwitchBusy"
      :failed-modules="failedModeSwitchNames"
      @cancel="cancelModeSwitch"
      @confirm="confirmModeSwitch"
    />
    <UpdateDialog
      v-if="updateDialogMounted"
      :open="dialogOpen"
      :current-version="updateState.currentVersion"
      :latest-version="updateState.latestVersion"
      :release-notes="updateState.releaseNotes"
      :release-url="updateState.releaseUrl"
      :download-url="updateState.downloadUrl"
      :published-at="updateState.publishedAt"
      :phase="updateState.phase"
      :progress-percent="updateState.progressPercent"
      :downloaded-bytes="updateState.downloadedBytes"
      :total-bytes="updateState.totalBytes"
      :download-error="updateState.downloadError"
      :busy="updateBusy"
      @close="closeDialog"
      @retry="retryDownload"
    />
    <CloseConfirmDialog
      :open="closeConfirmOpen"
      @cancel="cancelClose"
      @confirm="confirmClose"
      @after-leave="onCloseDialogAfterLeave"
    />
  </div>
</template>
