<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, toRaw, watch } from 'vue';
import { availableMonitors, primaryMonitor, type Monitor as TauriMonitor } from '@tauri-apps/api/window';
import {
  GAMEBAR_DESIGN_HEIGHT,
  GAMEBAR_DESIGN_WIDTH,
  anyRectsOverlap,
  letterboxOrigin,
  rectToUv,
  uniformScale,
  uvToRect,
} from '@core/counter-strafing/hudLayoutGeometry';
import {
  Crosshair,
  EyeOff,
  Lock,
  LockOpen,
  Redo2,
  RotateCcw,
  Undo2,
} from 'lucide-vue-next';
import type {
  DesktopHudPlacementV3,
  GameBarModulePlacementV3,
  HudLayoutDocumentV3,
} from '@core/counter-strafing/types';
import {
  getHudLayout,
  isDesktopHudWindowVisible,
  locateCounterStrafingHud,
  type CounterStrafingHudKind,
} from '@core/counter-strafing/native';
import { localize as l, localizeErrorMessage } from '../../i18n';
import { showToast } from '../../composables/useCopyFeedback';
import { useHudLayoutLiveSync } from '../../composables/useHudLayoutLiveSync';
import { useHudEnvironmentState, type HudHost } from '../../composables/useHudEnvironmentState';

type Target = 'desktop' | 'gameBar';
type Placement = DesktopHudPlacementV3 | GameBarModulePlacementV3;
type ResizeDirection = 'ne' | 'se' | 'sw' | 'nw';

const PANEL_WIDTH = GAMEBAR_DESIGN_WIDTH;
const PANEL_HEIGHT = GAMEBAR_DESIGN_HEIGHT;
const PANEL_MIN_HEIGHT = 64;

function targetFromHost(host: HudHost | null): Target {
  return host === 'gameBarWidget' ? 'gameBar' : 'desktop';
}

const environment = useHudEnvironmentState();
const target = computed<Target>(() => targetFromHost(environment.hudHost.value));
const applied = ref<HudLayoutDocumentV3>(defaultLayout());
const draft = ref<HudLayoutDocumentV3>(clone(applied.value));
const selectedId = ref(defaultSelectedId(target.value));
const historyPast = ref<HudLayoutDocumentV3[]>([]);
const historyFuture = ref<HudLayoutDocumentV3[]>([]);
const canvas = ref<HTMLElement | null>(null);
const stage = ref<HTMLElement | null>(null);
const stageSize = ref({ width: 0, height: 0 });
const busy = ref(false);
const error = ref<string | null>(null);
const interacting = ref(false);
const monitorOptions = ref<Array<{ id: string; label: string }>>([]);
const switchTrackClass =
  'relative inline-block h-5 w-9 shrink-0 rounded-full bg-slate-300 transition-colors duration-150 after:absolute after:top-0.5 after:left-0.5 after:h-4 after:w-4 after:rounded-full after:bg-white after:shadow-sm after:transition-transform after:duration-150 peer-checked:bg-accent peer-checked:after:translate-x-4 peer-focus-visible:ring-2 peer-focus-visible:ring-accent/40';

const DESKTOP_HUD_KIND: Record<string, CounterStrafingHudKind> = {
  'counter-strafing-assessment': 'assessment',
  'shooting-error': 'shooting',
  'recoil-trace': 'recoil',
  'air-strafe-sync': 'airSync',
};

const names: Record<string, string> = {
  'counter-strafing': l('急停 HUD', 'Counter-strafe HUD'),
  'counter-strafing-assessment': l('急停评估', 'Counter-strafe assessment'),
  'shooting-error': l('开枪稳定', 'Shooting stability'),
  'recoil-trace': l('压枪轨迹', 'Recoil trace'),
  'air-strafe-sync': l('空中加速同步率', 'Air acceleration sync'),
};

const isDesktop = computed(() => target.value === 'desktop');
const profile = computed(() => isDesktop.value ? draft.value.desktop : draft.value.gameBar);
const modules = computed<Placement[]>(() => profile.value.modules);
const orderedModules = computed(() => [...modules.value].sort((a, b) => a.zIndex - b.zIndex));
const primary = computed(() => modules.value.find((module) => module.id === selectedId.value) ?? modules.value[0] ?? null);
const primaryDesktop = computed(() => primary.value && 'offsetX' in primary.value ? primary.value : null);
const unavailableMonitorId = computed(() => {
  const monitorId = primaryDesktop.value?.monitorId;
  return monitorId && !monitorOptions.value.some((item) => item.id === monitorId) ? monitorId : null;
});
const metrics = computed(() => isDesktop.value
  ? { width: profile.value.designWidth, height: profile.value.designHeight }
  : { width: PANEL_WIDTH, height: PANEL_HEIGHT });
const { schedulePersist, persistNow, previewModule, previewGameBarLayout, widgetRuntime } = useHudLayoutLiveSync({
  draft,
  applied,
  interacting,
  isDesktop: () => isDesktop.value,
  error,
});
const widgetWindow = computed(() => {
  const width = Math.max(1, Math.round(widgetRuntime.value?.width || PANEL_WIDTH));
  const height = Math.max(1, Math.round(widgetRuntime.value?.height || PANEL_HEIGHT));
  return { width, height };
});
const widgetPreview = computed(() => {
  const stageWidth = Math.max(1, stageSize.value.width);
  const stageHeight = Math.max(1, stageSize.value.height);
  const windowScale = uniformScale(stageWidth, stageHeight, widgetWindow.value.width, widgetWindow.value.height);
  const frameWidth = widgetWindow.value.width * windowScale;
  const frameHeight = widgetWindow.value.height * windowScale;
  const designScale = uniformScale(frameWidth, frameHeight);
  const origin = letterboxOrigin(frameWidth, frameHeight, designScale);
  return { frameWidth, frameHeight, designScale, origin };
});
const gameBarOverlap = computed(() => {
  if (isDesktop.value) return false;
  const rects = modules.value
    .filter((module) => module.visible)
    .map((module) => rectFor(module));
  return anyRectsOverlap(rects);
});
const fieldLabels = {
  x: l('水平位置', 'Horizontal'),
  y: l('垂直位置', 'Vertical'),
  width: l('宽度', 'Width'),
  height: l('高度', 'Height'),
} as const;

function clone<T>(value: T): T {
  return structuredClone(toRaw(value));
}

function defaultLayout(): HudLayoutDocumentV3 {
  return {
    version: 3,
    revision: 0,
    desktop: {
      designWidth: 1920,
      designHeight: 1080,
      modules: [
        desktopModule('counter-strafing-assessment', 56, 48, 360, 180, 0),
        desktopModule('shooting-error', 56, 244, 360, 116, 1),
        desktopModule('recoil-trace', 1504, 48, 360, 240, 2),
        desktopModule('air-strafe-sync', 1504, 304, 320, 96, 3),
      ],
    },
    gameBar: {
      mode: 'panel',
      designWidth: PANEL_WIDTH,
      designHeight: PANEL_HEIGHT,
      modules: defaultGameBarModules(),
    },
  };
}

function stackedV(y: number, height: number, canvasHeight: number) {
  const maxY = Math.max(0, canvasHeight - height);
  return maxY > 0 ? Math.min(1, Math.max(0, y / maxY)) : 0;
}

function defaultGameBarModules(): GameBarModulePlacementV3[] {
  const specs: Array<{ id: GameBarModulePlacementV3['id']; zIndex: number }> = [
    { id: 'counter-strafing', zIndex: 0 },
    { id: 'recoil-trace', zIndex: 1 },
    { id: 'air-strafe-sync', zIndex: 2 },
  ];
  const extra = PANEL_HEIGHT - PANEL_MIN_HEIGHT * specs.length;
  let y = 0;
  return specs.map((spec, index) => {
    const height = index === specs.length - 1
      ? PANEL_HEIGHT - y
      : index === 0
        ? PANEL_MIN_HEIGHT + extra
        : PANEL_MIN_HEIGHT;
    const module = gameBarModule(spec.id, 0, stackedV(y, height, PANEL_HEIGHT), PANEL_WIDTH, height, spec.zIndex);
    y += height;
    return module;
  });
}

function desktopModule(
  id: string,
  offsetX: number,
  offsetY: number,
  width: number,
  height: number,
  zIndex: number,
): DesktopHudPlacementV3 {
  return {
    id, visible: true, locked: false, monitorId: null, anchor: 'topLeft',
    offsetX, offsetY, width, height, opacity: 1, zIndex,
  };
}

function gameBarModule(
  id: GameBarModulePlacementV3['id'],
  u: number,
  v: number,
  width: number,
  height: number,
  zIndex: number,
): GameBarModulePlacementV3 {
  return { id, visible: true, u, v, width, height, opacity: 1, zIndex };
}

function snapshotHistory() {
  historyPast.value.push(clone(draft.value));
  if (historyPast.value.length > 50) historyPast.value.shift();
  historyFuture.value = [];
}

function undo() {
  const previous = historyPast.value.pop();
  if (!previous) return;
  historyFuture.value.push(clone(draft.value));
  draft.value = previous;
  void persistNow();
}

function redo() {
  const next = historyFuture.value.pop();
  if (!next) return;
  historyPast.value.push(clone(draft.value));
  draft.value = next;
  void persistNow();
}

function selectModule(event: MouseEvent | PointerEvent, id: string) {
  event.stopPropagation();
  selectedId.value = id;
}

function selectModuleById(id: string) {
  selectedId.value = id;
}

function anchorBase(module: DesktopHudPlacementV3) {
  const maxX = Math.max(0, metrics.value.width - module.width);
  const maxY = Math.max(0, metrics.value.height - module.height);
  const x = module.anchor.endsWith('Center') ? maxX / 2 : module.anchor.endsWith('Right') ? maxX : 0;
  const y = module.anchor.startsWith('bottom') ? maxY : 0;
  return { x, y };
}

function rectFor(module: Placement) {
  if ('offsetX' in module) {
    const base = anchorBase(module);
    const maxX = Math.max(0, metrics.value.width - module.width);
    const maxY = Math.max(0, metrics.value.height - module.height);
    return {
      x: Math.min(maxX, Math.max(0, base.x + module.offsetX)),
      y: Math.min(maxY, Math.max(0, base.y + module.offsetY)),
      width: module.width,
      height: module.height,
    };
  }
  return uvToRect(module, metrics.value.width, metrics.value.height);
}

function setRect(module: Placement, rect: { x: number; y: number; width: number; height: number }) {
  module.width = Math.min(metrics.value.width, Math.max(120, Math.round(rect.width / 8) * 8));
  module.height = Math.min(metrics.value.height, Math.max(64, Math.round(rect.height / 8) * 8));
  const maxX = Math.max(0, metrics.value.width - module.width);
  const maxY = Math.max(0, metrics.value.height - module.height);
  const x = Math.min(maxX, Math.max(0, Math.round(rect.x / 8) * 8));
  const y = Math.min(maxY, Math.max(0, Math.round(rect.y / 8) * 8));
  if ('offsetX' in module) {
    const base = anchorBase(module);
    module.offsetX = x - base.x;
    module.offsetY = y - base.y;
  } else {
    const next = rectToUv({ x, y, width: module.width, height: module.height }, metrics.value.width, metrics.value.height);
    module.u = next.u;
    module.v = next.v;
    module.width = next.width;
    module.height = next.height;
  }
}

function moduleStyle(module: Placement) {
  const rect = rectFor(module);
  if (!isDesktop.value) {
    return {
      left: `${rect.x}px`,
      top: `${rect.y}px`,
      width: `${rect.width}px`,
      height: `${rect.height}px`,
      opacity: module.visible ? module.opacity : 0.38,
      zIndex: module.zIndex,
      '--module-color': moduleColor(module.id),
    };
  }
  return {
    left: `${rect.x / metrics.value.width * 100}%`,
    top: `${rect.y / metrics.value.height * 100}%`,
    width: `${rect.width / metrics.value.width * 100}%`,
    height: `${rect.height / metrics.value.height * 100}%`,
    opacity: module.visible ? module.opacity : 0.38,
    zIndex: module.zIndex,
    '--module-color': moduleColor(module.id),
  };
}

function moduleColor(id: string) {
  if (id === 'counter-strafing' || id === 'counter-strafing-assessment') return '#22d3ee';
  if (id === 'shooting-error') return '#f59e0b';
  if (id === 'recoil-trace') return '#38bdf8';
  return '#34d399';
}

function beginInteraction(event: PointerEvent, module: Placement, resize?: ResizeDirection) {
  if (event.button !== 0 || ('locked' in module && module.locked)) return;
  event.preventDefault();
  selectModule(event, module.id);
  const bounds = canvas.value?.getBoundingClientRect();
  if (!bounds) return;
  snapshotHistory();
  interacting.value = true;
  const startX = event.clientX;
  const startY = event.clientY;
  const initial = rectFor(module);
  const scale = isDesktop.value
    ? (bounds.width / metrics.value.width)
    : widgetPreview.value.designScale;
  const move = (moveEvent: PointerEvent) => {
    const dx = (moveEvent.clientX - startX) / scale;
    const dy = (moveEvent.clientY - startY) / scale;
    if (!resize) {
      setRect(module, { ...initial, x: initial.x + dx, y: initial.y + dy });
    } else {
      let { x, y, width, height } = initial;
      if (resize.includes('e')) width += dx;
      if (resize.includes('s')) height += dy;
      if (resize.includes('w')) { x += dx; width -= dx; }
      if (resize.includes('n')) { y += dy; height -= dy; }
      setRect(module, { x, y, width, height });
    }
    if ('offsetX' in module) previewModule(module);
    else previewGameBarLayout();
  };
  const end = () => {
    interacting.value = false;
    window.removeEventListener('pointermove', move);
    window.removeEventListener('pointerup', end);
    void persistNow();
  };
  window.addEventListener('pointermove', move);
  window.addEventListener('pointerup', end, { once: true });
}

function nudgeSelected(event: KeyboardEvent) {
  if (!['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown'].includes(event.key)) return;
  if (!primary.value) return;
  event.preventDefault();
  snapshotHistory();
  const distance = event.shiftKey ? 1 : 8;
  const dx = event.key === 'ArrowLeft' ? -distance : event.key === 'ArrowRight' ? distance : 0;
  const dy = event.key === 'ArrowUp' ? -distance : event.key === 'ArrowDown' ? distance : 0;
  const rect = rectFor(primary.value);
  setRect(primary.value, { ...rect, x: rect.x + dx, y: rect.y + dy });
  if (primaryDesktop.value) previewModule(primaryDesktop.value);
  else previewGameBarLayout();
  void persistNow();
}

function updatePrimary(field: 'x' | 'y' | 'width' | 'height' | 'opacity', value: number) {
  if (!primary.value || !Number.isFinite(value)) return;
  snapshotHistory();
  if (field === 'opacity') {
    primary.value.opacity = Math.min(1, Math.max(0.15, value));
    schedulePersist();
    if (!isDesktop.value) previewGameBarLayout();
    return;
  }
  const rect = rectFor(primary.value);
  setRect(primary.value, { ...rect, [field]: value });
  if (primaryDesktop.value) previewModule(primaryDesktop.value);
  else previewGameBarLayout();
  void persistNow();
}

async function toggleVisible(module: Placement) {
  snapshotHistory();
  module.visible = !module.visible;
  if (!isDesktop.value) previewGameBarLayout();
  await persistNow();
}

async function toggleLocked(module: Placement) {
  if (!('locked' in module)) return;
  snapshotHistory();
  module.locked = !module.locked;
  await persistNow();
}

async function locateSelected() {
  if (!primaryDesktop.value) return;
  const kind = DESKTOP_HUD_KIND[primaryDesktop.value.id];
  if (!kind) return;
  try {
    if (!(await isDesktopHudWindowVisible(kind))) {
      showToast(l('开始记录后可定位', 'Locate after you start recording'), 'warning');
      return;
    }
    await locateCounterStrafingHud(kind);
  } catch (cause) {
    error.value = localizeErrorMessage(cause);
  }
}

function updateDesktopMonitor(monitorId: string) {
  if (!primary.value || !('offsetX' in primary.value)) return;
  snapshotHistory();
  primary.value.monitorId = monitorId || null;
  void persistNow();
}

async function load() {
  if (typeof window !== 'undefined' && !('__TAURI_INTERNALS__' in window)) return;
  busy.value = true;
  try {
    const next = await getHudLayout();
    applied.value = next;
    draft.value = clone(next);
  } catch (cause) {
    error.value = localizeErrorMessage(cause);
  } finally {
    busy.value = false;
  }
}

function monitorIdentifier(monitor: TauriMonitor) {
  return monitor.name?.trim()
    || `monitor@${monitor.position.x},${monitor.position.y}:${monitor.size.width}x${monitor.size.height}`;
}

async function loadMonitors() {
  if (!isDesktop.value || typeof window === 'undefined' || !('__TAURI_INTERNALS__' in window)) return;
  try {
    const [monitors, primary] = await Promise.all([availableMonitors(), primaryMonitor()]);
    const primaryId = primary ? monitorIdentifier(primary) : null;
    monitorOptions.value = monitors.map((monitor, index) => {
      const id = monitorIdentifier(monitor);
      const logicalWidth = Math.round(monitor.size.width / monitor.scaleFactor);
      const logicalHeight = Math.round(monitor.size.height / monitor.scaleFactor);
      const name = monitor.name?.trim() || l(`显示器 ${index + 1}`, `Display ${index + 1}`);
      const suffix = id === primaryId ? l('（主显示器）', ' (Primary)') : '';
      return { id, label: `${name} · ${logicalWidth}×${logicalHeight}${suffix}` };
    });
  } catch {
    monitorOptions.value = [];
  }
}

async function resetCurrentTarget() {
  snapshotHistory();
  const defaults = defaultLayout();
  if (isDesktop.value) draft.value.desktop = defaults.desktop;
  else draft.value.gameBar = defaults.gameBar;
  selectedId.value = defaultSelectedId(target.value);
  await persistNow();
  showToast(l('已重置布局', 'Layout reset'));
}

function defaultSelectedId(next: Target) {
  return next === 'desktop' ? 'counter-strafing-assessment' : 'counter-strafing';
}

watch(target, (next) => {
  if (!modules.value.some((module) => module.id === selectedId.value)) {
    selectedId.value = defaultSelectedId(next);
  }
  if (next === 'desktop') void loadMonitors();
});

function observeStage() {
  const target = stage.value;
  if (!target || typeof ResizeObserver === 'undefined') return null;
  const observer = new ResizeObserver((entries) => {
    const entry = entries[0];
    if (!entry) return;
    stageSize.value = {
      width: entry.contentRect.width,
      height: entry.contentRect.height,
    };
  });
  observer.observe(target);
  stageSize.value = { width: target.clientWidth, height: target.clientHeight };
  return observer;
}

let stageObserver: ResizeObserver | null = null;

onMounted(() => {
  stageObserver = observeStage();
  void Promise.all([load(), loadMonitors()]);
});

onUnmounted(() => {
  stageObserver?.disconnect();
});
</script>

<template>
  <div class="layout-shell flex min-h-155 flex-col overflow-hidden rounded-lg bg-surface">
    <div v-if="error" class="border-b border-danger/20 bg-danger/5 px-4 py-2 text-[11px] text-danger">{{ error }}</div>

    <div class="flex min-h-14 flex-wrap items-center gap-3 border-b border-border px-4 py-2.5">
      <label class="toolbar-field">
        <span>{{ l('模块', 'Module') }}</span>
        <select class="toolbar-select min-w-38" :value="primary?.id" @change="selectModuleById(($event.target as HTMLSelectElement).value)">
          <option v-for="module in orderedModules" :key="module.id" :value="module.id">
            {{ names[module.id] ?? module.id }}{{ module.visible ? '' : l('（已隐藏）', ' (Hidden)') }}
          </option>
        </select>
      </label>

      <div class="ml-auto flex items-center gap-1">
        <button class="icon-button" type="button" :disabled="!historyPast.length" :title="l('撤销', 'Undo')" @click="undo"><Undo2 class="size-4" /></button>
        <button class="icon-button" type="button" :disabled="!historyFuture.length" :title="l('重做', 'Redo')" @click="redo"><Redo2 class="size-4" /></button>
        <button type="button" class="command-button ml-1" @click="resetCurrentTarget"><RotateCcw class="size-4" />{{ l('重置布局', 'Reset layout') }}</button>
      </div>
    </div>

    <div class="grid min-h-0 flex-1 grid-cols-[minmax(0,1fr)_280px]">
      <main class="flex min-h-0 bg-base p-4">
        <div ref="stage" class="layout-stage flex min-h-0 flex-1 flex-col items-center justify-center overflow-hidden rounded-lg p-4">
          <p v-if="gameBarOverlap" class="mb-2 w-full text-center text-[10px] leading-relaxed text-amber-200">
            {{ l('模块矩形重叠。实际 Widget 会按层级裁剪显示，拖开即可。', 'Modules overlap. The widget clips by z-order; drag them apart to clear.') }}
          </p>
          <div
            v-if="isDesktop"
            ref="canvas"
            class="layout-canvas relative max-h-full w-full overflow-hidden rounded-md bg-[#0b1220] outline-none focus-visible:ring-2 focus-visible:ring-accent/60"
            :style="{ aspectRatio: `${metrics.width} / ${metrics.height}` }"
            tabindex="0"
            @keydown="nudgeSelected"
          >
            <div
              v-for="module in orderedModules"
              :key="module.id"
              class="layout-module absolute flex min-h-0 cursor-move select-none flex-col overflow-hidden rounded-sm text-left text-white"
              :class="{
                'layout-module--selected': primary?.id === module.id,
                'layout-module--hidden': !module.visible,
                'cursor-not-allowed': 'locked' in module && module.locked,
              }"
              :style="moduleStyle(module)"
              @pointerdown="beginInteraction($event, module)"
              @click="selectModule($event, module.id)"
            >
              <div class="flex min-w-0 items-center gap-1.5 px-2 py-1.5">
                <span class="size-1.5 shrink-0 rounded-full bg-(--module-color)" />
                <span class="min-w-0 flex-1 truncate text-[9px] font-semibold">{{ names[module.id] ?? module.id }}</span>
                <Lock v-if="'locked' in module && module.locked" class="size-3 shrink-0 opacity-80" aria-hidden="true" />
                <EyeOff v-else-if="!module.visible" class="size-3 shrink-0 opacity-80" aria-hidden="true" />
              </div>
              <template v-if="primary?.id === module.id">
                <i v-for="handle in ['ne', 'se', 'sw', 'nw'] as ResizeDirection[]" :key="handle" class="resize-handle" :class="`resize-handle--${handle}`" @pointerdown.stop="beginInteraction($event, module, handle)" />
              </template>
            </div>
          </div>
          <div
            v-else
            class="widget-window relative shrink-0 overflow-hidden rounded-md"
            :style="{
              width: `${widgetPreview.frameWidth}px`,
              height: `${widgetPreview.frameHeight}px`,
            }"
          >
            <div
              ref="canvas"
              class="layout-canvas design-canvas relative overflow-hidden outline-none focus-visible:ring-2 focus-visible:ring-accent/60"
              :style="{
                width: `${PANEL_WIDTH}px`,
                height: `${PANEL_HEIGHT}px`,
                transform: `translate(${widgetPreview.origin.x}px, ${widgetPreview.origin.y}px) scale(${widgetPreview.designScale})`,
                transformOrigin: 'top left',
              }"
              tabindex="0"
              @keydown="nudgeSelected"
            >
              <div
                v-for="module in orderedModules"
                :key="module.id"
                class="layout-module absolute flex min-h-0 cursor-move select-none flex-col overflow-hidden rounded-sm text-left text-white"
                :class="{
                  'layout-module--selected': primary?.id === module.id,
                  'layout-module--hidden': !module.visible,
                  'cursor-not-allowed': 'locked' in module && module.locked,
                }"
                :style="moduleStyle(module)"
                @pointerdown="beginInteraction($event, module)"
                @click="selectModule($event, module.id)"
              >
                <div class="flex min-w-0 items-center gap-1.5 px-1.5 py-1">
                  <span class="size-1.5 shrink-0 rounded-full bg-(--module-color)" />
                  <span class="min-w-0 flex-1 truncate text-[8px] font-semibold">{{ names[module.id] ?? module.id }}</span>
                  <EyeOff v-if="!module.visible" class="size-3 shrink-0 opacity-80" aria-hidden="true" />
                </div>
                <div v-if="module.id === 'counter-strafing'" class="module-preview flex min-h-0 flex-1 flex-col gap-0.5 px-1.5 pb-1">
                  <div class="flex min-h-0 flex-[1.1] flex-col overflow-hidden rounded-[3px] bg-black/30 px-1 py-0.5">
                    <div class="preview-stat-row">
                      <span>{{ l('平均', 'Avg') }} <b class="text-[#4ade80]">+2ms</b></span>
                      <span>{{ l('优秀率', 'Good') }} <b class="text-[#facc15]">72%</b></span>
                      <span>{{ l('标准差', 'σ') }} <b class="text-[#f87171]">18</b></span>
                    </div>
                    <svg class="mt-0.5 min-h-0 flex-1" viewBox="0 0 120 18" preserveAspectRatio="none" aria-hidden="true">
                      <polyline fill="none" stroke="#22d3ee" stroke-width="1.4" points="0,12 16,9 32,11 48,4 64,8 80,6 96,10 120,5" />
                    </svg>
                  </div>
                  <div class="flex min-h-0 flex-1 flex-col overflow-hidden rounded-[3px] bg-black/30 px-1 py-0.5">
                    <div class="preview-stat-row">
                      <span>{{ l('误差', 'Error') }} <b class="text-[#4ade80]">6.2°</b></span>
                      <span>{{ l('稳定', 'Stable') }} <b class="text-[#facc15]">81%</b></span>
                    </div>
                    <div class="mt-0.5 flex min-h-0 flex-1 items-end gap-px px-0.5">
                      <i v-for="bar in [40, 70, 55, 90, 35, 62, 48]" :key="bar" class="inline-block w-full rounded-[1px] bg-[#f59e0b]/80" :style="{ height: `${bar}%` }" />
                    </div>
                  </div>
                </div>
                <div v-else-if="module.id === 'recoil-trace'" class="module-preview relative min-h-0 flex-1 overflow-hidden">
                  <svg class="absolute inset-1" viewBox="0 0 80 48" preserveAspectRatio="xMidYMid meet" aria-hidden="true">
                    <line x1="40" y1="4" x2="40" y2="44" stroke="#38bdf8" stroke-opacity="0.28" stroke-width="1" />
                    <line x1="8" y1="24" x2="72" y2="24" stroke="#38bdf8" stroke-opacity="0.28" stroke-width="1" />
                    <polyline fill="none" stroke="#7dd3fc" stroke-width="1.5" points="40,40 41,32 39,24 42,16 38,10 41,5" />
                    <circle cx="40" cy="40" r="2.2" fill="#f8fafc" />
                  </svg>
                </div>
                <div v-else-if="module.id === 'air-strafe-sync'" class="module-preview flex min-h-0 flex-1 items-center justify-around px-2 pb-1">
                  <span class="preview-air-key">A</span>
                  <span class="preview-air-pct">86%</span>
                  <span class="preview-air-key">D</span>
                </div>
                <template v-if="primary?.id === module.id">
                  <i v-for="handle in ['ne', 'se', 'sw', 'nw'] as ResizeDirection[]" :key="handle" class="resize-handle" :class="`resize-handle--${handle}`" @pointerdown.stop="beginInteraction($event, module, handle)" />
                </template>
              </div>
            </div>
          </div>
        </div>
      </main>

      <aside class="min-h-0 overflow-y-auto border-l border-border bg-surface p-4">
        <template v-if="primary">
          <div class="flex min-h-10 items-center gap-2.5 border-b border-border pb-3">
            <span class="size-2.5 shrink-0 rounded-full" :style="{ backgroundColor: moduleColor(primary.id) }" />
            <p class="min-w-0 flex-1 truncate text-[12px] font-semibold text-fg">{{ names[primary.id] ?? primary.id }}</p>
          </div>

          <label class="setting-row mt-3">
            <span>{{ l('记录时显示', 'Show while recording') }}</span>
            <span class="relative inline-flex shrink-0 items-center">
              <input
                type="checkbox"
                class="peer sr-only"
                :checked="primary.visible"
                :aria-label="primary.visible ? l('关闭记录时显示', 'Hide while recording') : l('开启记录时显示', 'Show while recording')"
                @change="toggleVisible(primary)"
              />
              <span :class="switchTrackClass" aria-hidden="true" />
            </span>
          </label>
          <p class="mt-1.5 text-pretty text-[10px] leading-relaxed text-fg-muted">
            {{ l('开始记录后才会按此项弹出对应悬浮窗。', 'The overlay appears only after you start recording.') }}
          </p>
          <label v-if="primaryDesktop" class="setting-row">
            <span class="flex min-w-0 items-center gap-2">
              <span class="relative size-4 shrink-0" aria-hidden="true">
                <LockOpen
                  class="absolute inset-0 size-4 transition-[opacity,scale,filter] duration-150 ease-[cubic-bezier(0.2,0,0,1)]"
                  :class="primaryDesktop.locked ? 'scale-25 opacity-0 blur-[4px]' : 'scale-100 opacity-100 blur-0'"
                />
                <Lock
                  class="absolute inset-0 size-4 transition-[opacity,scale,filter] duration-150 ease-[cubic-bezier(0.2,0,0,1)]"
                  :class="primaryDesktop.locked ? 'scale-100 opacity-100 blur-0' : 'scale-25 opacity-0 blur-[4px]'"
                />
              </span>
              <span>{{ primaryDesktop.locked ? l('已锁定', 'Locked') : l('可拖动', 'Movable') }}</span>
            </span>
            <span class="relative inline-flex shrink-0 items-center">
              <input
                type="checkbox"
                class="peer sr-only"
                :checked="!primaryDesktop.locked"
                :aria-label="primaryDesktop.locked ? l('解锁并允许拖动', 'Unlock and allow dragging') : l('锁定并启用鼠标穿透', 'Lock and enable click-through')"
                @change="toggleLocked(primaryDesktop)"
              />
              <span :class="switchTrackClass" aria-hidden="true" />
            </span>
          </label>
          <p v-if="primaryDesktop" class="mt-1.5 text-pretty text-[10px] leading-relaxed text-fg-muted">
            {{ l('开启后可移动和调整大小；关闭后锁定窗口并开启鼠标穿透。', 'On: move and resize. Off: lock the window and enable click-through.') }}
          </p>
          <button
            v-if="primaryDesktop"
            type="button"
            class="command-button mt-3 w-full justify-center"
            :title="l('在屏幕上闪一下对应悬浮窗', 'Flash the overlay on screen')"
            @click="locateSelected"
          >
            <Crosshair class="size-4" aria-hidden="true" />
            {{ l('定位悬浮窗', 'Locate overlay') }}
          </button>

          <div v-if="primaryDesktop" class="mt-4">
            <label class="block text-[10px] text-fg-muted">
              {{ l('显示器', 'Display') }}
              <select class="mt-1.5 h-9 w-full rounded-md border border-border bg-surface px-2 text-[11px] text-fg outline-none focus:border-accent" :value="primaryDesktop.monitorId ?? ''" @change="updateDesktopMonitor(($event.target as HTMLSelectElement).value)">
                <option value="">{{ l('自动（主显示器）', 'Automatic (primary)') }}</option>
                <option v-if="unavailableMonitorId" :value="unavailableMonitorId">{{ l('原显示器不可用', 'Previous display unavailable') }}</option>
                <option v-for="monitor in monitorOptions" :key="monitor.id" :value="monitor.id">{{ monitor.label }}</option>
              </select>
            </label>
          </div>

          <details class="advanced-panel mt-4">
            <summary>{{ l('精确调整', 'Precise adjustments') }}</summary>
            <div class="grid grid-cols-2 gap-2 px-3 pb-3">
              <label v-for="field in ['x', 'y', 'width', 'height'] as const" :key="field" class="text-[9px] text-fg-muted">
                {{ fieldLabels[field] }}
                <input class="input-no-spin mt-1 h-9 w-full rounded-md border border-border bg-base px-2 text-right text-[11px] tabular-nums text-fg outline-none focus:border-accent" type="number" step="8" :value="Math.round(rectFor(primary)[field])" @change="updatePrimary(field, Number(($event.target as HTMLInputElement).value))" />
              </label>
            </div>
            <label class="block border-t border-border px-3 py-3 text-[10px] text-fg-muted">
              <span class="flex justify-between"><span>{{ l('透明度', 'Opacity') }}</span><span class="tabular-nums text-fg-secondary">{{ Math.round(primary.opacity * 100) }}%</span></span>
              <input class="mt-3 w-full accent-accent" type="range" min="0.15" max="1" step="0.05" :value="primary.opacity" @input="updatePrimary('opacity', Number(($event.target as HTMLInputElement).value))" />
            </label>
          </details>
        </template>
      </aside>
    </div>
  </div>
</template>

<style scoped>
.layout-shell {
  box-shadow:
    0 0 0 1px rgb(0 0 0 / 0.06),
    0 1px 2px -1px rgb(0 0 0 / 0.06),
    0 2px 4px rgb(0 0 0 / 0.04);
}
.icon-button { display: grid; width: 40px; height: 40px; place-items: center; border-radius: 7px; color: var(--color-fg-secondary); transition-property: background-color, color, scale; transition-duration: 150ms; }
.icon-button:hover:not(:disabled) { background: var(--color-elevated); color: var(--color-fg); }
.icon-button:active:not(:disabled) { scale: 0.96; }
.icon-button:disabled { opacity: 0.3; }
.command-button, .primary-command { display: inline-flex; min-height: 40px; cursor: pointer; align-items: center; gap: 7px; border-radius: 7px; padding: 0 14px; font-size: 11px; font-weight: 600; transition-property: background-color, color, border-color, scale; transition-duration: 150ms; }
.command-button { border: 1px solid var(--color-border); color: var(--color-fg-secondary); }
.command-button:hover:not(:disabled) { background: var(--color-elevated); color: var(--color-fg); }
.primary-command { background: var(--color-accent); color: white; box-shadow: 0 1px 2px rgb(0 0 0 / 0.08); }
.primary-command:hover:not(:disabled) { background: var(--color-accent-hover); }
.command-button:active:not(:disabled), .primary-command:active:not(:disabled) { scale: 0.96; }
.command-button:disabled, .primary-command:disabled { cursor: not-allowed; opacity: 0.4; }
.toolbar-field { display: flex; align-items: center; gap: 7px; color: var(--color-fg-muted); font-size: 10px; }
.toolbar-select { height: 36px; border: 1px solid var(--color-border); border-radius: 6px; background: var(--color-base); padding: 0 28px 0 9px; color: var(--color-fg); font-size: 11px; outline: none; }
.toolbar-select:focus { border-color: var(--color-accent); }
.setting-row { display: flex; min-height: 44px; cursor: pointer; align-items: center; justify-content: space-between; border-bottom: 1px solid var(--color-border); color: var(--color-fg-secondary); font-size: 11px; }
.advanced-panel { overflow: hidden; border-radius: 7px; box-shadow: 0 0 0 1px var(--color-border); }
.advanced-panel summary { display: flex; min-height: 40px; cursor: pointer; align-items: center; padding: 0 12px; color: var(--color-fg-secondary); font-size: 11px; font-weight: 600; transition-property: background-color, color; transition-duration: 150ms; }
.advanced-panel summary:hover { background: var(--color-elevated); color: var(--color-fg); }
.advanced-panel summary::-webkit-details-marker { display: none; }
.layout-stage { background: color-mix(in srgb, var(--color-elevated) 72%, var(--color-base)); box-shadow: inset 0 0 0 1px var(--color-border); }
.widget-window { background: #1a2433; box-shadow: 0 8px 24px rgb(0 0 0 / 0.18), 0 0 0 1px rgb(255 255 255 / 0.1); }
.layout-canvas { background-image: linear-gradient(rgb(255 255 255 / 0.04) 1px, transparent 1px), linear-gradient(90deg, rgb(255 255 255 / 0.04) 1px, transparent 1px); background-size: 16px 16px; }
.layout-canvas:not(.design-canvas) { background-color: #0b1220; box-shadow: 0 8px 24px rgb(0 0 0 / 0.18), 0 0 0 1px rgb(255 255 255 / 0.1); }
.layout-canvas.design-canvas { background-color: rgb(0 0 0 / 0.6); }
.layout-module { border: 1px solid color-mix(in srgb, var(--module-color) 55%, transparent); background: color-mix(in srgb, var(--module-color) 14%, rgb(3 7 18 / 0.88)); box-shadow: inset 0 0 0 1px rgb(255 255 255 / 0.035); transition-property: background-color, border-color, box-shadow, opacity; transition-duration: 150ms; font-family: Bahnschrift, 'Segoe UI', 'Microsoft YaHei UI', sans-serif; }
.layout-module:hover { border-color: color-mix(in srgb, var(--module-color) 78%, white 8%); }
.layout-module--selected { border-color: var(--module-color); box-shadow: 0 0 0 2px color-mix(in srgb, var(--module-color) 22%, transparent), inset 0 0 0 1px rgb(255 255 255 / 0.08); }
.layout-module--hidden { border-style: dashed; filter: saturate(0.45); }
.module-preview { pointer-events: none; }
.preview-stat-row { display: flex; min-width: 0; gap: 6px; color: rgb(235 255 255 / 0.92); font-size: 8px; font-weight: 500; letter-spacing: 0.04em; }
.preview-stat-row b { font-weight: 700; }
.preview-air-key { display: grid; min-width: 22px; height: 22px; place-items: center; border-radius: 4px; background: transparent; font-size: 10px; font-weight: 700; }
.preview-air-pct { font-size: 16px; font-weight: 700; color: #4ade80; text-shadow: 0 1px 0 rgb(0 0 0 / 0.75); }
.resize-handle { position: absolute; width: 10px; height: 10px; border: 1px solid white; border-radius: 2px; background: var(--module-color); box-shadow: 0 1px 2px rgb(0 0 0 / 0.35); }
.resize-handle--ne { right: -4px; top: -4px; cursor: ne-resize; }.resize-handle--se { right: -4px; bottom: -4px; cursor: se-resize; }.resize-handle--sw { left: -4px; bottom: -4px; cursor: sw-resize; }.resize-handle--nw { left: -4px; top: -4px; cursor: nw-resize; }
</style>
