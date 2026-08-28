import { onMounted, onUnmounted } from 'vue';
import { saveHudBounds } from '@core/counter-strafing/native';
import { getCurrentWindow } from '@tauri-apps/api/window';

let persistTimer: ReturnType<typeof setTimeout> | null = null;

async function readBounds() {
  const win = getCurrentWindow();
  const [position, size] = await Promise.all([win.outerPosition(), win.innerSize()]);
  return {
    x: position.x,
    y: position.y,
    width: size.width,
    height: size.height,
  };
}

type Bounds = Awaited<ReturnType<typeof readBounds>>;
let persistBounds: (bounds: Bounds) => Promise<void> = saveHudBounds;

function schedulePersistBounds() {
  if (persistTimer) clearTimeout(persistTimer);
  persistTimer = setTimeout(() => {
    void readBounds().then((bounds) => persistBounds(bounds));
  }, 180);
}

/** 仅左键拖动；避免 Windows 上 drag-region 右键弹出系统菜单 */
export async function onHudDragPointerDown(event: PointerEvent) {
  if (event.button !== 0) {
    event.preventDefault();
    event.stopPropagation();
    return;
  }
  try {
    await getCurrentWindow().startDragging();
  } catch {
    // 权限或平台不支持时忽略
  }
}

/** 松手时兜底持久化；拖动中的几何由后端 WindowEvent 节流写入 */
export function useHudWindow(saveBounds: (bounds: Bounds) => Promise<void> = saveHudBounds) {
  persistBounds = saveBounds;

  onMounted(() => {
    window.addEventListener('mouseup', schedulePersistBounds);
  });

  onUnmounted(() => {
    window.removeEventListener('mouseup', schedulePersistBounds);
    if (persistTimer) clearTimeout(persistTimer);
  });
}
