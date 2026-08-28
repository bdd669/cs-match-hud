<script setup lang="ts">
import { computed, onMounted } from 'vue';
import { Grip } from 'lucide-vue-next';
import AirStrafeSyncMeter from '../components/counter-strafing/AirStrafeSyncMeter.vue';
import type { AirStrafeSyncSnapshot } from '@core/counter-strafing/types';
import { clampHudBackgroundColor } from '@core/counter-strafing/hudDisplay';
import { saveAirStrafeSyncHudBounds } from '@core/counter-strafing/native';
import { airStrafeSyncSession } from '../composables/useAirStrafeSyncSession';
import { onHudDragPointerDown, useHudWindow } from './useHudWindow';
import { useHudLocateHighlight } from './useHudLocateHighlight';
import { localize as l } from '../i18n';
const snapshot = airStrafeSyncSession.snapshot;
const error = airStrafeSyncSession.error;
useHudWindow(saveAirStrafeSyncHudBounds);
onMounted(() => void airStrafeSyncSession.initialize());
const { isLocating } = useHudLocateHighlight();
const EMPTY: AirStrafeSyncSnapshot = {
  modelVersion: 2, revision: 0, listening: false, active: false, inputOnly: true, currentSyncRate: 0,
  currentCoordinationRate: 0, currentCoverageRate: 0,
  currentAccelCount: 0, elapsedMs: 0, inferredWindowMs: 755, directionState: 'idle', lastRecord: null,
  sessionSyncRate: 0, sessionCoordinationRate: 0, sessionCoverageRate: 0,
  sessionAccelCount: 0, validJumpCount: 0, droppedInputEvents: 0,
  recentRecords: [],
};
const airSync = computed(() => snapshot.value ?? EMPTY);
const moduleOpacity = computed(() => snapshot.value.hudOpacity ?? 1);
const hudBackgroundColor = computed(() =>
  clampHudBackgroundColor(snapshot.value.hudBackgroundColor),
);
const moduleLocked = computed(() => snapshot.value.hudLocked ?? false);
const statusMessage = computed(() => {
  if (!airSync.value.listening) return l('记录器未开启', 'Recorder stopped');
  if ((airSync.value.inputDiagnostics?.receivedEvents ?? 0) === 0) {
    return l('未收到 Raw Input', 'No Raw Input received');
  }
  if (airSync.value.contextAllowed === false) return l('等待 CS2 前台', 'Waiting for foreground CS2');
  return undefined;
});
</script>

<template>
  <div
    class="hud-root group/hud relative h-full w-full select-none overflow-hidden rounded-lg bg-transparent"
    :class="{ 'pointer-events-none': moduleLocked, 'hud-root--locating': isLocating }"
  >
    <div class="hud-custom-bg" :style="{ backgroundColor: hudBackgroundColor }" aria-hidden="true" />
    <div class="relative z-1 h-full w-full" :style="{ opacity: moduleOpacity }">
      <div class="hud-frame pointer-events-none absolute inset-0 z-10" />
      <div v-if="!moduleLocked" class="hud-drag-handle absolute right-0 bottom-0 z-20 flex h-8 w-8 cursor-grab items-center justify-center rounded-tl-lg bg-black/35 opacity-0 transition-opacity duration-150 group-hover/hud:opacity-100" @pointerdown="onHudDragPointerDown">
        <Grip class="h-4 w-4 text-white/75" />
      </div>
      <div v-if="error" class="flex h-full items-center justify-center px-4 text-[11px] text-rose-200">{{ error }}</div>
      <AirStrafeSyncMeter v-else class="h-full" :snapshot="airSync" :status="statusMessage" />
    </div>
  </div>
</template>
