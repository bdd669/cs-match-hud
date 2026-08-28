import { onMounted, onUnmounted } from 'vue';
import { saveCounterStrafingAssessmentHudBounds } from '@core/counter-strafing/native';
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

function schedulePersistBounds() {
  if (persistTimer) clearTimeout(persistTimer);
  persistTimer = setTimeout(() => {
    void readBounds().then((bounds) => saveCounterStrafingAssessmentHudBounds(bounds));
  }, 180);
}

export function useAssessmentHudWindow() {
  onMounted(() => {
    window.addEventListener('mouseup', schedulePersistBounds);
  });

  onUnmounted(() => {
    window.removeEventListener('mouseup', schedulePersistBounds);
    if (persistTimer) clearTimeout(persistTimer);
  });
}
