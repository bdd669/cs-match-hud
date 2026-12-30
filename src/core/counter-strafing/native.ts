import { invoke } from '@tauri-apps/api/core';
import { emitTo, listen, type UnlistenFn } from '@tauri-apps/api/event';
import { WebviewWindow } from '@tauri-apps/api/webviewWindow';
import type {
  BindingRole,
  AirStrafeSyncRecord,
  AirStrafeSyncSnapshot,
  CounterStrafingAssessmentRecord,
  CounterStrafingAssessmentSnapshot,
  CounterStrafingSettings,
  CounterStrafingSessionDataSnapshot,
  CounterStrafingSnapshot,
  GsiStatus,
  DesktopHudPlacementV3,
  GameBarLayoutSizeRequest,
  HudDesktopGeometryEvent,
  HudLayoutDocumentV3,
  RecoilTraceRecord,
  RecoilTraceSnapshot,
  ShootingErrorRecord,
  WidgetRuntimeSnapshot,
} from '@core/counter-strafing/types';

const HUD_LOCATE_EVENT = 'counter-strafing-hud-locate';
const HUD_WINDOW_LABELS = {
  shooting: 'counter-strafing-hud',
  assessment: 'counter-strafing-assessment-hud',
  recoil: 'recoil-trace-hud',
  airSync: 'air-strafe-sync-hud',
} as const;

export type CounterStrafingHudKind = keyof typeof HUD_WINDOW_LABELS;

export async function loadCounterStrafingSettings(): Promise<CounterStrafingSettings> {
  return invoke<CounterStrafingSettings>('load_counter_strafing_settings_cmd');
}

export async function saveCounterStrafingSettings(
  settings: CounterStrafingSettings,
): Promise<CounterStrafingSnapshot> {
  return invoke<CounterStrafingSnapshot>('save_counter_strafing_settings_cmd', { settings });
}

export async function resetCounterStrafingSettings(): Promise<CounterStrafingSnapshot> {
  return invoke<CounterStrafingSnapshot>('reset_counter_strafing_settings_cmd');
}

export async function getCounterStrafingSnapshot(): Promise<CounterStrafingSnapshot> {
  return invoke<CounterStrafingSnapshot>('get_counter_strafing_snapshot');
}

export async function getGameBarWidgetRuntime(): Promise<WidgetRuntimeSnapshot> {
  return invoke<WidgetRuntimeSnapshot>('get_gamebar_widget_runtime');
}

export async function getHudLayout(): Promise<HudLayoutDocumentV3> {
  return invoke<HudLayoutDocumentV3>('get_hud_layout');
}

export async function applyHudLayout(layout: HudLayoutDocumentV3): Promise<HudLayoutDocumentV3> {
  return invoke<HudLayoutDocumentV3>('apply_hud_layout', { layout });
}

export async function previewDesktopHudGeometry(placement: DesktopHudPlacementV3): Promise<void> {
  return invoke<void>('preview_desktop_hud_geometry', { placement });
}

export async function previewGameBarHudLayout(layout: HudLayoutDocumentV3): Promise<void> {
  return invoke<void>('preview_gamebar_hud_layout', { layout });
}

export async function onHudDesktopGeometry(
  handler: (event: HudDesktopGeometryEvent) => void,
): Promise<UnlistenFn> {
  return listen<HudDesktopGeometryEvent>('hud-desktop-geometry', (event) => {
    handler(event.payload);
  });
}

export async function onCounterStrafingSettings(
  handler: (settings: CounterStrafingSettings) => void,
): Promise<UnlistenFn> {
  return listen<CounterStrafingSettings>('counter-strafing-settings', (event) => {
    handler(event.payload);
  });
}

export async function resetHudLayout(): Promise<HudLayoutDocumentV3> {
  return invoke<HudLayoutDocumentV3>('reset_hud_layout');
}

export async function requestGameBarLayoutSize(): Promise<GameBarLayoutSizeRequest> {
  return invoke<GameBarLayoutSizeRequest>('request_gamebar_layout_size');
}

export async function onGameBarWidgetRuntime(
  handler: (snapshot: WidgetRuntimeSnapshot) => void,
): Promise<UnlistenFn> {
  return listen<WidgetRuntimeSnapshot>('gamebar-widget-runtime', (event) => {
    handler(event.payload);
  });
}

export async function getCounterStrafingGsiStatus(): Promise<GsiStatus> {
  return invoke<GsiStatus>('get_counter_strafing_gsi_status');
}

export async function installOrRepairCounterStrafingGsi(
  cs2Path?: string,
): Promise<GsiStatus> {
  return invoke<GsiStatus>('install_or_repair_counter_strafing_gsi', {
    cs2Path: cs2Path ?? null,
  });
}

export async function removeCounterStrafingGsiConfig(): Promise<GsiStatus> {
  return invoke<GsiStatus>('remove_counter_strafing_gsi_config');
}

export async function onCounterStrafingGsiStatus(
  handler: (status: GsiStatus) => void,
): Promise<UnlistenFn> {
  return listen<GsiStatus>('counter-strafing-gsi-status', (event) => {
    handler(event.payload);
  });
}

export async function startCounterStrafing(showHud = true): Promise<CounterStrafingSnapshot> {
  return invoke<CounterStrafingSnapshot>('start_counter_strafing', { showHud });
}

export async function stopCounterStrafing(): Promise<CounterStrafingSnapshot> {
  return invoke<CounterStrafingSnapshot>('stop_counter_strafing');
}

export async function getRecoilTraceSnapshot(): Promise<RecoilTraceSnapshot> {
  return invoke<RecoilTraceSnapshot>('get_recoil_trace_snapshot');
}

export async function startRecoilTrace(
  showHud = true,
): Promise<RecoilTraceSnapshot> {
  return invoke<RecoilTraceSnapshot>('start_recoil_trace', { showHud });
}

export async function stopRecoilTrace(): Promise<RecoilTraceSnapshot> {
  return invoke<RecoilTraceSnapshot>('stop_recoil_trace');
}

export async function clearRecoilTraceRecords(): Promise<RecoilTraceSnapshot> {
  return invoke<RecoilTraceSnapshot>('clear_recoil_trace_records');
}

export async function getAirStrafeSyncSnapshot(): Promise<AirStrafeSyncSnapshot> {
  return invoke<AirStrafeSyncSnapshot>('get_air_strafe_sync_snapshot');
}

export async function startAirStrafeSync(showHud = true): Promise<AirStrafeSyncSnapshot> {
  return invoke<AirStrafeSyncSnapshot>('start_air_strafe_sync', { showHud });
}

export async function stopAirStrafeSync(): Promise<AirStrafeSyncSnapshot> {
  return invoke<AirStrafeSyncSnapshot>('stop_air_strafe_sync');
}

export async function clearAirStrafeSyncRecords(): Promise<AirStrafeSyncSnapshot> {
  return invoke<AirStrafeSyncSnapshot>('clear_air_strafe_sync_records');
}

export async function clearCounterStrafingRecords(): Promise<CounterStrafingSnapshot> {
  return invoke<CounterStrafingSnapshot>('clear_counter_strafing_records');
}

export async function clearCounterStrafingSessionData(): Promise<CounterStrafingSessionDataSnapshot> {
  return invoke<CounterStrafingSessionDataSnapshot>('clear_counter_strafing_session_data');
}

export async function showCounterStrafingHud(): Promise<CounterStrafingSnapshot> {
  return invoke<CounterStrafingSnapshot>('show_counter_strafing_hud');
}

export async function hideCounterStrafingHud(): Promise<CounterStrafingSnapshot> {
  return invoke<CounterStrafingSnapshot>('hide_counter_strafing_hud');
}

export async function hideCounterStrafingDesktopOverlays(): Promise<void> {
  return invoke<void>('hide_counter_strafing_desktop_overlays');
}

export async function saveCounterStrafingAssessmentHudBounds(bounds: {
  x: number;
  y: number;
  width: number;
  height: number;
}): Promise<void> {
  return invoke<void>('save_counter_strafing_assessment_hud_bounds', bounds);
}

export async function getCounterStrafingAssessmentSnapshot(): Promise<CounterStrafingAssessmentSnapshot> {
  return invoke<CounterStrafingAssessmentSnapshot>('get_counter_strafing_assessment_snapshot');
}

export async function clearCounterStrafingAssessmentRecords(): Promise<CounterStrafingAssessmentSnapshot> {
  return invoke<CounterStrafingAssessmentSnapshot>('clear_counter_strafing_assessment_records');
}

export async function exportCounterStrafingTuningSamples(
  path: string,
  content: string,
): Promise<void> {
  return invoke<void>('export_counter_strafing_tuning_samples', { path, content });
}

export async function showCounterStrafingAssessmentHud(): Promise<CounterStrafingAssessmentSnapshot> {
  return invoke<CounterStrafingAssessmentSnapshot>('show_counter_strafing_assessment_hud');
}

export async function hideCounterStrafingAssessmentHud(): Promise<CounterStrafingAssessmentSnapshot> {
  return invoke<CounterStrafingAssessmentSnapshot>('hide_counter_strafing_assessment_hud');
}

export async function locateCounterStrafingHud(kind: CounterStrafingHudKind): Promise<void> {
  return emitTo(HUD_WINDOW_LABELS[kind], HUD_LOCATE_EVENT);
}

export async function isDesktopHudWindowVisible(kind: CounterStrafingHudKind): Promise<boolean> {
  const window = await WebviewWindow.getByLabel(HUD_WINDOW_LABELS[kind]);
  if (!window) return false;
  try {
    return await window.isVisible();
  } catch {
    return false;
  }
}

export async function onCounterStrafingHudLocate(handler: () => void): Promise<UnlistenFn> {
  return listen(HUD_LOCATE_EVENT, handler);
}

export async function onCounterStrafingAssessmentRecord(
  handler: (record: CounterStrafingAssessmentRecord) => void,
): Promise<UnlistenFn> {
  return listen<CounterStrafingAssessmentRecord>('counter-strafing-assessment-record', (event) => {
    handler(event.payload);
  });
}

export async function onCounterStrafingAssessmentSnapshot(
  handler: (snapshot: CounterStrafingAssessmentSnapshot) => void,
): Promise<UnlistenFn> {
  return listen<CounterStrafingAssessmentSnapshot>('counter-strafing-assessment-snapshot', (event) => {
    handler(event.payload);
  });
}

export async function saveHudBounds(bounds: {
  x: number;
  y: number;
  width: number;
  height: number;
}): Promise<void> {
  return invoke<void>('save_hud_bounds', bounds);
}

export async function saveRecoilTraceHudBounds(
  bounds: { x: number; y: number; width: number; height: number },
): Promise<void> {
  return invoke<void>('save_recoil_trace_hud_bounds', bounds);
}

export async function saveAirStrafeSyncHudBounds(
  bounds: { x: number; y: number; width: number; height: number },
): Promise<void> {
  return invoke<void>('save_air_strafe_sync_hud_bounds', bounds);
}

export async function showRecoilTraceHud(): Promise<void> {
  return invoke<void>('show_recoil_trace_hud');
}

export async function hideRecoilTraceHud(): Promise<void> {
  return invoke<void>('hide_recoil_trace_hud');
}

export async function showAirStrafeSyncHud(): Promise<void> {
  return invoke<void>('show_air_strafe_sync_hud');
}

export async function hideAirStrafeSyncHud(): Promise<void> {
  return invoke<void>('hide_air_strafe_sync_hud');
}

export async function startBindingCapture(role: BindingRole): Promise<CounterStrafingSnapshot> {
  return invoke<CounterStrafingSnapshot>('start_binding_capture', { role });
}

export async function cancelBindingCapture(): Promise<CounterStrafingSnapshot> {
  return invoke<CounterStrafingSnapshot>('cancel_binding_capture');
}

export async function resetKeyMap(): Promise<CounterStrafingSnapshot> {
  return invoke<CounterStrafingSnapshot>('reset_key_map');
}

export async function onCounterStrafingShot(
  handler: (record: ShootingErrorRecord) => void,
): Promise<UnlistenFn> {
  return listen<ShootingErrorRecord>('counter-strafing-shot', (event) => {
    handler(event.payload);
  });
}

export async function onCounterStrafingSnapshot(
  handler: (snapshot: CounterStrafingSnapshot) => void,
): Promise<UnlistenFn> {
  return listen<CounterStrafingSnapshot>('counter-strafing-snapshot', (event) => {
    handler(event.payload);
  });
}

export async function onCounterStrafingStatus(
  handler: (snapshot: CounterStrafingSnapshot) => void,
): Promise<UnlistenFn> {
  return listen<CounterStrafingSnapshot>('counter-strafing-status', (event) => {
    handler(event.payload);
  });
}

export async function onRecoilTraceStatus(
  handler: (snapshot: RecoilTraceSnapshot) => void,
): Promise<UnlistenFn> {
  return listen<RecoilTraceSnapshot>('recoil-trace-status', (event) => handler(event.payload));
}

export async function onRecoilTraceLive(
  handler: (snapshot: RecoilTraceSnapshot) => void,
): Promise<UnlistenFn> {
  return listen<RecoilTraceSnapshot>('recoil-trace-live', (event) => handler(event.payload));
}

export async function onRecoilTraceRecord(
  handler: (record: RecoilTraceRecord) => void,
): Promise<UnlistenFn> {
  return listen<RecoilTraceRecord>('recoil-trace-record', (event) => handler(event.payload));
}

export async function onAirStrafeSyncStatus(
  handler: (snapshot: AirStrafeSyncSnapshot) => void,
): Promise<UnlistenFn> {
  return listen<AirStrafeSyncSnapshot>('air-strafe-sync-status', (event) => handler(event.payload));
}

export async function onAirStrafeSyncLive(
  handler: (snapshot: AirStrafeSyncSnapshot) => void,
): Promise<UnlistenFn> {
  return listen<AirStrafeSyncSnapshot>('air-strafe-sync-live', (event) => handler(event.payload));
}

export async function onAirStrafeSyncRecord(
  handler: (record: AirStrafeSyncRecord) => void,
): Promise<UnlistenFn> {
  return listen<AirStrafeSyncRecord>('air-strafe-sync-record', (event) => handler(event.payload));
}

export async function relaunchAsAdmin(): Promise<void> {
  return invoke<void>('relaunch_as_admin');
}
