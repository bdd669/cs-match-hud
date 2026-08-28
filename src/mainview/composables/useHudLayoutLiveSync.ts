import { onMounted, onUnmounted, ref, toRaw, type Ref } from 'vue';
import type { DesktopHudPlacementV3, HudLayoutDocumentV3, WidgetRuntimeSnapshot } from '@core/counter-strafing/types';
import {
  applyHudLayout,
  getGameBarWidgetRuntime,
  onGameBarWidgetRuntime,
  onHudDesktopGeometry,
  previewDesktopHudGeometry,
  previewGameBarHudLayout,
} from '@core/counter-strafing/native';
import { localizeErrorMessage } from '../i18n';
import type { UnlistenFn } from '@tauri-apps/api/event';
import {
  counterStrafingSessionBusy,
  counterStrafingSessionOperation,
} from './useCounterStrafingSession';

const PERSIST_MS = 180;
const PREVIEW_MS = 32;
const hasTauriRuntime = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

export function useHudLayoutLiveSync(options: {
  draft: Ref<HudLayoutDocumentV3>;
  applied: Ref<HudLayoutDocumentV3>;
  interacting: Ref<boolean>;
  isDesktop: () => boolean;
  error: Ref<string | null>;
}) {
  let persistTimer: ReturnType<typeof setTimeout> | null = null;
  let persistChain: Promise<void> = Promise.resolve();
  const unlistens: UnlistenFn[] = [];
  let previewTimer: ReturnType<typeof setTimeout> | null = null;
  let previewInFlight = false;
  let previewQueued = false;
  const widgetRuntime = ref<WidgetRuntimeSnapshot | null>(null);

  function isSessionStopping() {
    return counterStrafingSessionBusy.value && counterStrafingSessionOperation.value === 'stopping';
  }

  function cancelLayoutIpc() {
    previewQueued = false;
    if (previewTimer) {
      clearTimeout(previewTimer);
      previewTimer = null;
    }
    if (persistTimer) {
      clearTimeout(persistTimer);
      persistTimer = null;
    }
  }

  function schedulePersist() {
    if (!hasTauriRuntime || isSessionStopping()) return;
    if (persistTimer) clearTimeout(persistTimer);
    persistTimer = setTimeout(() => {
      persistTimer = null;
      void persistNow();
    }, PERSIST_MS);
  }

  async function persistNow() {
    if (isSessionStopping()) {
      cancelLayoutIpc();
      return;
    }
    if (!hasTauriRuntime) {
      options.applied.value = structuredClone(toRaw(options.draft.value));
      return;
    }
    if (persistTimer) {
      clearTimeout(persistTimer);
      persistTimer = null;
    }
    persistChain = persistChain.then(async () => {
      if (isSessionStopping()) return;
      const payload = structuredClone(toRaw(options.draft.value));
      try {
        const next = structuredClone(await applyHudLayout(payload));
        if (isSessionStopping()) return;
        options.applied.value = next;
        if (options.interacting.value) {
          options.draft.value.revision = next.revision;
        } else {
          options.draft.value = next;
        }
        options.error.value = null;
      } catch (cause) {
        options.error.value = localizeErrorMessage(cause);
      }
    });
    await persistChain;
  }

  function previewModule(module: DesktopHudPlacementV3) {
    if (!hasTauriRuntime || !options.isDesktop()) return;
    void previewDesktopHudGeometry(structuredClone(toRaw(module)));
  }

  async function flushGameBarPreview() {
    if (!hasTauriRuntime || options.isDesktop() || isSessionStopping()) {
      previewQueued = false;
      return;
    }
    if (previewInFlight) {
      previewQueued = true;
      return;
    }
    previewInFlight = true;
    try {
      do {
        previewQueued = false;
        if (isSessionStopping()) {
          previewQueued = false;
          break;
        }
        await previewGameBarHudLayout(structuredClone(toRaw(options.draft.value)));
      } while (previewQueued && !isSessionStopping());
    } catch (cause) {
      if (!isSessionStopping()) {
        options.error.value = localizeErrorMessage(cause);
      }
    } finally {
      previewInFlight = false;
    }
  }

  function previewGameBarLayout() {
    if (!hasTauriRuntime || options.isDesktop() || isSessionStopping()) {
      cancelLayoutIpc();
      return;
    }
    if (previewTimer) clearTimeout(previewTimer);
    previewTimer = setTimeout(() => {
      previewTimer = null;
      void flushGameBarPreview();
    }, PREVIEW_MS);
  }

  function captureWidgetRuntime(snapshot: WidgetRuntimeSnapshot) {
    widgetRuntime.value = snapshot;
  }

  onMounted(() => {
    if (!hasTauriRuntime) return;
    void onHudDesktopGeometry((geometry) => {
      if (options.interacting.value) return;
      const module = options.draft.value.desktop.modules.find((item) => item.id === geometry.id);
      if (!module) return;
      module.monitorId = geometry.monitorId ?? null;
      module.offsetX = geometry.offsetX;
      module.offsetY = geometry.offsetY;
      module.width = geometry.width;
      module.height = geometry.height;
    }).then((stop) => {
      unlistens.push(stop);
    });
    void onGameBarWidgetRuntime(captureWidgetRuntime).then((stop) => {
      unlistens.push(stop);
    });
    void getGameBarWidgetRuntime().then(captureWidgetRuntime).catch(() => undefined);
  });

  onUnmounted(() => {
    if (isSessionStopping()) {
      cancelLayoutIpc();
      unlistens.splice(0).forEach((stop) => stop());
      return;
    }
    if (previewTimer) {
      clearTimeout(previewTimer);
      previewTimer = null;
      void flushGameBarPreview();
    }
    if (persistTimer) {
      clearTimeout(persistTimer);
      persistTimer = null;
      void persistNow();
    }
    unlistens.splice(0).forEach((stop) => stop());
  });

  return {
    schedulePersist,
    persistNow,
    previewModule,
    previewGameBarLayout,
    widgetRuntime,
  };
}
