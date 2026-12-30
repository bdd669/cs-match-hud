use super::hud_window;
use crate::counter_strafing::assessment_engine::CounterStrafingAssessmentEngine;
use crate::counter_strafing::engine::{mouse_label, vk_label, CounterStrafingEngine};
use crate::counter_strafing::gsi::{GsiDecision, GsiIgnoreReason, GsiInputReader, GsiSupervisor};
use crate::counter_strafing::hud_layout::{
    anchor_origin, gamebar_modules_for_legacy_widget, normalize_document, sync_legacy_layout_cache,
    DesktopHudPlacement, GameBarLayoutSizeRequest, HudDesktopGeometryEvent, HudLayoutDocumentV3,
    HudLayoutService,
};
use crate::counter_strafing::input_analysis::SharedInputAnalysis;
use crate::counter_strafing::ipc_server;
use crate::counter_strafing::movement_crosshair::{
    weapon_max_speed_units, MovementCrosshairEstimator,
};
use crate::counter_strafing::settings::{
    load_counter_strafing_settings, save_counter_strafing_settings,
    save_counter_strafing_settings_if_current,
};
use crate::counter_strafing::thread_join::{join_with_timeout, lock_with_timeout};
use crate::counter_strafing::types::{
    apply_hud_display_to_assessment_snapshot, apply_hud_display_to_snapshot,
    clamp_gamebar_assessment_ratio, gamebar_layout_from_settings, normalize_gamebar_layout,
    AirStrafeSyncRecord, AirStrafeSyncSnapshot, BindingRole, CounterStrafingAssessmentRecord,
    CounterStrafingAssessmentSnapshot, CounterStrafingSessionDataSnapshot, CounterStrafingSettings,
    CounterStrafingSnapshot, GameBarIpcSnapshot, GameBarWidgetLayout, GsiStatus, HudAnchor,
    HudLayoutMode, InputBinding, InputEvent, InputSource, MovingCrosshairSnapshot,
    RawInputDiagnostics, RawInputEvent, RawInputKind, RecoilTraceRecord, RecoilTraceSnapshot, SampleContextMode, ShootingErrorRecord,
    ShootingHudIpcSnapshot, WidgetRuntimeSnapshot,
};
use crate::counter_strafing::win_input::{self, InputListener, ScreenRect};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, TryLockError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};

pub const HUD_WINDOW_LABEL: &str = "counter-strafing-hud";
pub const ASSESSMENT_HUD_WINDOW_LABEL: &str = "counter-strafing-assessment-hud";
pub const RECOIL_HUD_WINDOW_LABEL: &str = "recoil-trace-hud";
pub const AIR_SYNC_HUD_WINDOW_LABEL: &str = "air-strafe-sync-hud";
const HUD_LOCATE_EVENT: &str = "counter-strafing-hud-locate";
const HUD_WIDTH: f64 = 360.0;
const HUD_HEIGHT: f64 = 116.0;
const HUD_MAX_WIDTH: f64 = 1920.0;
const HUD_MAX_HEIGHT: f64 = 1080.0;
const ASSESSMENT_HUD_WIDTH: f64 = HUD_WIDTH;
const ASSESSMENT_HUD_HEIGHT: f64 = HUD_HEIGHT;
const HUD_MARGIN: i32 = 12;
const HUD_STACK_GAP: i32 = 4;
const SNAPSHOT_EMIT_INTERVAL: Duration = Duration::from_millis(200);
const SNAPSHOT_STATS_COALESCE: Duration = Duration::from_millis(16);
const ANALYSIS_LIVE_EMIT_INTERVAL: Duration = Duration::from_millis(33);
const MAX_EVENT_BATCH: usize = 512;
const INPUT_EVENT_BATCH_WINDOW: Duration = Duration::from_millis(1);
const INPUT_ANALYSIS_TICK_INTERVAL: Duration = Duration::from_millis(8);
const INPUT_ANALYSIS_CONTEXT_REFRESH: Duration = Duration::from_millis(50);
const COUNTER_MAINTENANCE_INTERVAL: Duration = Duration::from_millis(50);
const MOVING_CROSSHAIR_INTERVAL: Duration = Duration::from_millis(16);
const GSI_CONFIRM_DELAY: Duration = Duration::from_millis(80);
const REALTIME_RECORD_TAIL: usize = 64;
const REALTIME_RECOIL_TRACE_TAIL: usize = 8;
const REALTIME_AIR_SYNC_TAIL: usize = 16;
const HUD_GEOMETRY_EMIT_INTERVAL: Duration = Duration::from_millis(33);
const HUD_BOUNDS_PERSIST_DEBOUNCE: Duration = Duration::from_millis(180);
const HUD_BOUNDS_SUPPRESS_HOLD: Duration = Duration::from_millis(80);
const HUD_DESKTOP_GEOMETRY_EVENT: &str = "hud-desktop-geometry";

fn should_configure_gsi_on_recording_start(
    settings: &CounterStrafingSettings,
    status: &GsiStatus,
) -> bool {
    settings.gsi_enhancement_enabled && !status.configured
}

fn settings_differ_only_by_input_filter(
    previous: &CounterStrafingSettings,
    next: &CounterStrafingSettings,
) -> bool {
    if previous.gsi_enhancement_enabled == next.gsi_enhancement_enabled {
        return false;
    }
    let (Ok(mut previous), Ok(mut next)) =
        (serde_json::to_value(previous), serde_json::to_value(next))
    else {
        return false;
    };
    let Some(previous) = previous.as_object_mut() else {
        return false;
    };
    let Some(next) = next.as_object_mut() else {
        return false;
    };
    previous.remove("gsiEnhancementEnabled");
    next.remove("gsiEnhancementEnabled");
    previous == next
}

fn clamp_hud_width(width: f64) -> f64 {
    width.clamp(1.0, HUD_MAX_WIDTH)
}

fn clamp_hud_height(height: f64) -> f64 {
    height.clamp(1.0, HUD_MAX_HEIGHT)
}

fn shooting_hud_bounds_complete(settings: &CounterStrafingSettings) -> bool {
    settings.hud_x.is_some()
        && settings.hud_y.is_some()
        && settings.hud_width.is_some()
        && settings.hud_height.is_some()
}

fn assessment_hud_bounds_complete(settings: &CounterStrafingSettings) -> bool {
    settings.assessment_hud_x.is_some()
        && settings.assessment_hud_y.is_some()
        && settings.assessment_hud_width.is_some()
        && settings.assessment_hud_height.is_some()
}

fn shooting_hud_bounds_layout_changed(
    old: &CounterStrafingSettings,
    new: &CounterStrafingSettings,
) -> bool {
    old.hud_anchor != new.hud_anchor
        || old.hud_x != new.hud_x
        || old.hud_y != new.hud_y
        || old.hud_width != new.hud_width
        || old.hud_height != new.hud_height
}

fn assessment_hud_bounds_layout_changed(
    old: &CounterStrafingSettings,
    new: &CounterStrafingSettings,
) -> bool {
    old.assessment_hud_anchor != new.assessment_hud_anchor
        || old.assessment_hud_x != new.assessment_hud_x
        || old.assessment_hud_y != new.assessment_hud_y
        || old.assessment_hud_width != new.assessment_hud_width
        || old.assessment_hud_height != new.assessment_hud_height
}

fn capture_shooting_hud_bounds_from_window_if_missing(
    window: &tauri::WebviewWindow,
    settings: &mut CounterStrafingSettings,
) {
    if shooting_hud_bounds_complete(settings) {
        return;
    }
    let (Ok(position), Ok(size)) = (window.outer_position(), window.inner_size()) else {
        return;
    };
    settings.hud_x = Some(position.x);
    settings.hud_y = Some(position.y);
    settings.hud_width = Some(clamp_hud_width(size.width as f64));
    settings.hud_height = Some(clamp_hud_height(size.height as f64));
}

fn capture_assessment_hud_bounds_from_window_if_missing(
    window: &tauri::WebviewWindow,
    settings: &mut CounterStrafingSettings,
) {
    if assessment_hud_bounds_complete(settings) {
        return;
    }
    let (Ok(position), Ok(size)) = (window.outer_position(), window.inner_size()) else {
        return;
    };
    settings.assessment_hud_x = Some(position.x);
    settings.assessment_hud_y = Some(position.y);
    settings.assessment_hud_width = Some(clamp_hud_width(size.width as f64));
    settings.assessment_hud_height = Some(clamp_hud_height(size.height as f64));
}

const MIN_RECV_TIMEOUT: Duration = Duration::from_millis(1);
const MAX_RECV_TIMEOUT: Duration = Duration::from_millis(50);
const COLLECTOR_STOP_JOIN_TIMEOUT: Duration = Duration::from_millis(400);
const PENDING_COLLECTOR_STOP_TIMEOUT: Duration = Duration::from_secs(1);
const INNER_LOCK_WAIT: Duration = Duration::from_millis(500);
const INNER_LOCK_SLICE: Duration = Duration::from_millis(10);
const COLLECTOR_LIFECYCLE_WAIT: Duration = Duration::from_millis(800);
const ANALYSIS_LOCK_WAIT: Duration = Duration::from_millis(400);
const STOP_SLOW_LOG: Duration = Duration::from_millis(50);

pub struct CounterStrafingRuntime {
    inner: Mutex<RuntimeInner>,
    collector_lifecycle: Mutex<()>,
    pending_collector_stop: Mutex<Option<JoinHandle<()>>>,
    ipc_connection: ipc_server::IpcConnectionTracker,
    gsi_supervisor: GsiSupervisor,
    hud_layout_service: HudLayoutService,
    filter_persist_generation: Arc<AtomicU64>,
    suppress_bounds_persist: Arc<AtomicBool>,
    last_geometry_emit: Mutex<HashMap<String, Instant>>,
    bounds_persist_generation: Mutex<HashMap<String, u64>>,
    last_gamebar_ipc_snapshot: Mutex<GameBarIpcSnapshot>,
}

impl Default for CounterStrafingRuntime {
    fn default() -> Self {
        let gsi_supervisor = GsiSupervisor::default();
        let hud_layout_service = HudLayoutService::default();
        let inner = RuntimeInner {
            gsi: gsi_supervisor.reader(),
            hud_layout: HudLayoutDocumentV3::default(),
            ..RuntimeInner::default()
        };
        Self {
            inner: Mutex::new(inner),
            collector_lifecycle: Mutex::new(()),
            pending_collector_stop: Mutex::new(None),
            ipc_connection: ipc_server::IpcConnectionTracker::default(),
            gsi_supervisor,
            hud_layout_service,
            filter_persist_generation: Arc::new(AtomicU64::new(0)),
            suppress_bounds_persist: Arc::new(AtomicBool::new(false)),
            last_geometry_emit: Mutex::new(HashMap::new()),
            bounds_persist_generation: Mutex::new(HashMap::new()),
            last_gamebar_ipc_snapshot: Mutex::new(GameBarIpcSnapshot::default()),
        }
    }
}

#[derive(Default)]
struct RuntimeInner {
    locale: String,
    counter_strafing_listening: bool,
    recoil_trace_listening: bool,
    air_strafe_sync_listening: bool,
    hud_visible: bool,
    assessment_hud_visible: bool,
    settings: CounterStrafingSettings,
    engine: Option<CounterStrafingEngine>,
    moving_crosshair: MovementCrosshairEstimator,
    last_moving_crosshair_snapshot: Option<MovingCrosshairSnapshot>,
    assessment_engine: Option<CounterStrafingAssessmentEngine>,
    input_analysis: Option<SharedInputAnalysis>,
    collector_control: Option<Arc<CollectorControl>>,
    retained_snapshot: Option<CounterStrafingSnapshot>,
    retained_assessment_snapshot: Option<CounterStrafingAssessmentSnapshot>,
    input: Option<InputListener>,
    consumer: Option<JoinHandle<()>>,
    stop_flag: Option<Arc<AtomicBool>>,
    last_snapshot_emit: Option<Instant>,
    last_assessment_snapshot_emit: Option<Instant>,
    capturing_binding: Option<BindingRole>,
    binding_capture_started_at: f64,
    ipc_server: Option<ipc_server::IpcSupervisor>,
    snapshot_signal: Option<ipc_server::SnapshotSignal>,
    ipc_stream_queue: ipc_server::IpcStreamQueue,
    gsi: GsiInputReader,
    context_mode: SampleContextMode,
    context_generation: u64,
    widget_runtime: WidgetRuntimeSnapshot,
    input_diagnostics: RawInputDiagnostics,
    hud_layout: HudLayoutDocumentV3,
    pending_gamebar_size_request: Option<GameBarLayoutSizeRequest>,
    last_recoil_live_emit: Option<Instant>,
    last_air_sync_live_emit: Option<Instant>,
    last_recoil_revision: u64,
    last_air_sync_revision: u64,
    last_recoil_record_timestamp: u64,
    last_air_sync_record_timestamp: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RuntimeModule {
    CounterStrafing,
    RecoilTrace,
    AirStrafeSync,
}

struct StopModuleOutcome {
    snapshot: CounterStrafingSnapshot,
    assessment: CounterStrafingAssessmentSnapshot,
    recoil: RecoilTraceSnapshot,
    air: AirStrafeSyncSnapshot,
}

fn log_stop_stage(stage: &str, started: Instant) {
    let elapsed = started.elapsed();
    if elapsed >= STOP_SLOW_LOG {
        eprintln!(
            "[raw-input-hub] stop {stage} took {}ms",
            elapsed.as_millis()
        );
    }
}

fn apply_analysis_module_listening(
    analysis: Option<&SharedInputAnalysis>,
    module: RuntimeModule,
    listening: bool,
) {
    let Some(analysis) = analysis else {
        return;
    };
    match module {
        RuntimeModule::CounterStrafing => {}
        RuntimeModule::RecoilTrace => analysis.set_recoil_enabled(listening),
        RuntimeModule::AirStrafeSync => analysis.set_air_sync_enabled(listening),
    }
}

fn try_apply_analysis_module_listening(
    analysis: Option<&SharedInputAnalysis>,
    module: RuntimeModule,
    listening: bool,
    timeout: Duration,
) -> Result<(), String> {
    let Some(analysis) = analysis else {
        return Ok(());
    };
    match module {
        RuntimeModule::CounterStrafing => Ok(()),
        RuntimeModule::RecoilTrace => analysis.try_set_recoil_enabled(listening, timeout),
        RuntimeModule::AirStrafeSync => analysis.try_set_air_sync_enabled(listening, timeout),
    }
}

fn runtime_module_listening(inner: &RuntimeInner, module: RuntimeModule) -> bool {
    match module {
        RuntimeModule::CounterStrafing => inner.counter_strafing_listening,
        RuntimeModule::RecoilTrace => inner.recoil_trace_listening,
        RuntimeModule::AirStrafeSync => inner.air_strafe_sync_listening,
    }
}

fn any_runtime_module_listening(inner: &RuntimeInner) -> bool {
    inner.counter_strafing_listening
        || inner.recoil_trace_listening
        || inner.air_strafe_sync_listening
}

fn has_shared_analysis_collector(inner: &RuntimeInner) -> bool {
    inner.collector_control.is_some()
}

fn retain_input_diagnostics(inner: &mut RuntimeInner) {
    if let Some(input) = inner.input.as_ref() {
        inner.input_diagnostics = input.diagnostics().snapshot();
    }
}

fn set_runtime_module_listening(inner: &mut RuntimeInner, module: RuntimeModule, listening: bool) {
    match module {
        RuntimeModule::CounterStrafing => inner.counter_strafing_listening = listening,
        RuntimeModule::RecoilTrace => inner.recoil_trace_listening = listening,
        RuntimeModule::AirStrafeSync => inner.air_strafe_sync_listening = listening,
    }
    if let Some(control) = inner.collector_control.as_ref() {
        match module {
            RuntimeModule::CounterStrafing => control
                .counter_strafing_enabled
                .store(listening, Ordering::Release),
            RuntimeModule::RecoilTrace => {
                control.recoil_enabled.store(listening, Ordering::Release)
            }
            RuntimeModule::AirStrafeSync => {
                control.air_sync_enabled.store(listening, Ordering::Release)
            }
        }
    }
    if let Some(input) = inner.input.as_ref() {
        input.set_mouse_move_enabled(
            inner.recoil_trace_listening || inner.air_strafe_sync_listening,
        );
    }
}

fn runtime_module_hud_visibility(
    inner: &mut RuntimeInner,
    module: RuntimeModule,
    show_hud: bool,
) -> (bool, bool, bool, bool) {
    let mut visibility = (false, false, false, false);
    match module {
        RuntimeModule::CounterStrafing => {
            inner.hud_visible =
                show_hud && desktop_layout_visible(&inner.hud_layout, "shooting-error");
            inner.assessment_hud_visible = show_hud
                && desktop_layout_visible(&inner.hud_layout, "counter-strafing-assessment");
            visibility.0 = inner.hud_visible;
            visibility.1 = inner.assessment_hud_visible;
        }
        RuntimeModule::RecoilTrace => {
            visibility.2 = show_hud && desktop_layout_visible(&inner.hud_layout, "recoil-trace");
        }
        RuntimeModule::AirStrafeSync => {
            visibility.3 = show_hud && desktop_layout_visible(&inner.hud_layout, "air-strafe-sync");
        }
    }
    visibility
}

impl CounterStrafingRuntime {
    fn lock_inner(&self) -> Option<MutexGuard<'_, RuntimeInner>> {
        let deadline = Instant::now() + INNER_LOCK_WAIT;
        loop {
            match self.inner.try_lock() {
                Ok(guard) => return Some(guard),
                Err(TryLockError::Poisoned(poisoned)) => return Some(poisoned.into_inner()),
                Err(TryLockError::WouldBlock) => {
                    if Instant::now() >= deadline {
                        return None;
                    }
                    thread::sleep(INNER_LOCK_SLICE);
                }
            }
        }
    }

    fn cache_gamebar_ipc_snapshot(&self, snapshot: &GameBarIpcSnapshot) {
        if let Ok(mut cache) = self.last_gamebar_ipc_snapshot.lock() {
            *cache = snapshot.clone();
        }
    }

    pub fn initialize(&self, app: &AppHandle) {
        let mut settings = load_counter_strafing_settings().unwrap_or_default();
        let hud_layout = self.hud_layout_service.initialize(&settings.hud_layout);
        let game_bar_widget = settings.game_bar_widget;
        sync_legacy_layout_cache(&hud_layout, &mut settings.hud_layout, game_bar_widget);
        {
            let mut inner = self.inner.lock().unwrap();
            inner.settings = settings.clone();
            inner.hud_layout = hud_layout;
        }
        self.gsi_supervisor
            .set_enabled(app, settings.gsi_enhancement_enabled);
    }

    pub fn set_locale(&self, app: &AppHandle, locale: &str) {
        let locale = if locale.eq_ignore_ascii_case("en-US") {
            "en-US"
        } else {
            "zh-CN"
        };
        let (snapshot, assessment, signal) = {
            let mut inner = self.inner.lock().unwrap();
            inner.locale = locale.to_string();
            (
                build_snapshot(&inner),
                build_assessment_snapshot(&inner),
                inner.snapshot_signal.clone(),
            )
        };
        let _ = app.emit("counter-strafing-status", snapshot);
        let _ = app.emit("counter-strafing-assessment-snapshot", assessment);
        let _ = app.emit("app-locale-changed", locale);
        if let Some(signal) = signal {
            signal.bump();
        }
    }

    pub fn assessment_snapshot(&self) -> CounterStrafingAssessmentSnapshot {
        let inner = self.inner.lock().unwrap();
        build_assessment_snapshot(&inner)
    }

    pub fn gamebar_ipc_snapshot(&self) -> GameBarIpcSnapshot {
        let inner = match self.inner.try_lock() {
            Ok(inner) => inner,
            Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
            Err(TryLockError::WouldBlock) => {
                return self
                    .last_gamebar_ipc_snapshot
                    .lock()
                    .map(|cache| cache.clone())
                    .unwrap_or_else(|poisoned| poisoned.into_inner().clone());
            }
        };
        let payload = copy_gamebar_runtime_payload(&inner);
        drop(inner);
        let snapshot = assemble_gamebar_ipc_snapshot(payload);
        self.cache_gamebar_ipc_snapshot(&snapshot);
        snapshot
    }

    pub fn snapshot(&self) -> CounterStrafingSnapshot {
        let inner = self.inner.lock().unwrap();
        build_snapshot(&inner)
    }

    pub fn recoil_snapshot(&self) -> RecoilTraceSnapshot {
        let (analysis, decor) = {
            let inner = self.inner.lock().unwrap();
            (inner.input_analysis.clone(), recoil_hud_decor(&inner))
        };
        let mut snapshot = analysis
            .as_ref()
            .map(SharedInputAnalysis::recoil_snapshot)
            .unwrap_or_default();
        apply_recoil_hud_decor(&mut snapshot, &decor);
        snapshot
    }

    pub fn air_sync_snapshot(&self) -> AirStrafeSyncSnapshot {
        let (analysis, decor) = {
            let inner = self.inner.lock().unwrap();
            (inner.input_analysis.clone(), air_sync_hud_decor(&inner))
        };
        let mut snapshot = analysis
            .as_ref()
            .map(|analysis| analysis.air_sync_snapshot(win_input::qpc_secs()))
            .unwrap_or_default();
        apply_air_sync_hud_decor(&mut snapshot, &decor);
        snapshot
    }

    pub fn gamebar_widget_connection_status(&self) -> ipc_server::GameBarWidgetConnectionStatus {
        self.ipc_connection.snapshot()
    }

    pub fn start(&self, app: AppHandle, show_hud: bool) -> Result<CounterStrafingSnapshot, String> {
        self.start_module(app, RuntimeModule::CounterStrafing, show_hud)
    }

    pub fn start_recoil_trace(
        &self,
        app: AppHandle,
        show_hud: bool,
    ) -> Result<RecoilTraceSnapshot, String> {
        self.start_module(app, RuntimeModule::RecoilTrace, show_hud)?;
        Ok(self.recoil_snapshot())
    }

    pub fn start_air_strafe_sync(
        &self,
        app: AppHandle,
        show_hud: bool,
    ) -> Result<AirStrafeSyncSnapshot, String> {
        self.start_module(app, RuntimeModule::AirStrafeSync, show_hud)?;
        Ok(self.air_sync_snapshot())
    }

    fn wait_pending_collector_stop(&self) {
        let handle = self.pending_collector_stop.lock().unwrap().take();
        if let Some(handle) = handle {
            let _ = join_with_timeout(handle, PENDING_COLLECTOR_STOP_TIMEOUT);
        }
    }

    fn spawn_collector_teardown(
        &self,
        input: Option<InputListener>,
        consumer: Option<JoinHandle<()>>,
        ipc: Option<ipc_server::IpcSupervisor>,
    ) {
        self.wait_pending_collector_stop();
        if input.is_none() && consumer.is_none() && ipc.is_none() {
            return;
        }
        let handle = thread::Builder::new()
            .name("collector-teardown".into())
            .spawn(move || teardown_collector_resources(input, consumer, ipc))
            .ok();
        *self.pending_collector_stop.lock().unwrap() = handle;
    }

    fn start_module(
        &self,
        app: AppHandle,
        module: RuntimeModule,
        show_hud: bool,
    ) -> Result<CounterStrafingSnapshot, String> {
        let start_began = Instant::now();
        let _collector_lifecycle = lock_with_timeout(
            &self.collector_lifecycle,
            COLLECTOR_LIFECYCLE_WAIT,
            INNER_LOCK_SLICE,
        )
        .ok_or_else(|| "启动确认超时：采集生命周期锁".to_string())?;
        self.wait_pending_collector_stop();
        let stale_resources = {
            let mut inner = self.inner.lock().unwrap();
            if has_shared_analysis_collector(&inner) {
                set_runtime_module_listening(&mut inner, module, true);
                let visibility = runtime_module_hud_visibility(&mut inner, module, show_hud);
                let snapshot = build_snapshot(&inner);
                let assessment = build_assessment_snapshot(&inner);
                let signal = inner.snapshot_signal.clone();
                let analysis = inner.input_analysis.clone();
                drop(inner);
                apply_analysis_module_listening(analysis.as_ref(), module, true);
                self.ensure_gamebar_ipc(&app);
                schedule_runtime_module_hud_show(&app, visibility);
                match module {
                    RuntimeModule::CounterStrafing => {
                        let _ = app.emit("counter-strafing-status", snapshot.clone());
                        let _ = app.emit("counter-strafing-assessment-snapshot", assessment);
                    }
                    RuntimeModule::RecoilTrace => {
                        let _ = app.emit("recoil-trace-status", self.recoil_snapshot());
                    }
                    RuntimeModule::AirStrafeSync => {
                        let _ = app.emit("air-strafe-sync-status", self.air_sync_snapshot());
                    }
                }
                if let Some(signal) = signal {
                    signal.bump();
                }
                let _ = start_began;
                return Ok(snapshot);
            }
            if let Some(flag) = inner.stop_flag.as_ref() {
                flag.store(true, Ordering::SeqCst);
            }
            inner.capturing_binding = None;
            inner.stop_flag = None;
            inner.collector_control = None;
            retain_input_diagnostics(&mut inner);
            (inner.consumer.take(), inner.input.take())
        };
        let (consumer, input) = stale_resources;
        self.spawn_collector_teardown(input, consumer, None);
        self.wait_pending_collector_stop();

        let settings = load_counter_strafing_settings()?;
        let gsi_began = Instant::now();
        if settings.gsi_enhancement_enabled {
            let status = self.gsi_supervisor.reader().status();
            if should_configure_gsi_on_recording_start(&settings, &status) {
                self.gsi_supervisor.install_async(&app, None);
            }
        }
        let gsi_ready_after = gsi_began.elapsed();
        let stop_flag = Arc::new(AtomicBool::new(false));
        let input_began = Instant::now();
        let input = InputListener::start()?;
        let input_ready_after = input_began.elapsed();
        let rx = input.receiver().clone();
        let dropped_counter = input.dropped_counter();
        let app_handle = app.clone();
        let (consumer_start_tx, consumer_start_rx) = crossbeam_channel::bounded::<()>(1);
        let (visibility, control, snapshot_signal, ipc_stream_queue) = {
            let mut inner = self.inner.lock().unwrap();
            inner.settings = settings.clone();
            if let Some(engine) = inner.engine.as_mut() {
                engine.update_settings(settings.clone());
            } else {
                inner.engine = Some(CounterStrafingEngine::new(settings.clone()));
            }
            if let Some(engine) = inner.assessment_engine.as_mut() {
                engine.update_settings(settings.clone());
            } else {
                inner.assessment_engine =
                    Some(CounterStrafingAssessmentEngine::new(settings.clone()));
            }
            if let Some(analysis) = inner.input_analysis.as_ref() {
                analysis.update_settings(&settings);
            } else {
                inner.input_analysis = Some(SharedInputAnalysis::new(&settings));
            }
            inner.input = Some(input);
            set_runtime_module_listening(&mut inner, module, true);
            let control = Arc::new(CollectorControl::new(
                inner.counter_strafing_listening,
                settings.moving_crosshair_enabled,
                inner.recoil_trace_listening,
                inner.air_strafe_sync_listening,
                inner.input_analysis.as_ref().unwrap().clone(),
                inner.gsi.clone(),
            ));
            inner.collector_control = Some(control.clone());
            let visibility = runtime_module_hud_visibility(&mut inner, module, show_hud);
            inner.retained_snapshot = None;
            inner.retained_assessment_snapshot = None;
            inner.stop_flag = Some(stop_flag.clone());
            let snapshot_signal = inner
                .snapshot_signal
                .get_or_insert_with(ipc_server::SnapshotSignal::new)
                .clone();
            inner.last_snapshot_emit = Some(Instant::now());
            inner.last_assessment_snapshot_emit = Some(Instant::now());
            (
                visibility,
                control,
                snapshot_signal,
                inner.ipc_stream_queue.clone(),
            )
        };

        control
            .analysis
            .set_recoil_enabled(control.recoil_enabled.load(Ordering::Acquire));
        control
            .analysis
            .set_air_sync_enabled(control.air_sync_enabled.load(Ordering::Acquire));

        let shared = Arc::new(Mutex::new(ConsumerShared {
            stop_flag: stop_flag.clone(),
            snapshot_signal: Some(snapshot_signal),
            ipc_stream_queue,
            last_stats_emit: None,
            dropped_counter,
            control: Some(control),
        }));

        // Commit the collector state before high-rate input can contend for the runtime lock.
        let consumer_shared = Arc::clone(&shared);
        let consumer = match thread::Builder::new()
            .name("raw-input-hub-consumer".into())
            .spawn(move || {
                if consumer_start_rx.recv().is_ok() {
                    consumer_loop(app_handle, rx, consumer_shared);
                }
            }) {
            Ok(consumer) => consumer,
            Err(error) => {
                stop_flag.store(true, Ordering::SeqCst);
                let (input, analysis) = {
                    let mut inner = self.inner.lock().unwrap();
                    set_runtime_module_listening(&mut inner, module, false);
                    inner.stop_flag = None;
                    if inner.ipc_server.is_none() {
                        inner.snapshot_signal = None;
                    }
                    inner.collector_control = None;
                    retain_input_diagnostics(&mut inner);
                    (inner.input.take(), inner.input_analysis.clone())
                };
                apply_analysis_module_listening(analysis.as_ref(), module, false);
                if let Some(mut input) = input {
                    input.stop();
                }
                return Err(format!("启动输入消费线程失败: {error}"));
            }
        };
        self.inner.lock().unwrap().consumer = Some(consumer);

        let ipc_began = Instant::now();
        self.ensure_gamebar_ipc(&app);
        let ipc_ready_after = ipc_began.elapsed();
        let (snapshot, assessment, signal) = {
            let inner = self.inner.lock().unwrap();
            (
                build_snapshot(&inner),
                build_assessment_snapshot(&inner),
                inner.snapshot_signal.clone(),
            )
        };

        // The collector state, IPC handle and initial snapshots are now fully committed. Only
        // now let high-rate Raw Input processing contend for RuntimeInner.
        let _ = consumer_start_tx.send(());

        schedule_runtime_module_hud_show(&app, visibility);
        match module {
            RuntimeModule::CounterStrafing => {
                let _ = app.emit("counter-strafing-status", snapshot.clone());
                let _ = app.emit("counter-strafing-assessment-snapshot", assessment);
            }
            RuntimeModule::RecoilTrace => {
                let _ = app.emit("recoil-trace-status", self.recoil_snapshot());
            }
            RuntimeModule::AirStrafeSync => {
                let _ = app.emit("air-strafe-sync-status", self.air_sync_snapshot());
            }
        }
        if let Some(signal) = signal {
            signal.bump();
        }
        eprintln!(
            "[raw-input-hub] started {module:?} in {:?} (gsi {:?}, input {:?}, ipc {:?})",
            start_began.elapsed(),
            gsi_ready_after,
            input_ready_after,
            ipc_ready_after
        );
        Ok(snapshot)
    }

    pub fn request_shutdown(&self, app: &AppHandle) {
        let _collector_lifecycle = self.collector_lifecycle.lock().unwrap();
        let (stop_flag, signal) = {
            let inner = self.inner.lock().unwrap();
            (inner.stop_flag.clone(), inner.snapshot_signal.clone())
        };
        if let Some(flag) = stop_flag {
            flag.store(true, Ordering::SeqCst);
        }
        if let Some(signal) = signal {
            signal.bump();
        }

        if let Some(window) = app.get_webview_window(HUD_WINDOW_LABEL) {
            let _ = window.destroy();
        }
        if let Some(window) = app.get_webview_window(ASSESSMENT_HUD_WINDOW_LABEL) {
            let _ = window.destroy();
        }
        for label in [RECOIL_HUD_WINDOW_LABEL, AIR_SYNC_HUD_WINDOW_LABEL] {
            if let Some(window) = app.get_webview_window(label) {
                let _ = window.destroy();
            }
        }
        let (consumer, input, ipc) = {
            let mut inner = self.inner.lock().unwrap();
            inner.hud_visible = false;
            inner.assessment_hud_visible = false;
            inner.counter_strafing_listening = false;
            inner.recoil_trace_listening = false;
            inner.air_strafe_sync_listening = false;
            inner.capturing_binding = None;
            inner.engine = None;
            inner.assessment_engine = None;
            inner.input_analysis = None;
            inner.collector_control = None;
            inner.retained_snapshot = None;
            inner.retained_assessment_snapshot = None;
            inner.stop_flag = None;
            inner.last_snapshot_emit = None;
            inner.last_assessment_snapshot_emit = None;
            retain_input_diagnostics(&mut inner);
            (
                inner.consumer.take(),
                inner.input.take(),
                inner.ipc_server.take(),
            )
        };

        self.gsi_supervisor.shutdown();

        self.spawn_collector_teardown(input, consumer, ipc);
        self.wait_pending_collector_stop();
    }

    pub fn stop(&self, app: &AppHandle) -> Result<CounterStrafingSnapshot, String> {
        Ok(self
            .stop_module(app, RuntimeModule::CounterStrafing)?
            .snapshot)
    }

    pub fn stop_recoil_trace(&self, app: &AppHandle) -> Result<RecoilTraceSnapshot, String> {
        Ok(self.stop_module(app, RuntimeModule::RecoilTrace)?.recoil)
    }

    pub fn stop_air_strafe_sync(&self, app: &AppHandle) -> Result<AirStrafeSyncSnapshot, String> {
        Ok(self.stop_module(app, RuntimeModule::AirStrafeSync)?.air)
    }

    fn stop_module(
        &self,
        app: &AppHandle,
        module: RuntimeModule,
    ) -> Result<StopModuleOutcome, String> {
        let stop_began = Instant::now();
        let lifecycle_began = Instant::now();
        let (
            already_stopped,
            should_stop,
            consumer,
            input,
            signal,
            analysis,
            snapshot,
            assessment,
            recoil_decor,
            air_decor,
        ) = {
            let _collector_lifecycle = lock_with_timeout(
                &self.collector_lifecycle,
                COLLECTOR_LIFECYCLE_WAIT,
                INNER_LOCK_SLICE,
            )
            .ok_or_else(|| "停止确认超时：采集生命周期锁".to_string())?;
            log_stop_stage("lifecycle", lifecycle_began);

            let inner_began = Instant::now();
            let mut inner = self
                .lock_inner()
                .ok_or_else(|| "停止确认超时：运行时锁".to_string())?;
            log_stop_stage("runtime", inner_began);

            let already_stopped = !runtime_module_listening(&inner, module);
            if !already_stopped {
                set_runtime_module_listening(&mut inner, module, false);
                if module == RuntimeModule::CounterStrafing {
                    inner.hud_visible = false;
                    inner.assessment_hud_visible = false;
                    reset_input_context(&mut inner, win_input::qpc_secs());
                }
            }
            let should_stop = !already_stopped && !any_runtime_module_listening(&inner);
            if should_stop {
                if let Some(flag) = inner.stop_flag.as_ref() {
                    flag.store(true, Ordering::SeqCst);
                }
                retain_input_diagnostics(&mut inner);
                inner.capturing_binding = None;
                inner.stop_flag = None;
                inner.collector_control = None;
                inner.last_snapshot_emit = None;
                inner.last_assessment_snapshot_emit = None;
            }
            let consumer = if should_stop {
                inner.consumer.take()
            } else {
                None
            };
            let input = if should_stop {
                inner.input.take()
            } else {
                None
            };
            let signal = inner.snapshot_signal.clone();
            let analysis = inner.input_analysis.clone();
            let snapshot = build_snapshot(&inner);
            let assessment = build_assessment_snapshot(&inner);
            let recoil_decor = recoil_hud_decor(&inner);
            let air_decor = air_sync_hud_decor(&inner);
            (
                already_stopped,
                should_stop,
                consumer,
                input,
                signal,
                analysis,
                snapshot,
                assessment,
                recoil_decor,
                air_decor,
            )
        };

        if !already_stopped {
            let analysis_began = Instant::now();
            let _ = try_apply_analysis_module_listening(
                analysis.as_ref(),
                module,
                false,
                ANALYSIS_LOCK_WAIT,
            );
            log_stop_stage("analyzer", analysis_began);
        }

        if should_stop {
            self.spawn_collector_teardown(input, consumer, None);
        }
        if let Some(signal) = signal {
            signal.bump();
        }

        let mut recoil = analysis
            .as_ref()
            .map(SharedInputAnalysis::recoil_snapshot)
            .unwrap_or_default();
        apply_recoil_hud_decor(&mut recoil, &recoil_decor);
        let mut air = analysis
            .as_ref()
            .map(|analysis| analysis.air_sync_snapshot(win_input::qpc_secs()))
            .unwrap_or_default();
        apply_air_sync_hud_decor(&mut air, &air_decor);
        let outcome = StopModuleOutcome {
            snapshot,
            assessment,
            recoil,
            air,
        };

        let hud_began = Instant::now();
        hide_runtime_module_hud(app, module);
        log_stop_stage("hud", hud_began);
        match module {
            RuntimeModule::CounterStrafing => {
                let _ = app.emit("counter-strafing-status", outcome.snapshot.clone());
                let _ = app.emit(
                    "counter-strafing-assessment-snapshot",
                    outcome.assessment.clone(),
                );
            }
            RuntimeModule::RecoilTrace => {
                let _ = app.emit("recoil-trace-status", outcome.recoil.clone());
            }
            RuntimeModule::AirStrafeSync => {
                let _ = app.emit("air-strafe-sync-status", outcome.air.clone());
            }
        }
        log_stop_stage("total", stop_began);
        Ok(outcome)
    }

    pub fn clear_assessment_records(&self, app: &AppHandle) -> CounterStrafingAssessmentSnapshot {
        let mut inner = self.inner.lock().unwrap();
        if let Some(engine) = inner.assessment_engine.as_mut() {
            engine.clear_records();
        }
        inner.retained_assessment_snapshot = None;
        let snap = build_assessment_snapshot(&inner);
        drop(inner);
        let _ = app.emit("counter-strafing-assessment-snapshot", snap.clone());
        snap
    }

    pub fn clear_records(&self, app: &AppHandle) -> CounterStrafingSnapshot {
        let mut inner = self.inner.lock().unwrap();
        if let Some(engine) = inner.engine.as_mut() {
            engine.clear_records();
        }
        inner.retained_snapshot = None;
        inner.gsi.clear_ignored();
        let snap = build_snapshot(&inner);
        drop(inner);
        let _ = app.emit("counter-strafing-snapshot", snap.clone());
        snap
    }

    pub fn clear_session_data(&self, app: &AppHandle) -> CounterStrafingSessionDataSnapshot {
        let mut inner = self.inner.lock().unwrap();
        clear_session_data_locked(&mut inner);
        let result = CounterStrafingSessionDataSnapshot {
            shooting: build_snapshot(&inner),
            assessment: build_assessment_snapshot(&inner),
        };
        drop(inner);

        let _ = app.emit("counter-strafing-snapshot", result.shooting.clone());
        let _ = app.emit(
            "counter-strafing-assessment-snapshot",
            result.assessment.clone(),
        );
        result
    }

    pub fn clear_recoil_trace(&self, app: &AppHandle) -> RecoilTraceSnapshot {
        let (analysis, signal) = {
            let inner = self.inner.lock().unwrap();
            (inner.input_analysis.clone(), inner.snapshot_signal.clone())
        };
        if let Some(analysis) = analysis.as_ref() {
            analysis.clear_recoil();
        }
        let snapshot = self.recoil_snapshot();
        let _ = app.emit("recoil-trace-status", snapshot.clone());
        if let Some(signal) = signal {
            signal.bump();
        }
        snapshot
    }

    pub fn clear_air_strafe_sync(&self, app: &AppHandle) -> AirStrafeSyncSnapshot {
        let (analysis, signal) = {
            let inner = self.inner.lock().unwrap();
            (inner.input_analysis.clone(), inner.snapshot_signal.clone())
        };
        if let Some(analysis) = analysis.as_ref() {
            analysis.clear_air_sync();
        }
        let snapshot = self.air_sync_snapshot();
        let _ = app.emit("air-strafe-sync-status", snapshot.clone());
        if let Some(signal) = signal {
            signal.bump();
        }
        snapshot
    }

    pub fn update_settings(
        &self,
        app: &AppHandle,
        mut settings: CounterStrafingSettings,
    ) -> Result<CounterStrafingSnapshot, String> {
        let game_bar_widget = settings.game_bar_widget;
        sync_legacy_layout_cache(
            &self.hud_layout_service.get(),
            &mut settings.hud_layout,
            game_bar_widget,
        );
        let previous_settings = {
            let inner = self.inner.lock().unwrap();
            preserve_hud_bounds(&mut settings, &inner.settings);
            preserve_assessment_hud_bounds(&mut settings, &inner.settings);
            inner.settings.clone()
        };
        normalize_gamebar_layout(&mut settings);
        if settings_differ_only_by_input_filter(&previous_settings, &settings) {
            return Ok(self.update_input_filter_fast(app, settings));
        }
        let mut active_hud_layout = self.hud_layout_service.get();
        if patch_desktop_layout_from_settings_flag_changes(
            &mut active_hud_layout,
            &previous_settings,
            &settings,
        ) {
            active_hud_layout = self.hud_layout_service.apply(active_hud_layout)?;
        }
        align_settings_desktop_flags_from_layout(&mut settings, &active_hud_layout);
        sync_legacy_layout_cache(
            &active_hud_layout,
            &mut settings.hud_layout,
            game_bar_widget,
        );
        sync_legacy_bounds_from_desktop_layout_changes(
            app,
            &active_hud_layout,
            &previous_settings,
            &mut settings,
        );
        if previous_settings.gsi_enhancement_enabled != settings.gsi_enhancement_enabled {
            self.gsi_supervisor
                .set_enabled(app, settings.gsi_enhancement_enabled);
            let mut inner = self.inner.lock().unwrap();
            inner.settings.gsi_enhancement_enabled = settings.gsi_enhancement_enabled;
            inner.context_mode = SampleContextMode::Basic;
            reset_input_context(&mut inner, win_input::qpc_secs());
            sync_input_analysis_context(&inner);
        }
        self.filter_persist_generation
            .fetch_add(1, Ordering::AcqRel);
        save_counter_strafing_settings(&settings)?;

        let shooting_bounds_changed =
            shooting_hud_bounds_layout_changed(&previous_settings, &settings);
        let assessment_bounds_changed =
            assessment_hud_bounds_layout_changed(&previous_settings, &settings);
        let shooting_lock_changed = previous_settings.hud_locked != settings.hud_locked;
        let assessment_lock_changed =
            previous_settings.assessment_hud_locked != settings.assessment_hud_locked;

        let (
            hud_visible,
            assessment_hud_visible,
            counter_listening,
            recoil_listening,
            air_sync_listening,
            snap,
            snapshot_signal,
        ) = {
            let mut inner = self.inner.lock().unwrap();
            inner.settings = settings.clone();
            inner.hud_layout = active_hud_layout.clone();
            if let Some(engine) = inner.engine.as_mut() {
                engine.update_settings(settings.clone());
            }
            if let Some(engine) = inner.assessment_engine.as_mut() {
                engine.update_settings(settings.clone());
            }
            if let Some(engine) = inner.input_analysis.as_ref() {
                engine.update_settings(&settings);
            }
            if let Some(control) = inner.collector_control.as_ref() {
                control
                    .moving_crosshair_enabled
                    .store(settings.moving_crosshair_enabled, Ordering::Release);
            }
            if !settings.moving_crosshair_enabled {
                inner.moving_crosshair.reset(win_input::qpc_secs());
                inner.last_moving_crosshair_snapshot = None;
            }
            inner.hud_visible = inner.counter_strafing_listening
                && desktop_layout_visible(&active_hud_layout, "shooting-error");
            inner.assessment_hud_visible = inner.counter_strafing_listening
                && desktop_layout_visible(&active_hud_layout, "counter-strafing-assessment");
            (
                inner.hud_visible,
                inner.assessment_hud_visible,
                inner.counter_strafing_listening,
                inner.recoil_trace_listening,
                inner.air_strafe_sync_listening,
                build_snapshot(&inner),
                inner.snapshot_signal.clone(),
            )
        };

        if let Some(signal) = snapshot_signal {
            signal.bump();
        }

        let mut captured_shooting_bounds = false;
        let mut captured_assessment_bounds = false;

        if let Some(window) = app.get_webview_window(ASSESSMENT_HUD_WINDOW_LABEL) {
            if assessment_hud_visible {
                if assessment_bounds_changed {
                    let had_bounds = assessment_hud_bounds_complete(&settings);
                    capture_assessment_hud_bounds_from_window_if_missing(&window, &mut settings);
                    captured_assessment_bounds =
                        !had_bounds && assessment_hud_bounds_complete(&settings);
                    sync_assessment_hud_window(&window, &settings);
                } else if assessment_lock_changed {
                    let _ = window.set_ignore_cursor_events(settings.assessment_hud_locked);
                }
            }
        }
        if let Some(window) = app.get_webview_window(HUD_WINDOW_LABEL) {
            if hud_visible {
                if shooting_bounds_changed {
                    let had_bounds = shooting_hud_bounds_complete(&settings);
                    capture_shooting_hud_bounds_from_window_if_missing(&window, &mut settings);
                    captured_shooting_bounds =
                        !had_bounds && shooting_hud_bounds_complete(&settings);
                    sync_hud_window(&window, &settings);
                } else if shooting_lock_changed {
                    let _ = window.set_ignore_cursor_events(settings.hud_locked);
                }
            }
        }

        apply_desktop_hud_presence(
            app,
            &active_hud_layout,
            &settings,
            "counter-strafing-assessment",
            counter_listening,
        );
        apply_desktop_hud_presence(
            app,
            &active_hud_layout,
            &settings,
            "shooting-error",
            counter_listening,
        );
        apply_desktop_hud_presence(
            app,
            &active_hud_layout,
            &settings,
            "recoil-trace",
            recoil_listening,
        );
        apply_desktop_hud_presence(
            app,
            &active_hud_layout,
            &settings,
            "air-strafe-sync",
            air_sync_listening,
        );

        if captured_shooting_bounds || captured_assessment_bounds {
            let mut inner = self.inner.lock().unwrap();
            if captured_shooting_bounds {
                inner.settings.hud_x = settings.hud_x;
                inner.settings.hud_y = settings.hud_y;
                inner.settings.hud_width = settings.hud_width;
                inner.settings.hud_height = settings.hud_height;
            }
            if captured_assessment_bounds {
                inner.settings.assessment_hud_x = settings.assessment_hud_x;
                inner.settings.assessment_hud_y = settings.assessment_hud_y;
                inner.settings.assessment_hud_width = settings.assessment_hud_width;
                inner.settings.assessment_hud_height = settings.assessment_hud_height;
            }
            let _ = save_counter_strafing_settings(&inner.settings);
        }

        let _ = app.emit("counter-strafing-snapshot", snap.clone());
        let _ = app.emit("recoil-trace-status", self.recoil_snapshot());
        let _ = app.emit("air-strafe-sync-status", self.air_sync_snapshot());
        Ok(snap)
    }

    fn update_input_filter_fast(
        &self,
        app: &AppHandle,
        settings: CounterStrafingSettings,
    ) -> CounterStrafingSnapshot {
        self.gsi_supervisor
            .set_enabled(app, settings.gsi_enhancement_enabled);
        let generation = self
            .filter_persist_generation
            .fetch_add(1, Ordering::AcqRel)
            .wrapping_add(1);
        let (snapshot, signal) = {
            let mut inner = self.inner.lock().unwrap();
            inner.settings = settings.clone();
            inner.context_mode = SampleContextMode::Basic;
            reset_input_context(&mut inner, win_input::qpc_secs());
            sync_input_analysis_context(&inner);
            (build_snapshot(&inner), inner.snapshot_signal.clone())
        };
        let current_generation = Arc::clone(&self.filter_persist_generation);
        if let Err(error) = thread::Builder::new()
            .name("input-filter-settings-writer".into())
            .spawn(move || {
                if let Err(error) = save_counter_strafing_settings_if_current(
                    &settings,
                    generation,
                    current_generation.as_ref(),
                ) {
                    eprintln!("[input-filter] failed to persist preference: {error}");
                }
            })
        {
            eprintln!("[input-filter] failed to start settings writer: {error}");
        }
        if let Some(signal) = signal {
            signal.bump();
        }
        let _ = app.emit("counter-strafing-snapshot", snapshot.clone());
        let _ = app.emit("recoil-trace-status", self.recoil_snapshot());
        let _ = app.emit("air-strafe-sync-status", self.air_sync_snapshot());
        snapshot
    }

    pub fn gsi_status(&self) -> GsiStatus {
        self.inner.lock().unwrap().gsi.status()
    }

    pub fn hud_layout(&self) -> HudLayoutDocumentV3 {
        self.hud_layout_service.get()
    }

    pub fn apply_hud_layout(
        &self,
        app: &AppHandle,
        draft: HudLayoutDocumentV3,
    ) -> Result<HudLayoutDocumentV3, String> {
        self.arm_bounds_persist_suppression();
        let document = self.hud_layout_service.apply(draft)?;
        self.commit_hud_layout(app, &document)?;
        Ok(document)
    }

    pub fn preview_desktop_hud_geometry(
        &self,
        app: &AppHandle,
        placement: DesktopHudPlacement,
    ) -> Result<(), String> {
        let Some(label) = desktop_hud_window_label(&placement.id) else {
            return Ok(());
        };
        let Some(window) = app.get_webview_window(label) else {
            return Ok(());
        };
        self.suppress_bounds_persist.store(true, Ordering::Release);
        apply_desktop_placement_to_window(&window, &placement);
        Ok(())
    }

    pub fn preview_gamebar_hud_layout(&self, app: &AppHandle, draft: HudLayoutDocumentV3) {
        self.ensure_gamebar_ipc(app);
        let draft = normalize_document(draft);
        let (layout, queue, signal) = {
            let mut inner = self.inner.lock().unwrap();
            let widget = inner.settings.game_bar_widget;
            sync_legacy_layout_cache(&draft, &mut inner.settings.hud_layout, widget);
            inner.hud_layout = draft;
            (
                build_gamebar_layout(&inner),
                inner.ipc_stream_queue.clone(),
                inner.snapshot_signal.clone(),
            )
        };
        flush_gamebar_layout(&queue, &layout);
        if let Some(signal) = signal {
            signal.bump();
        }
    }

    fn ensure_gamebar_ipc(&self, app: &AppHandle) {
        let (signal, queue) = {
            let mut inner = self.inner.lock().unwrap();
            if inner.ipc_server.is_some() {
                return;
            }
            let signal = inner
                .snapshot_signal
                .get_or_insert_with(ipc_server::SnapshotSignal::new)
                .clone();
            (signal, inner.ipc_stream_queue.clone())
        };
        let app_for_ipc = app.clone();
        let app_for_layout = app.clone();
        let signal_for_layout = signal.clone();
        let started = match ipc_server::IpcSupervisor::start(
            app_for_ipc.clone(),
            self.ipc_connection.clone(),
            Arc::new(move || {
                app_for_ipc
                    .state::<CounterStrafingRuntime>()
                    .gamebar_ipc_snapshot()
            }),
            signal.clone(),
            queue,
            Arc::new(move |command| {
                let should_bump = matches!(&command, ipc_server::WidgetIpcCommand::Layout(_));
                app_for_layout
                    .state::<CounterStrafingRuntime>()
                    .handle_widget_ipc_command(&app_for_layout, command)?;
                if should_bump {
                    signal_for_layout.bump();
                }
                Ok(())
            }),
        ) {
            Ok(server) => Some(server),
            Err(error) => {
                eprintln!("[raw-input-hub] {error}");
                None
            }
        };

        let extra = {
            let mut inner = self.inner.lock().unwrap();
            if inner.ipc_server.is_some() {
                started
            } else {
                inner.ipc_server = started;
                None
            }
        };
        // Never join IPC while holding RuntimeInner.
        if let Some(mut extra) = extra {
            thread::Builder::new()
                .name("stale-gamebar-ipc-stop".into())
                .spawn(move || extra.stop())
                .ok();
        }
    }

    pub fn notify_hud_window_geometry(&self, app: &AppHandle, label: &str) {
        let Some(module_id) = desktop_module_id_for_hud_label(label) else {
            return;
        };
        if self.suppress_bounds_persist.load(Ordering::Acquire) {
            return;
        }
        let Some(window) = app.get_webview_window(label) else {
            return;
        };
        let Ok(position) = window.outer_position() else {
            return;
        };
        let Ok(size) = window.inner_size() else {
            return;
        };
        let x = position.x;
        let y = position.y;
        let width = size.width as f64;
        let height = size.height as f64;
        let now = Instant::now();
        let should_emit = {
            let mut last = self.last_geometry_emit.lock().unwrap();
            let emit = last
                .get(module_id)
                .is_none_or(|previous| now.duration_since(*previous) >= HUD_GEOMETRY_EMIT_INTERVAL);
            if emit {
                last.insert(module_id.to_string(), now);
            }
            emit
        };
        if should_emit {
            let mut document = self.hud_layout_service.get();
            update_v3_desktop_module_from_bounds(
                app,
                &mut document,
                module_id,
                x,
                y,
                width,
                height,
            );
            if let Some(module) = document
                .desktop
                .modules
                .iter()
                .find(|module| module.id == module_id)
            {
                let _ = app.emit(
                    HUD_DESKTOP_GEOMETRY_EVENT,
                    HudDesktopGeometryEvent {
                        id: module.id.clone(),
                        monitor_id: module.monitor_id.clone(),
                        offset_x: module.offset_x,
                        offset_y: module.offset_y,
                        width: module.width,
                        height: module.height,
                    },
                );
            }
        }
        let generation = {
            let mut generations = self.bounds_persist_generation.lock().unwrap();
            let next = generations
                .get(module_id)
                .copied()
                .unwrap_or(0)
                .wrapping_add(1);
            generations.insert(module_id.to_string(), next);
            next
        };
        let app = app.clone();
        let module_id = module_id.to_string();
        let label = label.to_string();
        let _ = thread::Builder::new()
            .name("hud-bounds-persist".into())
            .spawn(move || {
                thread::sleep(HUD_BOUNDS_PERSIST_DEBOUNCE);
                let runtime = app.state::<CounterStrafingRuntime>();
                let current = runtime
                    .bounds_persist_generation
                    .lock()
                    .unwrap()
                    .get(&module_id)
                    .copied();
                if current != Some(generation) {
                    return;
                }
                if runtime.suppress_bounds_persist.load(Ordering::Acquire) {
                    return;
                }
                let Some(window) = app.get_webview_window(&label) else {
                    return;
                };
                let Ok(position) = window.outer_position() else {
                    return;
                };
                let Ok(size) = window.inner_size() else {
                    return;
                };
                let _ = persist_desktop_module_bounds(
                    &*runtime,
                    &app,
                    &module_id,
                    position.x,
                    position.y,
                    size.width as f64,
                    size.height as f64,
                );
            });
    }

    fn arm_bounds_persist_suppression(&self) {
        self.suppress_bounds_persist.store(true, Ordering::Release);
        let flag = Arc::clone(&self.suppress_bounds_persist);
        let _ = thread::Builder::new()
            .name("hud-bounds-unsuppress".into())
            .spawn(move || {
                thread::sleep(HUD_BOUNDS_SUPPRESS_HOLD);
                flag.store(false, Ordering::Release);
            });
    }

    pub fn reset_hud_layout(&self, app: &AppHandle) -> Result<HudLayoutDocumentV3, String> {
        self.arm_bounds_persist_suppression();
        let document = self.hud_layout_service.reset()?;
        self.commit_hud_layout(app, &document)?;
        Ok(document)
    }

    pub fn request_gamebar_layout_size(&self) -> GameBarLayoutSizeRequest {
        let (request, layout, queue, signal) = {
            let mut inner = self.inner.lock().unwrap();
            let request = GameBarLayoutSizeRequest {
                request_id: uuid::Uuid::new_v4().to_string(),
                width: inner.hud_layout.game_bar.design_width.clamp(360.0, 5120.0),
                height: inner.hud_layout.game_bar.design_height.clamp(236.0, 2160.0),
            };
            inner.pending_gamebar_size_request = Some(request.clone());
            (
                request,
                build_gamebar_layout(&inner),
                inner.ipc_stream_queue.clone(),
                inner.snapshot_signal.clone(),
            )
        };
        flush_gamebar_layout(&queue, &layout);
        if let Some(signal) = signal {
            signal.bump();
        }
        request
    }

    fn commit_hud_layout(
        &self,
        app: &AppHandle,
        document: &HudLayoutDocumentV3,
    ) -> Result<(), String> {
        let mut settings = {
            let inner = self.inner.lock().unwrap();
            inner.settings.clone()
        };
        let previous = settings.clone();
        let game_bar_widget = settings.game_bar_widget;
        sync_legacy_layout_cache(document, &mut settings.hud_layout, game_bar_widget);
        sync_legacy_bounds_from_desktop_layout_changes(app, document, &previous, &mut settings);
        align_settings_desktop_flags_from_layout(&mut settings, document);
        save_counter_strafing_settings(&settings)?;
        let (counter_listening, recoil_listening, air_listening) = {
            let inner = self.inner.lock().unwrap();
            (
                inner.counter_strafing_listening,
                inner.recoil_trace_listening,
                inner.air_strafe_sync_listening,
            )
        };
        let shooting_shown =
            counter_listening && desktop_layout_visible(document, "shooting-error");
        let assessment_shown =
            counter_listening && desktop_layout_visible(document, "counter-strafing-assessment");
        let snapshot_signal = {
            let mut inner = self.inner.lock().unwrap();
            inner.hud_layout = document.clone();
            inner.settings = settings.clone();
            inner.hud_visible = shooting_shown;
            inner.assessment_hud_visible = assessment_shown;
            (
                inner.snapshot_signal.clone(),
                inner.ipc_stream_queue.clone(),
                build_gamebar_layout(&inner),
            )
        };
        let (snapshot_signal, queue, layout) = snapshot_signal;
        flush_gamebar_layout(&queue, &layout);
        if let Some(signal) = snapshot_signal {
            signal.bump();
        }

        apply_desktop_hud_presence(
            app,
            document,
            &settings,
            "counter-strafing-assessment",
            counter_listening,
        );
        apply_desktop_hud_presence(
            app,
            document,
            &settings,
            "shooting-error",
            counter_listening,
        );
        apply_desktop_hud_presence(app, document, &settings, "recoil-trace", recoil_listening);
        apply_desktop_hud_presence(app, document, &settings, "air-strafe-sync", air_listening);
        let _ = app.emit("hud-layout-revision", document.clone());
        let _ = app.emit("counter-strafing-settings", settings);
        Ok(())
    }

    pub fn install_or_repair_gsi(
        &self,
        app: &AppHandle,
        cs2_path: Option<String>,
    ) -> Result<GsiStatus, String> {
        self.gsi_supervisor.install_or_repair(app, cs2_path)
    }

    pub fn remove_gsi_config(&self, app: &AppHandle) -> Result<GsiStatus, String> {
        self.gsi_supervisor.remove_config(app)
    }

    fn handle_widget_ipc_command(
        &self,
        app: &AppHandle,
        command: ipc_server::WidgetIpcCommand,
    ) -> Result<(), String> {
        match command {
            ipc_server::WidgetIpcCommand::Layout(patch) => {
                let mut settings = load_counter_strafing_settings()?;
                if let Some(ratio) = patch.gamebar_assessment_ratio {
                    settings.game_bar_widget.assessment_ratio =
                        clamp_gamebar_assessment_ratio(ratio);
                }
                if let Some(modules) = patch.modules {
                    let assessment = modules
                        .iter()
                        .find(|module| module.id == "counter-strafing-assessment");
                    let shooting = modules.iter().find(|module| module.id == "shooting-error");
                    settings.game_bar_widget.show_assessment_chart =
                        assessment.map(|module| module.visible).unwrap_or(true);
                    settings.game_bar_widget.show_shooting_chart =
                        shooting.map(|module| module.visible).unwrap_or(true);
                    settings.game_bar_widget.assessment_on_top = assessment
                        .zip(shooting)
                        .map(|(assessment, shooting)| assessment.z_index <= shooting.z_index)
                        .unwrap_or(true);
                    if patch.gamebar_assessment_ratio.is_none() {
                        let assessment_height =
                            assessment.map(|module| module.height).unwrap_or(0.0);
                        let shooting_height = shooting.map(|module| module.height).unwrap_or(0.0);
                        if assessment_height + shooting_height > f64::EPSILON {
                            settings.game_bar_widget.assessment_ratio =
                                clamp_gamebar_assessment_ratio(
                                    assessment_height / (assessment_height + shooting_height),
                                );
                        }
                    }
                }
                normalize_gamebar_layout(&mut settings);
                let game_bar_widget = settings.game_bar_widget;
                sync_legacy_layout_cache(
                    &self.hud_layout_service.get(),
                    &mut settings.hud_layout,
                    game_bar_widget,
                );
                save_counter_strafing_settings(&settings)?;
                self.inner.lock().unwrap().settings = settings;
                Ok(())
            }
            ipc_server::WidgetIpcCommand::Runtime(mut runtime) => {
                runtime.width = runtime.width.clamp(0.0, 5120.0);
                runtime.height = runtime.height.clamp(0.0, 2160.0);
                runtime.dpi_scale = runtime.dpi_scale.clamp(0.5, 4.0);
                let mut inner = self.inner.lock().unwrap();
                if inner
                    .pending_gamebar_size_request
                    .as_ref()
                    .is_some_and(|request| {
                        runtime.resize_request_id.as_deref() == Some(request.request_id.as_str())
                    })
                {
                    inner.pending_gamebar_size_request = None;
                }
                inner.widget_runtime = runtime.clone();
                drop(inner);
                let _ = app.emit("gamebar-widget-runtime", runtime);
                Ok(())
            }
        }
    }

    pub fn widget_runtime_snapshot(&self) -> WidgetRuntimeSnapshot {
        self.inner.lock().unwrap().widget_runtime.clone()
    }

    pub fn start_binding_capture(
        &self,
        app: &AppHandle,
        role: BindingRole,
    ) -> Result<CounterStrafingSnapshot, String> {
        let _collector_lifecycle = self.collector_lifecycle.lock().unwrap();
        let mut inner = self.inner.lock().unwrap();
        inner.capturing_binding = Some(role);
        inner.binding_capture_started_at = win_input::qpc_secs();

        if inner.input.is_some() {
            if let Some(control) = inner.collector_control.as_ref() {
                control
                    .binding_capture_active
                    .store(true, Ordering::Release);
            }
            let snap = build_snapshot(&inner);
            drop(inner);
            let _ = app.emit("counter-strafing-status", snap.clone());
            return Ok(snap);
        }

        inner.stop_flag = Some(Arc::new(AtomicBool::new(false)));

        let input = match InputListener::start() {
            Ok(input) => input,
            Err(e) => {
                inner.capturing_binding = None;
                inner.binding_capture_started_at = 0.0;
                inner.stop_flag = None;
                return Err(e);
            }
        };
        let rx = input.receiver().clone();
        let dropped_counter = input.dropped_counter();
        inner.input = Some(input);

        let stop_flag = inner.stop_flag.as_ref().unwrap().clone();
        let app_handle = app.clone();
        let shared = Arc::new(Mutex::new(ConsumerShared {
            stop_flag: stop_flag.clone(),
            snapshot_signal: None,
            ipc_stream_queue: ipc_server::IpcStreamQueue::new(),
            last_stats_emit: None,
            dropped_counter,
            control: None,
        }));
        let consumer_shared = Arc::clone(&shared);
        let consumer = thread::Builder::new()
            .name("counter-strafing-capture".into())
            .spawn(move || consumer_loop(app_handle, rx, consumer_shared))
            .map_err(|e| format!("启动按键捕获线程失败: {e}"))?;
        inner.consumer = Some(consumer);

        let snap = build_snapshot(&inner);
        drop(inner);
        let _ = app.emit("counter-strafing-status", snap.clone());
        Ok(snap)
    }

    pub fn cancel_binding_capture(&self, app: &AppHandle) -> CounterStrafingSnapshot {
        let _collector_lifecycle = self.collector_lifecycle.lock().unwrap();
        let (stop_flag, should_stop_input) = {
            let inner = self.inner.lock().unwrap();
            if let Some(control) = inner.collector_control.as_ref() {
                control
                    .binding_capture_active
                    .store(false, Ordering::Release);
            }
            let should_stop = !any_runtime_module_listening(&inner);
            (
                should_stop.then(|| inner.stop_flag.clone()).flatten(),
                should_stop,
            )
        };
        if let Some(flag) = stop_flag {
            flag.store(true, Ordering::SeqCst);
        }
        if should_stop_input {
            if let Some(signal) = {
                let inner = self.inner.lock().unwrap();
                inner.snapshot_signal.clone()
            } {
                signal.bump();
            }
        }

        let (consumer, input) = {
            let mut inner = self.inner.lock().unwrap();
            inner.capturing_binding = None;
            inner.binding_capture_started_at = 0.0;
            if should_stop_input {
                retain_input_diagnostics(&mut inner);
                (inner.consumer.take(), inner.input.take())
            } else {
                (None, None)
            }
        };

        if should_stop_input {
            self.spawn_collector_teardown(input, consumer, None);
            let mut inner = self.inner.lock().unwrap();
            inner.stop_flag = None;
        }

        let snap = self.snapshot();
        let _ = app.emit("counter-strafing-status", snap.clone());
        snap
    }

    pub fn hide_assessment_hud(
        &self,
        app: &AppHandle,
    ) -> Result<CounterStrafingAssessmentSnapshot, String> {
        {
            let mut inner = self.inner.lock().unwrap();
            inner.assessment_hud_visible = false;
            inner.settings.assessment_hud_visible = false;
            let _ = save_counter_strafing_settings(&inner.settings);
        }

        if let Some(window) = app.get_webview_window(ASSESSMENT_HUD_WINDOW_LABEL) {
            let _ = window.hide();
        }

        let inner = self.inner.lock().unwrap();
        let snap = build_assessment_snapshot(&inner);
        drop(inner);
        let _ = app.emit("counter-strafing-assessment-snapshot", snap.clone());
        Ok(snap)
    }

    pub fn hide_hud(&self, app: &AppHandle) -> Result<CounterStrafingSnapshot, String> {
        {
            let mut inner = self.inner.lock().unwrap();
            inner.hud_visible = false;
            inner.settings.hud_visible = false;
            let _ = save_counter_strafing_settings(&inner.settings);
        }

        if let Some(window) = app.get_webview_window(HUD_WINDOW_LABEL) {
            let _ = window.hide();
        }

        let inner = self.inner.lock().unwrap();
        let snap = build_snapshot(&inner);
        drop(inner);
        let _ = app.emit("counter-strafing-status", snap.clone());
        Ok(snap)
    }

    pub fn hide_desktop_overlays(&self, app: &AppHandle) -> Result<(), String> {
        let mut errors = Vec::new();
        for label in [
            HUD_WINDOW_LABEL,
            ASSESSMENT_HUD_WINDOW_LABEL,
            RECOIL_HUD_WINDOW_LABEL,
            AIR_SYNC_HUD_WINDOW_LABEL,
        ] {
            if let Some(window) = app.get_webview_window(label) {
                if let Err(error) = window.hide() {
                    errors.push(format!("{label}: {error}"));
                }
            }
        }

        if errors.is_empty() {
            Ok(())
        } else {
            Err(format!("隐藏桌面悬浮窗失败: {}", errors.join("; ")))
        }
    }

    pub fn save_assessment_hud_bounds(
        &self,
        app: &AppHandle,
        x: i32,
        y: i32,
        width: f64,
        height: f64,
    ) -> Result<(), String> {
        persist_desktop_module_bounds(
            self,
            app,
            "counter-strafing-assessment",
            x,
            y,
            width,
            height,
        )
    }

    pub fn save_hud_bounds(
        &self,
        app: &AppHandle,
        x: i32,
        y: i32,
        width: f64,
        height: f64,
    ) -> Result<(), String> {
        persist_desktop_module_bounds(self, app, "shooting-error", x, y, width, height)
    }

    pub fn reset_settings(&self, app: &AppHandle) -> Result<CounterStrafingSnapshot, String> {
        let previous_gsi_enabled = {
            let inner = self.inner.lock().unwrap();
            inner.settings.gsi_enhancement_enabled
        };

        let document = self.hud_layout_service.reset()?;
        let mut defaults = CounterStrafingSettings::default();
        let game_bar_widget = defaults.game_bar_widget;
        sync_legacy_layout_cache(&document, &mut defaults.hud_layout, game_bar_widget);

        if previous_gsi_enabled != defaults.gsi_enhancement_enabled {
            self.gsi_supervisor
                .set_enabled(app, defaults.gsi_enhancement_enabled);
        }

        self.filter_persist_generation
            .fetch_add(1, Ordering::AcqRel);
        save_counter_strafing_settings(&defaults)?;

        let snap = {
            let mut inner = self.inner.lock().unwrap();
            inner.settings = defaults.clone();
            inner.hud_layout = document.clone();
            inner.hud_visible = defaults.hud_visible && inner.counter_strafing_listening;
            inner.assessment_hud_visible =
                defaults.assessment_hud_visible && inner.counter_strafing_listening;
            inner.context_mode = SampleContextMode::Basic;
            reset_input_context(&mut inner, win_input::qpc_secs());
            if let Some(engine) = inner.engine.as_mut() {
                engine.update_settings(defaults.clone());
            }
            if let Some(engine) = inner.assessment_engine.as_mut() {
                engine.update_settings(defaults.clone());
            }
            if let Some(engine) = inner.input_analysis.as_ref() {
                engine.update_settings(&defaults);
            }
            if let Some(control) = inner.collector_control.as_ref() {
                control
                    .moving_crosshair_enabled
                    .store(false, Ordering::Release);
            }
            inner.last_moving_crosshair_snapshot = None;
            build_snapshot(&inner)
        };

        self.commit_hud_layout(app, &document)?;

        let assessment_snap = self.assessment_snapshot();
        let _ = app.emit("counter-strafing-snapshot", snap.clone());
        let _ = app.emit("counter-strafing-status", snap.clone());
        let _ = app.emit("counter-strafing-assessment-snapshot", assessment_snap);
        Ok(snap)
    }
}

fn teardown_collector_resources(
    mut input: Option<InputListener>,
    consumer: Option<JoinHandle<()>>,
    mut ipc: Option<ipc_server::IpcSupervisor>,
) {
    if let Some(input) = input.as_mut() {
        input.request_stop();
    }
    if let Some(ipc) = ipc.as_mut() {
        ipc.request_stop();
    }
    if let Some(handle) = consumer {
        let _ = join_with_timeout(handle, COLLECTOR_STOP_JOIN_TIMEOUT);
    }
    if let Some(mut input) = input {
        input.stop();
    }
    if let Some(mut ipc) = ipc {
        ipc.stop();
    }
}

include!("runtime/input_pipeline.rs");
include!("runtime/hud_windows.rs");
#[tauri::command]
pub fn load_counter_strafing_settings_cmd(
    state: State<'_, CounterStrafingRuntime>,
) -> Result<CounterStrafingSettings, String> {
    Ok(state.inner.lock().unwrap().settings.clone())
}

#[tauri::command]
pub fn save_counter_strafing_settings_cmd(
    state: State<'_, CounterStrafingRuntime>,
    app: AppHandle,
    settings: CounterStrafingSettings,
) -> Result<CounterStrafingSnapshot, String> {
    state.update_settings(&app, settings)
}

#[tauri::command]
pub fn reset_counter_strafing_settings_cmd(
    state: State<'_, CounterStrafingRuntime>,
    app: AppHandle,
) -> Result<CounterStrafingSnapshot, String> {
    state.reset_settings(&app)
}

#[tauri::command]
pub fn get_counter_strafing_snapshot(
    state: State<'_, CounterStrafingRuntime>,
) -> CounterStrafingSnapshot {
    state.snapshot()
}

#[tauri::command]
pub fn get_gamebar_widget_connection_status(
    state: State<'_, CounterStrafingRuntime>,
) -> ipc_server::GameBarWidgetConnectionStatus {
    state.gamebar_widget_connection_status()
}

#[tauri::command]
pub fn get_gamebar_widget_runtime(
    state: State<'_, CounterStrafingRuntime>,
) -> WidgetRuntimeSnapshot {
    state.widget_runtime_snapshot()
}

#[tauri::command]
pub fn get_counter_strafing_gsi_status(state: State<'_, CounterStrafingRuntime>) -> GsiStatus {
    state.gsi_status()
}

#[tauri::command]
pub fn install_or_repair_counter_strafing_gsi(
    state: State<'_, CounterStrafingRuntime>,
    app: AppHandle,
    cs2_path: Option<String>,
) -> Result<GsiStatus, String> {
    state.install_or_repair_gsi(&app, cs2_path)
}

#[tauri::command]
pub fn remove_counter_strafing_gsi_config(
    state: State<'_, CounterStrafingRuntime>,
    app: AppHandle,
) -> Result<GsiStatus, String> {
    state.remove_gsi_config(&app)
}

#[tauri::command]
pub fn clear_counter_strafing_records(
    state: State<'_, CounterStrafingRuntime>,
    app: AppHandle,
) -> CounterStrafingSnapshot {
    state.clear_records(&app)
}

#[tauri::command]
pub async fn start_counter_strafing(
    app: AppHandle,
    show_hud: Option<bool>,
) -> Result<CounterStrafingSnapshot, String> {
    let show_hud = show_hud.unwrap_or(true);
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<CounterStrafingRuntime>()
            .start(app.clone(), show_hud)
    })
    .await
    .map_err(|e| format!("启动急停记录失败: {e}"))?
}

#[tauri::command]
pub async fn stop_counter_strafing(app: AppHandle) -> Result<CounterStrafingSnapshot, String> {
    tauri::async_runtime::spawn_blocking(move || app.state::<CounterStrafingRuntime>().stop(&app))
        .await
        .map_err(|e| format!("停止急停记录失败: {e}"))?
}

#[tauri::command]
pub fn get_recoil_trace_snapshot(state: State<'_, CounterStrafingRuntime>) -> RecoilTraceSnapshot {
    state.recoil_snapshot()
}

#[tauri::command]
pub fn get_hud_layout(state: State<'_, CounterStrafingRuntime>) -> HudLayoutDocumentV3 {
    state.hud_layout()
}

#[tauri::command]
pub async fn apply_hud_layout(
    app: AppHandle,
    layout: HudLayoutDocumentV3,
) -> Result<HudLayoutDocumentV3, String> {
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<CounterStrafingRuntime>()
            .apply_hud_layout(&app, layout)
    })
    .await
    .map_err(|error| format!("应用 HUD 布局失败: {error}"))?
}

#[tauri::command]
pub fn preview_desktop_hud_geometry(
    state: State<'_, CounterStrafingRuntime>,
    app: AppHandle,
    placement: DesktopHudPlacement,
) -> Result<(), String> {
    state.preview_desktop_hud_geometry(&app, placement)
}

#[tauri::command]
pub async fn preview_gamebar_hud_layout(app: AppHandle, layout: HudLayoutDocumentV3) {
    let _ = tauri::async_runtime::spawn_blocking(move || {
        app.state::<CounterStrafingRuntime>()
            .preview_gamebar_hud_layout(&app, layout)
    })
    .await;
}

#[tauri::command]
pub fn reset_hud_layout(
    state: State<'_, CounterStrafingRuntime>,
    app: AppHandle,
) -> Result<HudLayoutDocumentV3, String> {
    state.reset_hud_layout(&app)
}

#[tauri::command]
pub fn request_gamebar_layout_size(
    state: State<'_, CounterStrafingRuntime>,
) -> GameBarLayoutSizeRequest {
    state.request_gamebar_layout_size()
}

#[tauri::command]
pub async fn start_recoil_trace(
    app: AppHandle,
    show_hud: Option<bool>,
) -> Result<RecoilTraceSnapshot, String> {
    let show_hud = show_hud.unwrap_or(true);
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<CounterStrafingRuntime>()
            .start_recoil_trace(app.clone(), show_hud)
    })
    .await
    .map_err(|error| format!("启动输入分析模块失败: {error}"))?
}

#[tauri::command]
pub async fn stop_recoil_trace(app: AppHandle) -> Result<RecoilTraceSnapshot, String> {
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<CounterStrafingRuntime>()
            .stop_recoil_trace(&app)
    })
    .await
    .map_err(|error| format!("停止压枪轨迹记录失败: {error}"))?
}

#[tauri::command]
pub fn clear_recoil_trace_records(
    state: State<'_, CounterStrafingRuntime>,
    app: AppHandle,
) -> RecoilTraceSnapshot {
    state.clear_recoil_trace(&app)
}

#[tauri::command]
pub fn get_air_strafe_sync_snapshot(
    state: State<'_, CounterStrafingRuntime>,
) -> AirStrafeSyncSnapshot {
    state.air_sync_snapshot()
}

#[tauri::command]
pub async fn start_air_strafe_sync(
    app: AppHandle,
    show_hud: Option<bool>,
) -> Result<AirStrafeSyncSnapshot, String> {
    let show_hud = show_hud.unwrap_or(true);
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<CounterStrafingRuntime>()
            .start_air_strafe_sync(app.clone(), show_hud)
    })
    .await
    .map_err(|error| format!("start air-strafe sync failed: {error}"))?
}

#[tauri::command]
pub async fn stop_air_strafe_sync(app: AppHandle) -> Result<AirStrafeSyncSnapshot, String> {
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<CounterStrafingRuntime>()
            .stop_air_strafe_sync(&app)
    })
    .await
    .map_err(|error| format!("停止空中同步失败: {error}"))?
}

#[tauri::command]
pub fn clear_air_strafe_sync_records(
    state: State<'_, CounterStrafingRuntime>,
    app: AppHandle,
) -> AirStrafeSyncSnapshot {
    state.clear_air_strafe_sync(&app)
}

#[tauri::command]
pub async fn show_counter_strafing_hud(app: AppHandle) -> Result<CounterStrafingSnapshot, String> {
    tauri::async_runtime::spawn_blocking(move || {
        run_hud_command_on_main_thread(&app, show_hud_inner)
    })
    .await
    .map_err(|e| format!("显示 HUD 失败: {e}"))?
}

#[tauri::command]
pub fn hide_counter_strafing_hud(
    state: State<'_, CounterStrafingRuntime>,
    app: AppHandle,
) -> Result<CounterStrafingSnapshot, String> {
    state.hide_hud(&app)
}

#[tauri::command]
pub fn clear_counter_strafing_session_data(
    state: State<'_, CounterStrafingRuntime>,
    app: AppHandle,
) -> CounterStrafingSessionDataSnapshot {
    state.clear_session_data(&app)
}

#[tauri::command]
pub fn hide_counter_strafing_desktop_overlays(
    state: State<'_, CounterStrafingRuntime>,
    app: AppHandle,
) -> Result<(), String> {
    state.hide_desktop_overlays(&app)
}

#[tauri::command]
pub fn save_hud_bounds(
    state: State<'_, CounterStrafingRuntime>,
    app: AppHandle,
    x: i32,
    y: i32,
    width: f64,
    height: f64,
) -> Result<(), String> {
    state.save_hud_bounds(&app, x, y, width, height)
}

#[tauri::command]
pub fn save_recoil_trace_hud_bounds(
    state: State<'_, CounterStrafingRuntime>,
    app: AppHandle,
    x: i32,
    y: i32,
    width: f64,
    height: f64,
) -> Result<(), String> {
    save_analysis_hud_bounds(
        &state,
        &app,
        AnalysisHudKind::RecoilTrace,
        x,
        y,
        width,
        height,
    )
}

#[tauri::command]
pub fn save_air_strafe_sync_hud_bounds(
    state: State<'_, CounterStrafingRuntime>,
    app: AppHandle,
    x: i32,
    y: i32,
    width: f64,
    height: f64,
) -> Result<(), String> {
    save_analysis_hud_bounds(
        &state,
        &app,
        AnalysisHudKind::AirStrafeSync,
        x,
        y,
        width,
        height,
    )
}

async fn show_analysis_hud(app: AppHandle, kind: AnalysisHudKind) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        run_hud_command_on_main_thread(&app, move |app| show_analysis_hud_inner(app, kind))
    })
    .await
    .map_err(|error| format!("显示 HUD 失败: {error}"))?
}

#[tauri::command]
pub async fn show_recoil_trace_hud(app: AppHandle) -> Result<(), String> {
    show_analysis_hud(app, AnalysisHudKind::RecoilTrace).await
}

#[tauri::command]
pub async fn show_air_strafe_sync_hud(app: AppHandle) -> Result<(), String> {
    show_analysis_hud(app, AnalysisHudKind::AirStrafeSync).await
}

#[tauri::command]
pub fn hide_recoil_trace_hud(
    state: State<'_, CounterStrafingRuntime>,
    app: AppHandle,
) -> Result<(), String> {
    hide_analysis_hud(&state, &app, AnalysisHudKind::RecoilTrace)
}

#[tauri::command]
pub fn hide_air_strafe_sync_hud(
    state: State<'_, CounterStrafingRuntime>,
    app: AppHandle,
) -> Result<(), String> {
    hide_analysis_hud(&state, &app, AnalysisHudKind::AirStrafeSync)
}

#[tauri::command]
pub fn start_binding_capture(
    state: State<'_, CounterStrafingRuntime>,
    app: AppHandle,
    role: BindingRole,
) -> Result<CounterStrafingSnapshot, String> {
    state.start_binding_capture(&app, role)
}

#[tauri::command]
pub fn cancel_binding_capture(
    state: State<'_, CounterStrafingRuntime>,
    app: AppHandle,
) -> CounterStrafingSnapshot {
    state.cancel_binding_capture(&app)
}

#[tauri::command]
pub fn reset_key_map(
    state: State<'_, CounterStrafingRuntime>,
    app: AppHandle,
) -> Result<CounterStrafingSnapshot, String> {
    let mut settings = load_counter_strafing_settings()?;
    settings.key_map = crate::counter_strafing::types::CounterStrafingKeyMap::default();
    state.update_settings(&app, settings)
}

#[tauri::command]
pub fn get_counter_strafing_assessment_snapshot(
    state: State<'_, CounterStrafingRuntime>,
) -> CounterStrafingAssessmentSnapshot {
    state.assessment_snapshot()
}

#[tauri::command]
pub fn clear_counter_strafing_assessment_records(
    state: State<'_, CounterStrafingRuntime>,
    app: AppHandle,
) -> CounterStrafingAssessmentSnapshot {
    state.clear_assessment_records(&app)
}

const MAX_TUNING_EXPORT_BYTES: usize = 5 * 1024 * 1024;

fn validate_tuning_export_path(path: &std::path::Path) -> Result<(), String> {
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if extension != "csv" && extension != "json" {
        return Err("调参样本只能导出为 CSV 或 JSON 文件".to_string());
    }
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() && !parent.is_dir() {
            return Err("导出目录不存在".to_string());
        }
    }
    Ok(())
}

#[tauri::command]
pub fn export_counter_strafing_tuning_samples(
    path: String,
    content: String,
) -> Result<(), String> {
    if content.len() > MAX_TUNING_EXPORT_BYTES {
        return Err("导出内容过大，已取消写入".to_string());
    }
    let path = std::path::PathBuf::from(path);
    validate_tuning_export_path(&path)?;
    std::fs::write(&path, content).map_err(|error| format!("导出调参样本失败: {error}"))
}

#[tauri::command]
pub async fn show_counter_strafing_assessment_hud(
    app: AppHandle,
) -> Result<CounterStrafingAssessmentSnapshot, String> {
    tauri::async_runtime::spawn_blocking(move || {
        run_hud_command_on_main_thread(&app, show_assessment_hud_inner)
    })
    .await
    .map_err(|e| format!("显示急停评估 HUD 失败: {e}"))?
}

#[tauri::command]
pub fn hide_counter_strafing_assessment_hud(
    state: State<'_, CounterStrafingRuntime>,
    app: AppHandle,
) -> Result<CounterStrafingAssessmentSnapshot, String> {
    state.hide_assessment_hud(&app)
}

#[tauri::command]
pub fn save_counter_strafing_assessment_hud_bounds(
    state: State<'_, CounterStrafingRuntime>,
    app: AppHandle,
    x: i32,
    y: i32,
    width: f64,
    height: f64,
) -> Result<(), String> {
    state.save_assessment_hud_bounds(&app, x, y, width, height)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(source: InputSource, is_down: bool, time_secs: f64) -> InputEvent {
        InputEvent {
            source,
            is_down,
            time_secs,
        }
    }

    fn test_inner() -> RuntimeInner {
        let settings = CounterStrafingSettings::default();
        RuntimeInner {
            counter_strafing_listening: true,
            engine: Some(CounterStrafingEngine::new(settings.clone())),
            settings,
            ..Default::default()
        }
    }

    fn process_chunk(
        inner: &mut RuntimeInner,
        events: &[InputEvent],
        now: f64,
        pending_shots: &mut Vec<PendingShot>,
    ) -> Vec<ShootingErrorRecord> {
        let mut ready = Vec::new();
        for event in events {
            process_timeline_event_locked(inner, event, pending_shots, &mut ready, true);
        }
        drain_engine_shots_locked(inner, now, pending_shots, &mut ready);
        ready
    }

    fn delayed_reverse_timeline() -> [InputEvent; 3] {
        [
            event(InputSource::Keyboard(0x41), true, 0.0),
            event(InputSource::Mouse(0), true, 0.073),
            event(InputSource::Keyboard(0x44), true, 0.078),
        ]
    }

    #[test]
    fn filter_only_updates_use_the_non_blocking_settings_path() {
        let previous = CounterStrafingSettings::default();
        let mut filter_only = previous.clone();
        filter_only.gsi_enhancement_enabled = !previous.gsi_enhancement_enabled;
        assert!(settings_differ_only_by_input_filter(
            &previous,
            &filter_only
        ));

        filter_only.air_sync_noise_threshold += 1;
        assert!(!settings_differ_only_by_input_filter(
            &previous,
            &filter_only
        ));
    }

    #[test]
    fn retained_snapshots_remain_visible_after_engines_are_released() {
        let mut inner = test_inner();
        inner.assessment_engine =
            Some(CounterStrafingAssessmentEngine::new(inner.settings.clone()));
        let mut retained_shooting = CounterStrafingSnapshot::default();
        retained_shooting.avg_error = 0.42;
        let mut retained_assessment = CounterStrafingAssessmentSnapshot::default();
        retained_assessment.avg_diff_ms = -8.0;

        inner.engine = None;
        inner.assessment_engine = None;
        inner.counter_strafing_listening = false;
        inner.retained_snapshot = Some(retained_shooting);
        inner.retained_assessment_snapshot = Some(retained_assessment);

        assert_eq!(build_snapshot(&inner).avg_error, 0.42);
        assert_eq!(build_assessment_snapshot(&inner).avg_diff_ms, -8.0);
        assert!(!build_snapshot(&inner).listening);
    }

    #[test]
    fn appearance_updates_preserve_current_hud_bounds_over_stale_form_values() {
        let mut current = CounterStrafingSettings::default();
        current.hud_x = Some(720);
        current.hud_y = Some(360);
        current.hud_width = Some(420.0);
        current.hud_height = Some(132.0);
        current.assessment_hud_x = Some(80);
        current.assessment_hud_y = Some(96);
        current.assessment_hud_width = Some(380.0);
        current.assessment_hud_height = Some(124.0);

        let mut stale_form = CounterStrafingSettings::default();
        stale_form.hud_x = Some(960);
        stale_form.hud_y = Some(12);
        stale_form.hud_width = Some(360.0);
        stale_form.hud_height = Some(116.0);
        stale_form.assessment_hud_x = Some(960);
        stale_form.assessment_hud_y = Some(132);
        stale_form.assessment_hud_width = Some(360.0);
        stale_form.assessment_hud_height = Some(116.0);
        stale_form.hud_stat_text_scale = 1.25;

        preserve_hud_bounds(&mut stale_form, &current);
        preserve_assessment_hud_bounds(&mut stale_form, &current);

        assert_eq!(
            (
                stale_form.hud_x,
                stale_form.hud_y,
                stale_form.hud_width,
                stale_form.hud_height,
            ),
            (Some(720), Some(360), Some(420.0), Some(132.0))
        );
        assert_eq!(
            (
                stale_form.assessment_hud_x,
                stale_form.assessment_hud_y,
                stale_form.assessment_hud_width,
                stale_form.assessment_hud_height,
            ),
            (Some(80), Some(96), Some(380.0), Some(124.0))
        );
        assert_eq!(stale_form.hud_stat_text_scale, 1.25);
    }

    #[test]
    fn clearing_session_data_clears_both_retained_snapshots() {
        let mut inner = test_inner();
        inner.retained_snapshot = Some(CounterStrafingSnapshot::default());
        inner.retained_assessment_snapshot = Some(CounterStrafingAssessmentSnapshot::default());

        clear_session_data_locked(&mut inner);

        assert!(inner.retained_snapshot.is_none());
        assert!(inner.retained_assessment_snapshot.is_none());
        assert!(build_snapshot(&inner).shot_records.is_empty());
        assert!(build_assessment_snapshot(&inner).records.is_empty());
    }

    #[test]
    fn runtime_module_flags_are_independent_while_collector_is_shared() {
        let mut inner = test_inner();
        let analysis = SharedInputAnalysis::new(&inner.settings);
        inner.input_analysis = Some(analysis.clone());
        inner.collector_control = Some(Arc::new(CollectorControl::new(
            true,
            false,
            false,
            false,
            analysis,
            inner.gsi.clone(),
        )));
        set_runtime_module_listening(&mut inner, RuntimeModule::RecoilTrace, true);
        set_runtime_module_listening(&mut inner, RuntimeModule::AirStrafeSync, true);
        apply_analysis_module_listening(
            inner.input_analysis.as_ref(),
            RuntimeModule::RecoilTrace,
            true,
        );
        apply_analysis_module_listening(
            inner.input_analysis.as_ref(),
            RuntimeModule::AirStrafeSync,
            true,
        );

        set_runtime_module_listening(&mut inner, RuntimeModule::CounterStrafing, false);
        assert!(!build_snapshot(&inner).listening);
        assert!(build_recoil_snapshot(&inner).listening);
        assert!(build_air_sync_snapshot(&inner).listening);
        assert!(any_runtime_module_listening(&inner));
        let control = inner.collector_control.as_ref().unwrap();
        assert!(!control.counter_strafing_enabled.load(Ordering::Acquire));
        assert!(control.recoil_enabled.load(Ordering::Acquire));
        assert!(control.air_sync_enabled.load(Ordering::Acquire));

        set_runtime_module_listening(&mut inner, RuntimeModule::RecoilTrace, false);
        assert!(!build_recoil_snapshot(&inner).listening);
        assert!(build_air_sync_snapshot(&inner).listening);
    }

    #[test]
    fn capture_only_listener_is_not_reused_as_an_analysis_collector() {
        let mut inner = RuntimeInner {
            capturing_binding: Some(BindingRole::Fire),
            ..Default::default()
        };
        assert!(!has_shared_analysis_collector(&inner));

        let analysis = SharedInputAnalysis::new(&inner.settings);
        inner.collector_control = Some(Arc::new(CollectorControl::new(
            false,
            false,
            true,
            false,
            analysis,
            inner.gsi.clone(),
        )));
        assert!(has_shared_analysis_collector(&inner));
    }

    #[test]
    fn disabled_filter_routes_recoil_and_air_input_to_independent_emissions() {
        let mut inner = RuntimeInner::default();
        inner.settings.gsi_enhancement_enabled = false;
        let analysis = SharedInputAnalysis::new(&inner.settings);
        inner.input_analysis = Some(analysis.clone());
        inner.collector_control = Some(Arc::new(CollectorControl::new(
            false,
            false,
            false,
            false,
            analysis.clone(),
            inner.gsi.clone(),
        )));
        let context = inner
            .collector_control
            .as_ref()
            .unwrap()
            .gsi
            .input_analysis_context();
        assert!(context.allowed);
        assert!(context.recoil_allowed);
        assert!(context.input_only);

        set_runtime_module_listening(&mut inner, RuntimeModule::RecoilTrace, true);
        apply_analysis_module_listening(
            inner.input_analysis.as_ref(),
            RuntimeModule::RecoilTrace,
            true,
        );
        let recoil_events = [
            RawInputEvent {
                kind: RawInputKind::MouseButton {
                    button: 0,
                    is_down: true,
                },
                time_secs: 0.0,
            },
            RawInputEvent {
                kind: RawInputKind::MouseMove { dx: 18, dy: 42 },
                time_secs: 0.08,
            },
            RawInputEvent {
                kind: RawInputKind::MouseButton {
                    button: 0,
                    is_down: false,
                },
                time_secs: 0.16,
            },
        ];
        assert!(analysis.handle_recoil_events(&recoil_events, &context, 0));
        analysis.tick_recoil(0.30, &context, 0);
        let recoil_emissions = collect_analysis_emissions(&mut inner, true, false);
        assert!(recoil_emissions.recoil_live.is_some());
        assert!(recoil_emissions.recoil_record.is_some());
        assert!(recoil_emissions.air_sync_live.is_none());
        assert_eq!(build_recoil_snapshot(&inner).session_sample_count, 1);
        assert!(build_air_sync_snapshot(&inner).recent_records.is_empty());

        set_runtime_module_listening(&mut inner, RuntimeModule::RecoilTrace, false);
        apply_analysis_module_listening(
            inner.input_analysis.as_ref(),
            RuntimeModule::RecoilTrace,
            false,
        );
        set_runtime_module_listening(&mut inner, RuntimeModule::AirStrafeSync, true);
        apply_analysis_module_listening(
            inner.input_analysis.as_ref(),
            RuntimeModule::AirStrafeSync,
            true,
        );
        let mut air_events = vec![
            RawInputEvent {
                kind: RawInputKind::Key {
                    vk: 0x41,
                    is_down: true,
                },
                time_secs: 1.0,
            },
            RawInputEvent {
                kind: RawInputKind::Key {
                    vk: 0x20,
                    is_down: true,
                },
                time_secs: 1.001,
            },
        ];
        for index in 1..=96 {
            air_events.push(RawInputEvent {
                kind: RawInputKind::MouseMove { dx: -3, dy: 0 },
                time_secs: 1.001 + index as f64 * 0.008,
            });
        }
        assert!(analysis.handle_air_sync_events(&air_events, &context, 0));
        analysis.tick_air_sync(1.9, &context, 0);
        let air_emissions = collect_analysis_emissions(&mut inner, false, true);
        assert!(air_emissions.recoil_live.is_none());
        assert!(air_emissions.air_sync_live.is_some());
        assert!(air_emissions.air_sync_record.is_some());
        assert_eq!(build_recoil_snapshot(&inner).session_sample_count, 1);
        assert_eq!(build_air_sync_snapshot(&inner).recent_records.len(), 1);
    }

    #[test]
    fn gsi_is_configured_only_when_recording_starts_and_setup_is_missing() {
        let mut settings = CounterStrafingSettings::default();
        let mut status = GsiStatus::default();

        assert!(should_configure_gsi_on_recording_start(&settings, &status));

        status.configured = true;
        assert!(!should_configure_gsi_on_recording_start(&settings, &status));

        status.configured = false;
        settings.gsi_enhancement_enabled = false;
        assert!(!should_configure_gsi_on_recording_start(&settings, &status));
    }

    #[test]
    fn rejected_reconciled_release_does_not_increment_filtered_count() {
        let mut inner = test_inner();
        inner.assessment_engine =
            Some(CounterStrafingAssessmentEngine::new(inner.settings.clone()));
        inner
            .assessment_engine
            .as_mut()
            .unwrap()
            .handle_movement(BindingRole::Left, true, 0.0);

        let records = apply_reconciled_assessment_releases(
            &mut inner,
            &[BindingRole::Left],
            GsiDecision {
                mode: SampleContextMode::Enhanced,
                allowed: false,
                reason: Some(GsiIgnoreReason::InvalidContext),
                weapon_name: None,
                shot_confirmed: false,
            },
            0.05,
        );

        assert!(records.is_empty());
        let ignored = inner.gsi.status().ignored;
        assert_eq!(ignored.non_firearm, 0);
        assert_eq!(ignored.invalid_context, 0);
        assert_eq!(ignored.not_foreground, 0);
        assert_eq!(ignored.dead_or_spectating, 0);
        assert_eq!(ignored.empty_magazine, 0);
    }

    #[test]
    fn reverse_before_delayed_sample_is_applied_before_grading() {
        let mut inner = test_inner();
        let mut pending = Vec::new();
        let ready = process_chunk(&mut inner, &delayed_reverse_timeline(), 0.1, &mut pending);

        assert!(pending.is_empty());
        assert_eq!(ready.len(), 1);
        assert!(ready[0].axis_conflict);
        assert!(ready[0].speed_ratio <= 1.0);
        assert!(ready[0].is_stable);
    }

    #[test]
    fn batching_and_incremental_dispatch_produce_same_grading() {
        let events = delayed_reverse_timeline();

        let mut batched = test_inner();
        let mut batched_pending = Vec::new();
        let batched_ready = process_chunk(&mut batched, &events, 0.1, &mut batched_pending);

        let mut incremental = test_inner();
        let mut incremental_pending = Vec::new();
        let mut incremental_ready = Vec::new();
        incremental_ready.extend(process_chunk(
            &mut incremental,
            &events[0..1],
            events[0].time_secs,
            &mut incremental_pending,
        ));
        incremental_ready.extend(process_chunk(
            &mut incremental,
            &events[1..2],
            events[1].time_secs,
            &mut incremental_pending,
        ));
        incremental_ready.extend(process_chunk(
            &mut incremental,
            &events[2..3],
            0.1,
            &mut incremental_pending,
        ));

        assert!(batched_pending.is_empty());
        assert!(incremental_pending.is_empty());
        assert_eq!(batched_ready.len(), 1);
        assert_eq!(incremental_ready.len(), 1);
        assert_eq!(batched_ready[0].is_stable, incremental_ready[0].is_stable);
        assert_eq!(
            batched_ready[0].axis_conflict,
            incremental_ready[0].axis_conflict
        );
        assert_eq!(
            batched_ready[0].speed_ratio,
            incremental_ready[0].speed_ratio
        );
    }

    fn run_gamebar_snapshot_stop_under_load(air_only: bool) {
        let mut inner = test_inner();
        let analysis = SharedInputAnalysis::new(&inner.settings);
        inner.input_analysis = Some(analysis.clone());
        set_runtime_module_listening(&mut inner, RuntimeModule::AirStrafeSync, true);
        apply_analysis_module_listening(
            inner.input_analysis.as_ref(),
            RuntimeModule::AirStrafeSync,
            true,
        );
        if !air_only {
            set_runtime_module_listening(&mut inner, RuntimeModule::RecoilTrace, true);
            apply_analysis_module_listening(
                inner.input_analysis.as_ref(),
                RuntimeModule::RecoilTrace,
                true,
            );
            set_runtime_module_listening(&mut inner, RuntimeModule::CounterStrafing, true);
        }

        let stop = Arc::new(AtomicBool::new(false));
        let producer = analysis.clone();
        let stop_for_producer = stop.clone();
        let producer_handle = thread::spawn(move || {
            let context = crate::counter_strafing::input_analysis::InputAnalysisContext {
                allowed: true,
                recoil_allowed: true,
                input_only: true,
            };
            let mut events = Vec::with_capacity(MAX_EVENT_BATCH);
            while !stop_for_producer.load(Ordering::Relaxed) {
                events.clear();
                for index in 0..MAX_EVENT_BATCH {
                    events.push(RawInputEvent {
                        kind: RawInputKind::MouseMove { dx: -1, dy: 0 },
                        time_secs: index as f64 * 0.001,
                    });
                }
                producer.handle_air_sync_events(&events, &context, 0);
                if !air_only {
                    producer.handle_recoil_events(&events, &context, 0);
                }
            }
        });

        let snapshot_payload = copy_gamebar_runtime_payload(&inner);
        let stop_for_snapshots = stop.clone();
        let snapshot_handle = thread::spawn(move || {
            while !stop_for_snapshots.load(Ordering::Relaxed) {
                let _ = assemble_gamebar_ipc_snapshot(snapshot_payload.clone());
            }
        });

        let started = Instant::now();
        for _ in 0..24 {
            let payload = copy_gamebar_runtime_payload(&inner);
            let snapshot = assemble_gamebar_ipc_snapshot(payload);
            assert!(snapshot.air_strafe_sync.is_some());
        }

        stop.store(true, Ordering::Relaxed);
        producer_handle.join().unwrap();
        snapshot_handle.join().unwrap();

        let disable_started = Instant::now();
        analysis
            .try_set_air_sync_enabled(false, Duration::from_millis(400))
            .unwrap();
        if !air_only {
            analysis
                .try_set_recoil_enabled(false, Duration::from_millis(400))
                .unwrap();
        }
        set_runtime_module_listening(&mut inner, RuntimeModule::AirStrafeSync, false);
        if !air_only {
            set_runtime_module_listening(&mut inner, RuntimeModule::RecoilTrace, false);
        }
        assert!(started.elapsed() < Duration::from_secs(2));
        assert!(disable_started.elapsed() < Duration::from_millis(400));
        assert!(!build_air_sync_snapshot(&inner).listening);
        if !air_only {
            assert!(!build_recoil_snapshot(&inner).listening);
        }
        let final_snapshot = assemble_gamebar_ipc_snapshot(copy_gamebar_runtime_payload(&inner));
        assert!(!final_snapshot.air_strafe_sync.unwrap().listening);
    }

    #[test]
    fn concurrent_gamebar_snapshots_do_not_block_air_sync_stop() {
        run_gamebar_snapshot_stop_under_load(true);
    }

    #[test]
    fn concurrent_gamebar_snapshots_do_not_block_parallel_module_stop() {
        run_gamebar_snapshot_stop_under_load(false);
    }

    #[test]
    fn reverse_after_delayed_sample_does_not_change_earlier_grading() {
        let mut inner = test_inner();
        let mut pending = Vec::new();
        let events = [
            event(InputSource::Keyboard(0x41), true, 0.0),
            event(InputSource::Mouse(0), true, 0.2),
            event(InputSource::Keyboard(0x44), true, 0.225),
        ];
        let ready = process_chunk(&mut inner, &events, 0.23, &mut pending);

        assert_eq!(ready.len(), 1);
        assert!(!ready[0].axis_conflict);
        assert!(!ready[0].is_stable);
    }
}
