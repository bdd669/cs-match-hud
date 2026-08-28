import { onBeforeUnmount, onMounted, ref, watch, type Ref } from 'vue';

const FRAME_INTERVAL_MS = 1000 / 30;

export function useInputAnalysisPreviewAnimation(enabled: Ref<boolean>) {
  const root = ref<HTMLElement | null>(null);
  const elapsedMs = ref(0);
  const inViewport = ref(true);
  const appActive = ref(typeof document === 'undefined'
    ? false
    : document.visibilityState === 'visible' && document.hasFocus());
  let frameId: number | null = null;
  let lastFrameAt: number | null = null;
  let observer: IntersectionObserver | null = null;

  const shouldRun = () => enabled.value && inViewport.value && appActive.value;

  const stopFrame = () => {
    if (frameId !== null) cancelAnimationFrame(frameId);
    frameId = null;
    lastFrameAt = null;
  };

  const frame = (now: number) => {
    frameId = null;
    if (!shouldRun()) {
      lastFrameAt = null;
      return;
    }
    if (lastFrameAt === null) {
      lastFrameAt = now;
    } else if (now - lastFrameAt >= FRAME_INTERVAL_MS) {
      elapsedMs.value += Math.min(now - lastFrameAt, 50);
      lastFrameAt = now;
    }
    frameId = requestAnimationFrame(frame);
  };

  const syncFrame = () => {
    if (shouldRun()) {
      if (frameId === null) frameId = requestAnimationFrame(frame);
    } else {
      stopFrame();
    }
  };

  const syncAppActive = () => {
    appActive.value = document.visibilityState === 'visible' && document.hasFocus();
    syncFrame();
  };

  onMounted(() => {
    observer = new IntersectionObserver(([entry]) => {
      inViewport.value = entry?.isIntersecting ?? false;
      syncFrame();
    }, { threshold: 0.01 });
    if (root.value) observer.observe(root.value);
    document.addEventListener('visibilitychange', syncAppActive);
    window.addEventListener('focus', syncAppActive);
    window.addEventListener('blur', syncAppActive);
    syncAppActive();
  });

  watch(enabled, syncFrame);

  onBeforeUnmount(() => {
    stopFrame();
    observer?.disconnect();
    document.removeEventListener('visibilitychange', syncAppActive);
    window.removeEventListener('focus', syncAppActive);
    window.removeEventListener('blur', syncAppActive);
  });

  return { root, elapsedMs };
}
