import {
  getGameBarWidgetSetupBlocker,
  isGameBarWidgetReady,
  type GameBarWidgetConnectionStatus,
  type GameBarWidgetPhase,
  type GameBarWidgetProgressEvent,
  type GameBarWidgetStatus,
} from '@core/gamebar-widget/types';
import { computed, onUnmounted, ref, watch } from 'vue';
import type { useGameBarWidget } from './useGameBarWidget';
import { counterStrafingListening } from './useCounterStrafingSession';
import {
  useHudEnvironmentState,
  type GameDisplayMode,
} from './useHudEnvironmentState';

export type HudEnvironmentIslandKind =
  | 'checking'
  | 'installRequired'
  | 'repairRequired'
  | 'installing'
  | 'unknown'
  | 'ready';

export interface HudEnvironmentIslandState {
  kind: HudEnvironmentIslandKind;
  progressPercent: number | null;
  actionable: boolean;
}

export function shouldApplyHudPreflightResult(
  requestId: number,
  activeRequestId: number,
  mode: GameDisplayMode | null,
): boolean {
  return requestId === activeRequestId && mode === 'exclusiveFullscreen';
}

export function hasHudPreflightSnapshot(
  status: GameBarWidgetStatus | null,
  connection: GameBarWidgetConnectionStatus | null,
): boolean {
  return status !== null && connection !== null;
}

export function resolveHudEnvironmentIslandState(input: {
  fullscreen: boolean;
  checking: boolean;
  checkFailed: boolean;
  showReady: boolean;
  status: GameBarWidgetStatus | null;
  connection: GameBarWidgetConnectionStatus | null;
  phase: GameBarWidgetPhase;
  progress: GameBarWidgetProgressEvent | null;
  busy: boolean;
  connectionRepairing: boolean;
  recording: boolean;
  installIssueCode: string | null;
}): HudEnvironmentIslandState | null {
  if (!input.fullscreen) return null;

  if (input.busy && input.phase !== 'uninstalling') {
    return {
      kind: 'installing',
      progressPercent: input.progress?.percent == null
        ? null
        : Math.round(input.progress.percent),
      actionable: false,
    };
  }

  if (input.status && (!input.status.gameBarInstalled || !input.status.installed)) {
    return { kind: 'installRequired', progressPercent: null, actionable: true };
  }

  if (input.checkFailed) {
    return { kind: 'unknown', progressPercent: null, actionable: true };
  }

  const blocker = input.status
    ? getGameBarWidgetSetupBlocker(
      input.status,
      input.connection,
      input.recording,
      input.installIssueCode,
    )
    : null;
  if (blocker) {
    return { kind: 'repairRequired', progressPercent: null, actionable: true };
  }

  if (input.checking || input.connectionRepairing) {
    return { kind: 'checking', progressPercent: null, actionable: false };
  }

  if (input.status && !isGameBarWidgetReady(input.status, input.connection)) {
    return { kind: 'repairRequired', progressPercent: null, actionable: true };
  }

  if (input.showReady && isGameBarWidgetReady(input.status, input.connection)) {
    return { kind: 'ready', progressPercent: null, actionable: false };
  }

  return null;
}

export function useHudEnvironment(widget: ReturnType<typeof useGameBarWidget>) {
  const state = useHudEnvironmentState();
  const preflightChecking = ref(false);
  const preflightError = ref<string | null>(null);
  const showReadyConfirmation = ref(false);

  let runId = 0;
  let inFlight: Promise<void> | null = null;
  let inFlightRunId = 0;
  let queuedPreflight = false;
  let queuedRepair = false;
  let readyTimer: ReturnType<typeof window.setTimeout> | null = null;

  function clearReadyTimer() {
    if (readyTimer != null) window.clearTimeout(readyTimer);
    readyTimer = null;
  }

  function showReadyBriefly() {
    clearReadyTimer();
    showReadyConfirmation.value = true;
    readyTimer = window.setTimeout(() => {
      showReadyConfirmation.value = false;
      readyTimer = null;
    }, 1800);
  }

  function invalidatePreflight() {
    runId += 1;
    preflightChecking.value = false;
    preflightError.value = null;
    showReadyConfirmation.value = false;
    clearReadyTimer();
  }

  async function runWidgetPreflight(options?: { repairConnection?: boolean }): Promise<void> {
    if (state.gameDisplayMode.value !== 'exclusiveFullscreen') return;
    const repairConnection = options?.repairConnection ?? false;
    if (inFlight) {
      if (inFlightRunId !== runId) {
        queuedPreflight = true;
        preflightChecking.value = true;
        preflightError.value = null;
        showReadyConfirmation.value = false;
        clearReadyTimer();
      }
      queuedRepair ||= repairConnection;
      return inFlight;
    }

    const currentRunId = ++runId;
    inFlightRunId = currentRunId;
    preflightChecking.value = true;
    preflightError.value = null;
    showReadyConfirmation.value = false;
    clearReadyTimer();

    inFlight = (async () => {
      const [statusResult, connectionResult] = await Promise.allSettled([
        widget.refreshStatus(),
        widget.refreshConnectionStatus(),
      ]);

      if (!shouldApplyHudPreflightResult(
        currentRunId,
        runId,
        state.gameDisplayMode.value,
      )) return;

      const rejectedResult = statusResult.status === 'rejected'
        ? statusResult
        : connectionResult.status === 'rejected'
          ? connectionResult
          : null;
      if (rejectedResult) {
        preflightError.value = rejectedResult.reason instanceof Error
          ? rejectedResult.reason.message
          : String(rejectedResult.reason);
        return;
      }

      const status = widget.status.value;
      const canRepair =
        repairConnection &&
        status?.installed &&
        status.loopbackState === 'missing' &&
        status.trust.runtimeState !== 'blockedBySmartAppControl' &&
        status.trust.runtimeState !== 'blockedByCodeIntegrity';

      if (canRepair) {
        await widget.repairConnection();
        if (!shouldApplyHudPreflightResult(
          currentRunId,
          runId,
          state.gameDisplayMode.value,
        )) return;
        await widget.refreshConnectionStatus();
      }

      if (isGameBarWidgetReady(widget.status.value, widget.connectionStatus.value)) {
        showReadyBriefly();
      }
    })().catch((error) => {
      if (shouldApplyHudPreflightResult(
        currentRunId,
        runId,
        state.gameDisplayMode.value,
      )) {
        preflightError.value = error instanceof Error ? error.message : String(error);
      }
    }).finally(() => {
      if (currentRunId === runId) preflightChecking.value = false;
      inFlight = null;
      inFlightRunId = 0;
      const shouldRunAgain = queuedPreflight || queuedRepair;
      const shouldRepair = queuedRepair;
      queuedPreflight = false;
      queuedRepair = false;
      if (shouldRunAgain && state.gameDisplayMode.value === 'exclusiveFullscreen') {
        void runWidgetPreflight({ repairConnection: shouldRepair });
      }
    });

    return inFlight;
  }

  watch(
    state.gameDisplayMode,
    (mode) => {
      if (mode === 'exclusiveFullscreen') {
        if (!hasHudPreflightSnapshot(widget.status.value, widget.connectionStatus.value)) {
          void runWidgetPreflight();
        }
        widget.ensureSessionUpdateCheck();
      } else {
        invalidatePreflight();
      }
    },
    { immediate: true },
  );

  watch(
    () => [widget.busy.value, widget.connectionRepairing.value] as const,
    ([busy, repairing], [previousBusy, previousRepairing]) => {
      if (
        state.gameDisplayMode.value === 'exclusiveFullscreen' &&
        ((previousBusy && !busy) || (previousRepairing && !repairing))
      ) {
        void runWidgetPreflight();
      }
    },
  );

  const islandState = computed(() =>
    resolveHudEnvironmentIslandState({
      fullscreen: state.gameDisplayMode.value === 'exclusiveFullscreen',
      checking: preflightChecking.value,
      checkFailed: Boolean(preflightError.value),
      showReady: showReadyConfirmation.value,
      status: widget.status.value,
      connection: widget.connectionStatus.value,
      phase: widget.phase.value,
      progress: widget.progress.value,
      busy: widget.busy.value,
      connectionRepairing: widget.connectionRepairing.value,
      recording: counterStrafingListening.value,
      installIssueCode: widget.installIssueCode.value,
    }),
  );

  onUnmounted(() => {
    invalidatePreflight();
  });

  return {
    ...state,
    widget,
    preflightChecking,
    preflightError,
    islandState,
    runWidgetPreflight,
  };
}
