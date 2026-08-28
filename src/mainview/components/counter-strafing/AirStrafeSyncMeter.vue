<script setup lang="ts">
import { computed } from 'vue';
import {
  airCurrentCoordinationRate,
  airSessionCoordinationRate,
  type AirStrafeSyncSnapshot,
} from '@core/counter-strafing/types';
import { localize as l } from '../../i18n';
import {
  airFillTone,
  airProgress,
  strafeHudTones,
  syncQuality,
} from './airStrafeHudState';

const props = withDefaults(defineProps<{
  snapshot: AirStrafeSyncSnapshot;
  compact?: boolean;
  status?: string;
}>(), {
  compact: false,
  status: undefined,
});

const coordination = computed(() => airCurrentCoordinationRate(props.snapshot));
const rated = computed(() => coordination.value != null && (
  props.snapshot.active || Boolean(props.snapshot.lastRecord?.rated)
));
const coordinationPct = computed(() => Math.round((coordination.value ?? 0) * 100));
const quality = computed(() => syncQuality(rated.value, coordination.value ?? 0));
const tones = computed(() => strafeHudTones(props.snapshot.directionState));
const progress = computed(() => airProgress(
  props.snapshot.active,
  props.snapshot.elapsedMs,
  props.snapshot.inferredWindowMs,
  Boolean(props.snapshot.lastRecord),
));
const fillTone = computed(() => airFillTone(
  props.snapshot.directionState,
  props.snapshot.active,
  quality.value,
));
const effectivePct = computed(() => Math.round(props.snapshot.currentSyncRate * 100));
const sessionPct = computed(() => {
  const value = airSessionCoordinationRate(props.snapshot);
  return value == null ? '—' : `${Math.round(value * 100)}%`;
});
const showStatus = computed(() => Boolean(props.status) && !props.snapshot.active);
const accelCount = computed(() => props.snapshot.currentAccelCount ?? 0);
const showCombo = computed(() => accelCount.value > 0);
const leftKeyLabel = computed(() => props.snapshot.leftKeyLabel?.trim() || 'A');
const rightKeyLabel = computed(() => props.snapshot.rightKeyLabel?.trim() || 'D');
</script>

<template>
  <div
    class="kz-hud"
    :class="{ 'kz-hud--compact': compact }"
    role="img"
    :aria-label="l('空中输入协调率', 'Air input coordination')"
  >
    <p v-if="showStatus" class="kz-status">{{ status }}</p>

    <div class="kz-strafe">
      <div class="kz-key" :class="`kz-key--${tones.a}`">
        <svg class="kz-chevron" :class="{ 'kz-chevron--on': tones.mouse === 'left' }" viewBox="0 0 8 13" aria-hidden="true">
          <path d="M6.2 2.2 L1.8 6.5 L6.2 10.8" />
        </svg>
        <span class="kz-cap">{{ leftKeyLabel }}</span>
      </div>

      <div class="kz-sync" :class="`kz-sync--${quality}`">
        <span class="kz-sync-value">{{ rated ? coordinationPct : '—' }}</span>
        <span v-if="rated" class="kz-sync-unit">%</span>
      </div>

      <div class="kz-key kz-key--right" :class="`kz-key--${tones.d}`">
        <span class="kz-cap">{{ rightKeyLabel }}</span>
        <svg class="kz-chevron" :class="{ 'kz-chevron--on': tones.mouse === 'right' }" viewBox="0 0 8 13" aria-hidden="true">
          <path d="M1.8 2.2 L6.2 6.5 L1.8 10.8" />
        </svg>
      </div>
    </div>

    <p
      v-if="showCombo"
      :key="accelCount"
      class="kz-combo kz-combo--pop"
    >
      <span class="kz-combo-count">×{{ accelCount }}</span>
      <span class="kz-combo-unit">{{ l('加速', 'accels') }}</span>
    </p>
    <p v-else class="kz-combo kz-combo--placeholder" aria-hidden="true" />

    <div class="kz-air" :class="`kz-air--${fillTone}`">
      <div class="kz-air-fill" :style="{ width: `${progress * 100}%` }" />
    </div>

    <div class="kz-meta">
      <span>{{ l('推算有效', 'Est. effective') }} {{ effectivePct }}%</span>
      <span>{{ l('会话协调', 'Session coord.') }} {{ sessionPct }}</span>
    </div>
  </div>
</template>

<style scoped>
.kz-hud {
  container-type: size;
  display: flex;
  height: 100%;
  min-height: 4.5rem;
  flex-direction: column;
  justify-content: center;
  gap: 0.45rem;
  padding: 0.55rem 0.75rem;
  color: #f8fafc;
  -webkit-font-smoothing: antialiased;
}

.kz-status {
  margin: 0;
  text-align: center;
  font-size: 10px;
  line-height: 1.2;
  color: rgb(248 250 252 / 0.55);
  text-wrap: pretty;
}

.kz-strafe {
  display: grid;
  grid-template-columns: 1fr auto 1fr;
  align-items: center;
  gap: 0.5rem;
}

.kz-key {
  display: flex;
  min-width: 2.4rem;
  height: 1.7rem;
  align-items: center;
  justify-content: center;
  justify-self: start;
  gap: 0.32rem;
  padding: 0 0.55rem;
  border-radius: 7px;
  background: transparent;
  box-shadow: none;
  color: rgb(248 250 252 / 0.78);
  transition-property: color, background-color, box-shadow;
  transition-duration: 180ms;
  transition-timing-function: cubic-bezier(0.2, 0, 0, 1);
}

.kz-key--right {
  justify-self: end;
}

.kz-cap {
  display: block;
  height: 13px;
  font-family: Bahnschrift, 'Segoe UI', 'Microsoft YaHei UI', sans-serif;
  font-size: 13px;
  font-weight: 600;
  letter-spacing: 0.03em;
  line-height: 13px;
  font-variant-numeric: tabular-nums;
  text-shadow: 0 1px 0 rgb(0 0 0 / 0.7);
  transform: translateY(1px);
}

.kz-chevron {
  display: block;
  width: 8px;
  height: 13px;
  flex-shrink: 0;
  opacity: 0.28;
  overflow: hidden;
  transition-property: opacity;
  transition-duration: 180ms;
  transition-timing-function: cubic-bezier(0.2, 0, 0, 1);
}

.kz-chevron path {
  fill: none;
  stroke: currentColor;
  stroke-width: 1.55;
  stroke-linecap: round;
  stroke-linejoin: round;
}

.kz-chevron--on {
  opacity: 0.92;
}

.kz-key--matched {
  background: rgb(52 211 153 / 0.18);
  box-shadow: 0 4px 14px rgb(16 185 129 / 0.14);
  color: #ecfdf5;
}

.kz-key--opposed,
.kz-key--conflict {
  background: rgb(248 113 113 / 0.18);
  box-shadow: 0 4px 14px rgb(248 113 113 / 0.12);
  color: #fef2f2;
}

.kz-sync {
  display: flex;
  min-width: 4.5rem;
  align-items: baseline;
  justify-content: center;
  justify-self: center;
  color: #5eead4;
  text-shadow:
    0 1px 2px rgb(0 0 0 / 0.9),
    0 0 14px rgb(0 0 0 / 0.45);
}

.kz-sync-value {
  font-family: ui-monospace, Consolas, monospace;
  font-size: 28px;
  font-weight: 700;
  line-height: 1;
  font-variant-numeric: tabular-nums;
}

.kz-sync-unit {
  margin-left: 0.12rem;
  font-size: 11px;
  font-weight: 600;
  opacity: 0.7;
}

.kz-sync--good { color: #4ade80; }
.kz-sync--ok { color: #fbbf24; }
.kz-sync--poor { color: #ff7875; }
.kz-sync--idle { color: rgb(248 250 252 / 0.55); }

.kz-combo {
  display: flex;
  min-height: 1.05rem;
  margin: 0;
  align-items: baseline;
  justify-content: center;
  gap: 0.22rem;
  color: #fde68a;
  text-shadow:
    0 1px 2px rgb(0 0 0 / 0.9),
    0 0 12px rgb(251 191 36 / 0.35);
  transform-origin: center;
}

.kz-combo--placeholder {
  visibility: hidden;
}

.kz-combo-count {
  font-family: ui-monospace, Consolas, monospace;
  font-size: 16px;
  font-weight: 800;
  line-height: 1;
  letter-spacing: 0.02em;
  font-variant-numeric: tabular-nums;
}

.kz-combo-unit {
  font-size: 10px;
  font-weight: 700;
  letter-spacing: 0.08em;
  opacity: 0.78;
}

.kz-combo--pop {
  animation: kz-combo-pop 280ms cubic-bezier(0.34, 1.56, 0.64, 1);
}

@keyframes kz-combo-pop {
  0% {
    opacity: 0.35;
    transform: scale(1.55) translateY(3px);
  }
  100% {
    opacity: 1;
    transform: scale(1) translateY(0);
  }
}

.kz-air {
  height: 6px;
  overflow: hidden;
  border-radius: 999px;
  background: rgb(255 255 255 / 0.12);
  box-shadow: inset 0 0 0 1px rgb(0 0 0 / 0.25);
}

.kz-air-fill {
  height: 100%;
  border-radius: inherit;
  background: #5eead4;
  transition-property: width, background-color;
  transition-duration: 150ms;
  transition-timing-function: cubic-bezier(0.2, 0, 0, 1);
}

.kz-air--matched .kz-air-fill { background: #34d399; }
.kz-air--desync .kz-air-fill { background: #ff4d4f; }
.kz-air--neutral .kz-air-fill { background: #fbbf24; }
.kz-air--idle .kz-air-fill { background: rgb(148 163 184 / 0.7); }

.kz-meta {
  display: flex;
  justify-content: space-between;
  gap: 0.5rem;
  font-family: ui-monospace, Consolas, monospace;
  font-size: 10px;
  line-height: 1;
  color: rgb(248 250 252 / 0.48);
  font-variant-numeric: tabular-nums;
  text-shadow: 0 1px 2px rgb(0 0 0 / 0.8);
}

.kz-hud--compact .kz-meta,
.kz-hud--compact .kz-status {
  display: none;
}

.kz-hud--compact {
  min-height: 0;
  gap: 2px;
  padding: 4px 8px;
}

.kz-hud--compact .kz-sync-value {
  font-size: 22px;
}

.kz-hud--compact .kz-combo-count {
  font-size: 13px;
}

@container (max-height: 72px) {
  .kz-status,
  .kz-meta {
    display: none;
  }

  .kz-hud {
    gap: 0.28rem;
    padding: 0.35rem 0.55rem;
  }

  .kz-sync-value {
    font-size: 22px;
  }

  .kz-combo-count {
    font-size: 13px;
  }
}
</style>
