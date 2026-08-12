import { ref } from 'vue';
import { localize as l } from '../i18n';
import {
  getCounterStrafingSnapshot,
  startCounterStrafing,
  stopCounterStrafing,
} from '@core/counter-strafing/native';
import type { CounterStrafingSnapshot } from '@core/counter-strafing/types';
import { applyCounterStrafingShootingSnapshot } from './useCounterStrafingRuntimeState';
import { useHudEnvironmentState } from './useHudEnvironmentState';
import { showToast } from './useCopyFeedback';

/** 急停 HUD 是否正在记录（跨视图共享，供 TitleBar 等使用） */
export const counterStrafingListening = ref(false);

/** 顶栏/控制台共用的开停记录忙碌态 */
export const counterStrafingSessionBusy = ref(false);
export const counterStrafingSessionError = ref<string | null>(null);
export const counterStrafingSessionOperation = ref<'starting' | 'stopping' | null>(null);

type SnapshotListener = (snapshot: CounterStrafingSnapshot) => void;
const snapshotListeners = new Set<SnapshotListener>();

/** 订阅会话 start/stop 返回的 snapshot（供详情页合并本地状态） */
export function onCounterStrafingSessionSnapshot(listener: SnapshotListener) {
  snapshotListeners.add(listener);
  return () => {
    snapshotListeners.delete(listener);
  };
}

function emitSessionSnapshot(snapshot: CounterStrafingSnapshot) {
  counterStrafingListening.value = snapshot.listening;
  applyCounterStrafingShootingSnapshot(snapshot);
  for (const listener of snapshotListeners) {
    listener(snapshot);
  }
}

export type ToggleListeningResult =
  | { ok: true; snapshot: CounterStrafingSnapshot }
  | { ok: false; error: string; reason?: 'display-mode-required' };

export async function refreshCounterStrafingSession(): Promise<CounterStrafingSnapshot> {
  const snapshot = await getCounterStrafingSnapshot();
  emitSessionSnapshot(snapshot);
  return snapshot;
}

/**
 * 开/关急停记录。可从顶栏直接调用，不依赖详情页是否已挂载。
 */
export async function toggleCounterStrafingListening(options?: {
  toastOnError?: boolean;
}): Promise<ToggleListeningResult> {
  if (counterStrafingSessionBusy.value) {
    return { ok: false, error: l('正在处理中，请稍候', 'A recording action is already in progress') };
  }

  const environment = useHudEnvironmentState();
  if (!counterStrafingListening.value && !environment.gameDisplayMode.value) {
    environment.requestDisplayModeDialog();
    return {
      ok: false,
      reason: 'display-mode-required',
      error: l('请先选择显示模式', 'Choose a display mode first'),
    };
  }

  counterStrafingSessionBusy.value = true;
  counterStrafingSessionOperation.value = counterStrafingListening.value ? 'stopping' : 'starting';
  counterStrafingSessionError.value = null;
  try {
    let snapshot: CounterStrafingSnapshot;
    if (counterStrafingListening.value) {
      snapshot = await stopCounterStrafing();
    } else {
      const showHud = environment.hudHost.value === 'desktopOverlay';
      snapshot = await startCounterStrafing(showHud);
      if (!snapshot.listening) {
        throw new Error(l('按键监听未成功启动，请重试', 'Input capture did not start. Try again.'));
      }
    }
    emitSessionSnapshot(snapshot);
    return { ok: true, snapshot };
  } catch (e) {
    const error = e instanceof Error ? e.message : String(e);
    counterStrafingSessionError.value = error;
    if (options?.toastOnError !== false) {
      showToast(error, 'warning');
    }
    return { ok: false, error };
  } finally {
    counterStrafingSessionBusy.value = false;
    counterStrafingSessionOperation.value = null;
  }
}

export function useCounterStrafingSession() {
  return {
    listening: counterStrafingListening,
    busy: counterStrafingSessionBusy,
    error: counterStrafingSessionError,
    toggleListening: () => toggleCounterStrafingListening({ toastOnError: true }),
  };
}
