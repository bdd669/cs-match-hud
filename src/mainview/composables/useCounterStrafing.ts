import { computed, onMounted, onUnmounted, ref, watch } from 'vue';
import { open } from '@tauri-apps/plugin-dialog';
import { revealItemInDir } from '@tauri-apps/plugin-opener';
import { localize as l, localizeErrorMessage } from '../i18n';
import { useHudEnvironmentState } from './useHudEnvironmentState';
import {
  counterStrafingListening,
  counterStrafingSessionBusy,
  toggleCounterStrafingListening,
} from './useCounterStrafingSession';
import {
  cancelBindingCapture,
  clearCounterStrafingAssessmentRecords,
  clearCounterStrafingRecords,
  getCounterStrafingGsiStatus,
  hideCounterStrafingAssessmentHud,
  hideCounterStrafingHud,
  loadCounterStrafingSettings,
  installOrRepairCounterStrafingGsi,
  locateCounterStrafingHud,
  relaunchAsAdmin,
  resetKeyMap,
  resetCounterStrafingSettings,
  saveCounterStrafingSettings,
  showCounterStrafingAssessmentHud,
  showCounterStrafingHud,
  startBindingCapture,
  type CounterStrafingHudKind,
} from '@core/counter-strafing/native';
import {
  MOVEMENT_MODEL_DEFAULTS,
  mergeCounterStrafingSettings,
  type BindingRole,
  type CounterStrafingSettings,
  type CounterStrafingSnapshot,
  type GsiStatus,
} from '@core/counter-strafing/types';
import { showToast } from './useCopyFeedback';
import {
  applyCounterStrafingAssessmentSnapshot,
  applyCounterStrafingShootingSnapshot,
  clearCounterStrafingRuntimeData,
  configureCounterStrafingHistoryLimits,
  counterStrafingRuntimeAssessmentSnapshot,
  counterStrafingRuntimeSettings,
  counterStrafingRuntimeSnapshot,
  initializeCounterStrafingRuntimeState,
  refreshCounterStrafingRuntimeState,
} from './useCounterStrafingRuntimeState';

const BINDING_ROLES: BindingRole[] = [
  'forward',
  'back',
  'left',
  'right',
  'crouch',
  'fire',
];

const INPUT_LISTEN_ADMIN_HINT = '以管理员身份运行';

const HUD_INIT_RETRY_HINT = '正在初始化';
const hasTauriRuntime =
  typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

async function withHudInitRetry<T>(action: () => Promise<T>, attempts = 10): Promise<T> {
  let lastError: unknown;
  for (let attempt = 0; attempt < attempts; attempt += 1) {
    try {
      return await action();
    } catch (error) {
      lastError = error;
      const message = error instanceof Error ? error.message : String(error);
      if (!message.includes(HUD_INIT_RETRY_HINT) || attempt === attempts - 1) {
        throw error;
      }
      await new Promise((resolve) => setTimeout(resolve, 200));
    }
  }
  throw lastError;
}

export function useCounterStrafing() {
  const { hudHost } = useHudEnvironmentState();
  const snapshot = counterStrafingRuntimeSnapshot;
  const assessmentSnapshot = counterStrafingRuntimeAssessmentSnapshot;
  const settings = counterStrafingRuntimeSettings;
  const gsiStatus = computed<GsiStatus>({
    get: () => snapshot.value.gsiStatus,
    set: (value) => {
      snapshot.value = { ...snapshot.value, gsiStatus: value };
    },
  });
  const lastShot = computed(() => snapshot.value.lastShot);
  const lastAssessmentRecord = computed(() => assessmentSnapshot.value.lastRecord);
  const opBusy = ref(false);
  const busy = computed(() => opBusy.value);
  const recordingBusy = computed(() => counterStrafingSessionBusy.value);
  const relaunchBusy = ref(false);
  const error = ref<string | null>(null);
  const inputListenNeedsAdmin = ref(false);
  const bindingRoleLabels = computed<Record<BindingRole, string>>(() => ({
    forward: l('前进', 'Forward'),
    back: l('后退', 'Back'),
    left: l('左移', 'Left'),
    right: l('右移', 'Right'),
    crouch: l('蹲', 'Crouch'),
    fire: l('开火', 'Fire'),
    jumpPrimary: l('跳跃主绑定', 'Jump primary'),
    jumpSecondary: l('跳跃副绑定', 'Jump secondary'),
  }));

  let settingsPersistTimer: ReturnType<typeof setTimeout> | null = null;

  async function refreshAssessment() {
    await refreshCounterStrafingRuntimeState();
  }

  async function refresh() {
    await refreshCounterStrafingRuntimeState();
  }

  async function loadSettings() {
    settings.value = mergeCounterStrafingSettings(await loadCounterStrafingSettings());
    configureCounterStrafingHistoryLimits({
      shooting: settings.value.historyLimit,
      assessment: settings.value.assessmentHistoryLimit,
    });
  }

  async function persistSettings() {
    applyCounterStrafingShootingSnapshot(await saveCounterStrafingSettings(settings.value));
    configureCounterStrafingHistoryLimits({
      shooting: settings.value.historyLimit,
      assessment: settings.value.assessmentHistoryLimit,
    });
  }

  async function applySettings(
    patch: Partial<CounterStrafingSettings>,
    options?: { debounceMs?: number },
  ) {
    settings.value = { ...settings.value, ...patch };
    const debounceMs = options?.debounceMs ?? 0;
    if (debounceMs > 0) {
      if (settingsPersistTimer) {
        clearTimeout(settingsPersistTimer);
      }
      settingsPersistTimer = setTimeout(() => {
        settingsPersistTimer = null;
        void persistSettings();
      }, debounceMs);
      return;
    }
    if (settingsPersistTimer) {
      clearTimeout(settingsPersistTimer);
      settingsPersistTimer = null;
    }
    await persistSettings();
    gsiStatus.value = snapshot.value.gsiStatus;
  }

  async function setGsiEnhancementEnabled(enabled: boolean) {
    opBusy.value = true;
    error.value = null;
    try {
      await applySettings({ gsiEnhancementEnabled: enabled });
    } catch (e) {
      error.value = localizeErrorMessage(e);
    } finally {
      opBusy.value = false;
    }
  }

  async function repairGsiConfig(cs2Path?: string) {
    opBusy.value = true;
    error.value = null;
    try {
      gsiStatus.value = await installOrRepairCounterStrafingGsi(cs2Path);
      snapshot.value = { ...snapshot.value, gsiStatus: gsiStatus.value };
      showToast(l('GSI 配置已写入，请重启 CS2', 'GSI configured. Restart CS2 to apply it.'));
    } catch (e) {
      error.value = localizeErrorMessage(e);
      try {
        gsiStatus.value = await getCounterStrafingGsiStatus();
        snapshot.value = { ...snapshot.value, gsiStatus: gsiStatus.value };
      } catch {
        // Keep the original configuration error visible.
      }
    } finally {
      opBusy.value = false;
    }
  }

  async function chooseGsiDirectory() {
    try {
      const selected = await open({
        directory: true,
        multiple: false,
        title: l('选择 CS2 安装目录', 'Select the CS2 installation folder'),
      });
      if (typeof selected === 'string') {
        await repairGsiConfig(selected);
      }
    } catch (e) {
      error.value = localizeErrorMessage(e);
    }
  }

  async function openGsiConfigLocation() {
    const path = gsiStatus.value.configPath?.trim();
    if (!path) {
      await chooseGsiDirectory();
      return;
    }
    try {
      await revealItemInDir(path);
    } catch (e) {
      error.value = localizeErrorMessage(e);
    }
  }

  function patchNumberSetting<K extends keyof CounterStrafingSettings>(
    key: K,
    raw: string,
    debounceMs = 200,
  ) {
    const value = Number(raw);
    if (!Number.isFinite(value)) return;
    void applySettings({ [key]: value } as Partial<CounterStrafingSettings>, { debounceMs });
  }

  function patchStatisticsHistoryLimit(raw: string, debounceMs = 200) {
    const value = Math.round(Number(raw));
    if (!Number.isFinite(value)) return;
    void applySettings({ historyLimit: value, assessmentHistoryLimit: value }, { debounceMs });
  }

  function setInputListenError(e: unknown) {
    const msg = e instanceof Error ? e.message : String(e);
    error.value = msg;
    inputListenNeedsAdmin.value = msg.includes(INPUT_LISTEN_ADMIN_HINT);
  }

  function clearError() {
    error.value = null;
    inputListenNeedsAdmin.value = false;
  }

  async function restoreMovementModelDefaults() {
    await applySettings({ ...MOVEMENT_MODEL_DEFAULTS });
  }

  function applyListeningSnapshot(next: CounterStrafingSnapshot) {
    snapshot.value = next;
    if (hudHost.value !== 'desktopOverlay') return;
    if (settings.value.hudVisible !== next.hudVisible) {
      settings.value.hudVisible = next.hudVisible;
    }
    if (
      next.assessmentHudVisible !== undefined &&
      settings.value.assessmentHudVisible !== next.assessmentHudVisible
    ) {
      settings.value.assessmentHudVisible = next.assessmentHudVisible;
    }
  }

  async function toggleListening() {
    clearError();
    const result = await toggleCounterStrafingListening({ toastOnError: false });
    if (!result.ok) {
      setInputListenError(new Error(result.error));
      return result;
    }
    applyListeningSnapshot(result.snapshot);
    return result;
  }

  async function toggleAssessmentHud() {
    opBusy.value = true;
    error.value = null;
    try {
      if (assessmentSnapshot.value.hudVisible) {
        assessmentSnapshot.value = await hideCounterStrafingAssessmentHud();
        settings.value.assessmentHudVisible = false;
      } else {
        assessmentSnapshot.value = await withHudInitRetry(() => showCounterStrafingAssessmentHud());
        settings.value.assessmentHudVisible = true;
      }
    } catch (e) {
      error.value = localizeErrorMessage(e);
    } finally {
      opBusy.value = false;
    }
  }

  async function toggleHud() {
    opBusy.value = true;
    error.value = null;
    try {
      if (snapshot.value.hudVisible) {
        snapshot.value = await hideCounterStrafingHud();
        settings.value.hudVisible = false;
      } else {
        snapshot.value = await withHudInitRetry(() => showCounterStrafingHud());
        settings.value.hudVisible = true;
      }
    } catch (e) {
      error.value = localizeErrorMessage(e);
    } finally {
      opBusy.value = false;
    }
  }

  async function locateHud(kind: CounterStrafingHudKind) {
    error.value = null;
    try {
      await locateCounterStrafingHud(kind);
    } catch (e) {
      error.value = localizeErrorMessage(e);
    }
  }

  async function clearAssessmentRecords() {
    applyCounterStrafingAssessmentSnapshot(await clearCounterStrafingAssessmentRecords());
  }

  async function clearRecords() {
    applyCounterStrafingShootingSnapshot(await clearCounterStrafingRecords());
  }

  async function clearAllRecords() {
    opBusy.value = true;
    error.value = null;
    try {
      await clearCounterStrafingRuntimeData();
    } catch (e) {
      error.value = localizeErrorMessage(e);
    } finally {
      opBusy.value = false;
    }
  }

  async function beginCapture(role: BindingRole) {
    opBusy.value = true;
    clearError();
    try {
      if (settingsPersistTimer) {
        clearTimeout(settingsPersistTimer);
        settingsPersistTimer = null;
        await persistSettings();
      }
      if (snapshot.value.capturingBinding) {
        applyCounterStrafingShootingSnapshot(await cancelBindingCapture());
      }
      applyCounterStrafingShootingSnapshot(await startBindingCapture(role));
    } catch (e) {
      setInputListenError(e);
    } finally {
      opBusy.value = false;
    }
  }

  async function cancelCapture() {
    applyCounterStrafingShootingSnapshot(await cancelBindingCapture());
  }

  async function restoreAllDefaults() {
    opBusy.value = true;
    error.value = null;
    try {
      snapshot.value = await resetCounterStrafingSettings();
      settings.value = mergeCounterStrafingSettings(await loadCounterStrafingSettings());
      await refreshAssessment();
      showToast(l('已恢复默认设置', 'Defaults restored'));
      return true;
    } catch (e) {
      error.value = localizeErrorMessage(e);
      return false;
    } finally {
      opBusy.value = false;
    }
  }

  async function restartAsAdmin() {
    relaunchBusy.value = true;
    try {
      await relaunchAsAdmin();
    } catch (e) {
      error.value = localizeErrorMessage(e);
      relaunchBusy.value = false;
    }
  }

  async function restoreDefaultKeyMap() {
    opBusy.value = true;
    error.value = null;
    try {
      snapshot.value = await resetKeyMap();
      applyCounterStrafingShootingSnapshot(snapshot.value);
      settings.value = mergeCounterStrafingSettings(await loadCounterStrafingSettings());
    } catch (e) {
      error.value = localizeErrorMessage(e);
    } finally {
      opBusy.value = false;
    }
  }

  watch(
    () => snapshot.value.listening,
    (listening) => {
      counterStrafingListening.value = listening;
    },
    { immediate: true },
  );

  onMounted(async () => {
    if (!hasTauriRuntime) return;
    try {
      await initializeCounterStrafingRuntimeState();
    } catch (e) {
      error.value = localizeErrorMessage(e);
    }
  });

  onUnmounted(() => {
    if (settingsPersistTimer) {
      clearTimeout(settingsPersistTimer);
      settingsPersistTimer = null;
    }
    if (snapshot.value.capturingBinding) {
      void cancelBindingCapture();
    }
  });

  return {
    snapshot,
    assessmentSnapshot,
    settings,
    gsiStatus,
    lastShot,
    lastAssessmentRecord,
    busy,
    recordingBusy,
    relaunchBusy,
    error,
    inputListenNeedsAdmin,
    bindingRoles: BINDING_ROLES,
    bindingRoleLabels,
    refresh,
    refreshAssessment,
    loadSettings,
    applySettings,
    setGsiEnhancementEnabled,
    repairGsiConfig,
    chooseGsiDirectory,
    openGsiConfigLocation,
    patchNumberSetting,
    patchStatisticsHistoryLimit,
    restoreMovementModelDefaults,
    restoreAllDefaults,
    toggleListening,
    toggleHud,
    toggleAssessmentHud,
    locateHud,
    clearRecords,
    clearAssessmentRecords,
    clearAllRecords,
    beginCapture,
    cancelCapture,
    restoreDefaultKeyMap,
    restartAsAdmin,
  };
}
