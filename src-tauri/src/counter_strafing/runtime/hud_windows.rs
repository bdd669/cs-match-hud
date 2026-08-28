// Desktop HUD geometry, monitor placement, and window lifecycle helpers.
fn desktop_module_visible(settings: &CounterStrafingSettings, module_id: &str) -> bool {
    settings
        .hud_layout
        .desktop
        .modules
        .iter()
        .find(|module| module.id == module_id)
        .map(|module| module.visible)
        .unwrap_or(true)
}

fn desktop_layout_visible(document: &HudLayoutDocumentV3, module_id: &str) -> bool {
    document
        .desktop
        .modules
        .iter()
        .find(|module| module.id == module_id)
        .map(|module| module.visible)
        .unwrap_or(true)
}

fn desktop_layout_locked(document: &HudLayoutDocumentV3, module_id: &str) -> bool {
    document
        .desktop
        .modules
        .iter()
        .find(|module| module.id == module_id)
        .map(|module| module.locked)
        .unwrap_or(false)
}

fn align_settings_desktop_flags_from_layout(
    settings: &mut CounterStrafingSettings,
    document: &HudLayoutDocumentV3,
) {
    for module in &document.desktop.modules {
        match module.id.as_str() {
            "shooting-error" => {
                settings.hud_visible = module.visible;
                settings.hud_locked = module.locked;
            }
            "counter-strafing-assessment" => {
                settings.assessment_hud_visible = module.visible;
                settings.assessment_hud_locked = module.locked;
            }
            "recoil-trace" => settings.recoil_trace_hud_visible = module.visible,
            "air-strafe-sync" => settings.air_strafe_sync_hud_visible = module.visible,
            _ => {}
        }
    }
}

fn patch_desktop_layout_from_settings_flag_changes(
    document: &mut HudLayoutDocumentV3,
    previous: &CounterStrafingSettings,
    next: &CounterStrafingSettings,
) -> bool {
    let mut changed = false;
    let patches: [(&str, bool, bool, Option<bool>); 4] = [
        (
            "shooting-error",
            next.hud_visible != previous.hud_visible,
            next.hud_visible,
            (next.hud_locked != previous.hud_locked).then_some(next.hud_locked),
        ),
        (
            "counter-strafing-assessment",
            next.assessment_hud_visible != previous.assessment_hud_visible,
            next.assessment_hud_visible,
            (next.assessment_hud_locked != previous.assessment_hud_locked)
                .then_some(next.assessment_hud_locked),
        ),
        (
            "recoil-trace",
            next.recoil_trace_hud_visible != previous.recoil_trace_hud_visible,
            next.recoil_trace_hud_visible,
            None,
        ),
        (
            "air-strafe-sync",
            next.air_strafe_sync_hud_visible != previous.air_strafe_sync_hud_visible,
            next.air_strafe_sync_hud_visible,
            None,
        ),
    ];
    for (id, visible_changed, visible, locked) in patches {
        let Some(module) = document
            .desktop
            .modules
            .iter_mut()
            .find(|module| module.id == id)
        else {
            continue;
        };
        if visible_changed && module.visible != visible {
            module.visible = visible;
            changed = true;
        }
        if let Some(locked) = locked {
            if module.locked != locked {
                module.locked = locked;
                changed = true;
            }
        }
    }
    changed
}

fn desktop_module_locked(settings: &CounterStrafingSettings, module_id: &str) -> bool {
    settings
        .hud_layout
        .desktop
        .modules
        .iter()
        .find(|module| module.id == module_id)
        .map(|module| module.locked)
        .unwrap_or(false)
}

fn desktop_module_bounds(
    app: &AppHandle,
    document: &HudLayoutDocumentV3,
    module_id: &str,
) -> Option<(i32, i32, f64, f64)> {
    let module = document
        .desktop
        .modules
        .iter()
        .find(|module| module.id == module_id)?;
    let (screen, scale_factor) = resolve_app_monitor(app, module.monitor_id.as_deref());
    let width = module.width.clamp(120.0, HUD_MAX_WIDTH);
    let height = module.height.clamp(80.0, HUD_MAX_HEIGHT);
    let physical_width = width * scale_factor;
    let physical_height = height * scale_factor;
    let max_x = (screen.width as f64 / scale_factor - width).max(0.0);
    let max_y = (screen.height as f64 / scale_factor - height).max(0.0);
    let (anchor_x, anchor_y) = anchor_origin(module.anchor, max_x, max_y);
    let logical_x = (anchor_x + module.offset_x).clamp(0.0, max_x);
    let logical_y = (anchor_y + module.offset_y).clamp(0.0, max_y);
    let x = screen.x + (logical_x * scale_factor).round() as i32;
    let y = screen.y + (logical_y * scale_factor).round() as i32;
    Some((x, y, physical_width, physical_height))
}

fn desktop_module_geometry_changed(
    previous: &CounterStrafingSettings,
    next: &CounterStrafingSettings,
    module_id: &str,
) -> bool {
    let previous_placement = previous
        .hud_layout
        .desktop
        .modules
        .iter()
        .find(|module| module.id == module_id);
    let next_placement = next
        .hud_layout
        .desktop
        .modules
        .iter()
        .find(|module| module.id == module_id);
    match (previous_placement, next_placement) {
        (Some(left), Some(right)) => {
            (left.u - right.u).abs() >= 0.000_001
                || (left.v - right.v).abs() >= 0.000_001
                || (left.width - right.width).abs() >= 0.01
                || (left.height - right.height).abs() >= 0.01
                || left.monitor_id != right.monitor_id
        }
        (None, Some(_)) | (Some(_), None) => true,
        (None, None) => false,
    }
}

fn sync_legacy_bounds_from_desktop_layout_changes(
    app: &AppHandle,
    document: &HudLayoutDocumentV3,
    previous: &CounterStrafingSettings,
    next: &mut CounterStrafingSettings,
) {
    if desktop_module_geometry_changed(previous, next, "shooting-error") {
        if let Some((x, y, width, height)) = desktop_module_bounds(app, document, "shooting-error") {
            next.hud_x = Some(x);
            next.hud_y = Some(y);
            next.hud_width = Some(width);
            next.hud_height = Some(height);
        }
    }
    if desktop_module_geometry_changed(previous, next, "counter-strafing-assessment") {
        if let Some((x, y, width, height)) =
            desktop_module_bounds(app, document, "counter-strafing-assessment")
        {
            next.assessment_hud_x = Some(x);
            next.assessment_hud_y = Some(y);
            next.assessment_hud_width = Some(width);
            next.assessment_hud_height = Some(height);
        }
    }
    let opacity = |settings: &CounterStrafingSettings, module_id: &str| {
        settings
            .hud_layout
            .desktop
            .modules
            .iter()
            .find(|module| module.id == module_id)
            .map(|module| module.opacity.clamp(0.15, 1.0))
    };
    if let Some(value) = opacity(next, "shooting-error") {
        if opacity(previous, "shooting-error")
            .is_none_or(|previous| (previous - value).abs() >= 0.000_001)
        {
            next.hud_shooting_chart_opacity = value;
        }
    }
    if let Some(value) = opacity(next, "counter-strafing-assessment") {
        if opacity(previous, "counter-strafing-assessment")
            .is_none_or(|previous| (previous - value).abs() >= 0.000_001)
        {
            next.hud_assessment_chart_opacity = value;
        }
    }
}

fn update_v3_desktop_module_from_bounds(
    app: &AppHandle,
    document: &mut HudLayoutDocumentV3,
    module_id: &str,
    x: i32,
    y: i32,
    width: f64,
    height: f64,
) {
    let (monitor_id, screen, scale_factor) =
        resolve_monitor_at_point(app, x as f64 + width / 2.0, y as f64 + height / 2.0);
    let Some(module) = document
        .desktop
        .modules
        .iter_mut()
        .find(|module| module.id == module_id)
    else {
        return;
    };
    module.monitor_id = monitor_id;
    module.width = (width / scale_factor).clamp(120.0, HUD_MAX_WIDTH);
    module.height = (height / scale_factor).clamp(80.0, HUD_MAX_HEIGHT);
    let logical_screen_width = screen.width as f64 / scale_factor;
    let logical_screen_height = screen.height as f64 / scale_factor;
    let max_x = (logical_screen_width - module.width).max(0.0);
    let max_y = (logical_screen_height - module.height).max(0.0);
    let local_x = ((x - screen.x) as f64 / scale_factor).clamp(0.0, max_x);
    let local_y = ((y - screen.y) as f64 / scale_factor).clamp(0.0, max_y);
    let (anchor_x, anchor_y) = anchor_origin(module.anchor, max_x, max_y);
    module.offset_x = local_x - anchor_x;
    module.offset_y = local_y - anchor_y;
}

fn persist_desktop_module_bounds(
    state: &CounterStrafingRuntime,
    app: &AppHandle,
    module_id: &str,
    x: i32,
    y: i32,
    width: f64,
    height: f64,
) -> Result<(), String> {
    if state.suppress_bounds_persist.load(Ordering::Acquire) {
        return Ok(());
    }
    let mut document = state.hud_layout_service.get();
    update_v3_desktop_module_from_bounds(
        app,
        &mut document,
        module_id,
        x,
        y,
        width,
        height,
    );
    let document = state.hud_layout_service.apply(document)?;
    let (settings, signal) = {
        let mut inner = state.inner.lock().unwrap();
        inner.hud_layout = document.clone();
        let game_bar_widget = inner.settings.game_bar_widget;
        sync_legacy_layout_cache(
            &document,
            &mut inner.settings.hud_layout,
            game_bar_widget,
        );
        match module_id {
            "counter-strafing-assessment" => {
                inner.settings.assessment_hud_x = Some(x);
                inner.settings.assessment_hud_y = Some(y);
                inner.settings.assessment_hud_width = Some(clamp_hud_width(width));
                inner.settings.assessment_hud_height = Some(clamp_hud_height(height));
            }
            "shooting-error" => {
                inner.settings.hud_x = Some(x);
                inner.settings.hud_y = Some(y);
                inner.settings.hud_width = Some(clamp_hud_width(width));
                inner.settings.hud_height = Some(clamp_hud_height(height));
            }
            _ => {}
        }
        (inner.settings.clone(), inner.snapshot_signal.clone())
    };
    save_counter_strafing_settings(&settings)?;
    if let Some(signal) = signal {
        signal.bump();
    }
    let _ = app.emit("hud-layout-revision", document);
    Ok(())
}

fn monitor_identifier(monitor: &tauri::Monitor) -> String {
    monitor
        .name()
        .filter(|name| !name.trim().is_empty())
        .cloned()
        .unwrap_or_else(|| {
            format!(
                "monitor@{},{}:{}x{}",
                monitor.position().x,
                monitor.position().y,
                monitor.size().width,
                monitor.size().height
            )
        })
}

fn monitor_rect(monitor: &tauri::Monitor) -> ScreenRect {
    ScreenRect {
        x: monitor.position().x,
        y: monitor.position().y,
        width: monitor.size().width as i32,
        height: monitor.size().height as i32,
    }
}

fn resolve_app_monitor(app: &AppHandle, monitor_id: Option<&str>) -> (ScreenRect, f64) {
    let selected = monitor_id.and_then(|id| {
        app.available_monitors()
            .ok()?
            .into_iter()
            .find(|monitor| monitor_identifier(monitor) == id)
    });
    let monitor = selected.or_else(|| app.primary_monitor().ok().flatten());
    monitor.map_or_else(
        || (win_input::resolve_hud_target_rect(), 1.0),
        |monitor| {
            (
                monitor_rect(&monitor),
                monitor.scale_factor().clamp(0.5, 4.0),
            )
        },
    )
}

fn resolve_monitor_at_point(app: &AppHandle, x: f64, y: f64) -> (Option<String>, ScreenRect, f64) {
    let monitor = app
        .monitor_from_point(x, y)
        .ok()
        .flatten()
        .or_else(|| app.primary_monitor().ok().flatten());
    monitor.map_or_else(
        || (None, win_input::resolve_hud_target_rect(), 1.0),
        |monitor| {
            let id = monitor_identifier(&monitor);
            let rect = monitor_rect(&monitor);
            let scale_factor = monitor.scale_factor().clamp(0.5, 4.0);
            (Some(id), rect, scale_factor)
        },
    )
}

fn schedule_runtime_module_hud_show(app: &AppHandle, visibility: (bool, bool, bool, bool)) {
    schedule_deferred_hud_show(
        app.clone(),
        visibility.0,
        visibility.1,
        visibility.2,
        visibility.3,
    );
}

fn hide_runtime_module_hud(app: &AppHandle, module: RuntimeModule) {
    let app = app.clone();
    let _ = app.clone().run_on_main_thread(move || {
        let labels: &[&str] = match module {
            RuntimeModule::CounterStrafing => &[HUD_WINDOW_LABEL, ASSESSMENT_HUD_WINDOW_LABEL],
            RuntimeModule::RecoilTrace => &[RECOIL_HUD_WINDOW_LABEL],
            RuntimeModule::AirStrafeSync => &[AIR_SYNC_HUD_WINDOW_LABEL],
        };
        for label in labels {
            if let Some(window) = app.get_webview_window(label) {
                let _ = window.hide();
            }
        }
    });
}

fn schedule_deferred_hud_show(
    app: AppHandle,
    show_shooting: bool,
    show_assessment: bool,
    show_recoil: bool,
    show_air_sync: bool,
) {
    if !show_shooting && !show_assessment && !show_recoil && !show_air_sync {
        return;
    }

    std::thread::Builder::new()
        .name("counter-strafing-hud-show".into())
        .spawn(move || {
            for _ in 0..50 {
                let app_for_main = app.clone();
                let show_shooting = show_shooting;
                let show_assessment = show_assessment;
                let show_recoil = show_recoil;
                let show_air_sync = show_air_sync;
                let result = app.run_on_main_thread(move || {
                    if show_assessment {
                        let _ = show_assessment_hud_inner(&app_for_main);
                    }
                    if show_shooting {
                        let _ = show_hud_inner(&app_for_main);
                    }
                    if show_recoil {
                        let _ =
                            show_analysis_hud_inner(&app_for_main, AnalysisHudKind::RecoilTrace);
                    }
                    if show_air_sync {
                        let _ =
                            show_analysis_hud_inner(&app_for_main, AnalysisHudKind::AirStrafeSync);
                    }
                });
                if result.is_ok() {
                    let shooting_ready =
                        !show_shooting || app.get_webview_window(HUD_WINDOW_LABEL).is_some();
                    let assessment_ready = !show_assessment
                        || app
                            .get_webview_window(ASSESSMENT_HUD_WINDOW_LABEL)
                            .is_some();
                    let recoil_ready =
                        !show_recoil || app.get_webview_window(RECOIL_HUD_WINDOW_LABEL).is_some();
                    let air_ready = !show_air_sync
                        || app.get_webview_window(AIR_SYNC_HUD_WINDOW_LABEL).is_some();
                    if shooting_ready && assessment_ready && recoil_ready && air_ready {
                        break;
                    }
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        })
        .ok();
}

fn show_hud_inner(app: &AppHandle) -> Result<CounterStrafingSnapshot, String> {
    if app.get_webview_window(HUD_WINDOW_LABEL).is_none() {
        init_hud_window(app)?;
    }

    let mut settings = load_counter_strafing_settings()?;

    let window = app
        .get_webview_window(HUD_WINDOW_LABEL)
        .ok_or_else(|| "HUD 窗口不存在".to_string())?;

    capture_shooting_hud_bounds_from_window_if_missing(&window, &mut settings);
    apply_hud_bounds(&window, &settings);
    window.show().map_err(|e| format!("显示 HUD 失败: {e}"))?;
    sync_hud_window(&window, &settings);
    let _ = app.emit_to(HUD_WINDOW_LABEL, HUD_LOCATE_EVENT, ());

    settings.hud_visible = true;
    let settings_to_save = settings.clone();
    let snap = {
        let runtime = app.state::<CounterStrafingRuntime>();
        let mut inner = runtime.inner.lock().unwrap();
        inner.hud_visible = true;
        inner.settings = settings;
        build_snapshot(&inner)
    };
    let _ = save_counter_strafing_settings(&settings_to_save);
    let _ = app.emit("counter-strafing-status", snap.clone());
    Ok(snap)
}

fn show_assessment_hud_inner(app: &AppHandle) -> Result<CounterStrafingAssessmentSnapshot, String> {
    if app
        .get_webview_window(ASSESSMENT_HUD_WINDOW_LABEL)
        .is_none()
    {
        init_assessment_hud_window(app)?;
    }

    let mut settings = load_counter_strafing_settings()?;

    let window = app
        .get_webview_window(ASSESSMENT_HUD_WINDOW_LABEL)
        .ok_or_else(|| "急停评估 HUD 窗口不存在".to_string())?;

    capture_assessment_hud_bounds_from_window_if_missing(&window, &mut settings);
    apply_assessment_hud_bounds(&window, &settings);
    window
        .show()
        .map_err(|e| format!("显示急停评估 HUD 失败: {e}"))?;
    settings.assessment_hud_visible = true;
    sync_assessment_hud_window(&window, &settings);
    let _ = app.emit_to(ASSESSMENT_HUD_WINDOW_LABEL, HUD_LOCATE_EVENT, ());

    let shooting_visible = {
        let runtime = app.state::<CounterStrafingRuntime>();
        let inner = runtime.inner.lock().unwrap();
        inner.hud_visible
    };
    if shooting_visible && !shooting_hud_bounds_complete(&settings) {
        if let Some(shooting) = app.get_webview_window(HUD_WINDOW_LABEL) {
            capture_shooting_hud_bounds_from_window_if_missing(&shooting, &mut settings);
            if !shooting_hud_bounds_complete(&settings) {
                sync_hud_window(&shooting, &settings);
            }
        }
    }

    let settings_to_save = settings.clone();
    let snap = {
        let runtime = app.state::<CounterStrafingRuntime>();
        let mut inner = runtime.inner.lock().unwrap();
        inner.assessment_hud_visible = true;
        inner.settings = settings;
        build_assessment_snapshot(&inner)
    };
    let _ = save_counter_strafing_settings(&settings_to_save);
    let _ = app.emit("counter-strafing-assessment-snapshot", snap.clone());
    Ok(snap)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AnalysisHudKind {
    RecoilTrace,
    AirStrafeSync,
}

enum AnalysisHudStatus {
    Recoil(RecoilTraceSnapshot),
    AirSync(AirStrafeSyncSnapshot),
}

impl AnalysisHudKind {
    fn module_id(self) -> &'static str {
        match self {
            Self::RecoilTrace => "recoil-trace",
            Self::AirStrafeSync => "air-strafe-sync",
        }
    }

    fn window_label(self) -> &'static str {
        match self {
            Self::RecoilTrace => RECOIL_HUD_WINDOW_LABEL,
            Self::AirStrafeSync => AIR_SYNC_HUD_WINDOW_LABEL,
        }
    }

    fn page(self) -> &'static str {
        match self {
            Self::RecoilTrace => "recoil-trace-hud.html",
            Self::AirStrafeSync => "air-strafe-sync-hud.html",
        }
    }
}

fn show_analysis_hud_inner(app: &AppHandle, kind: AnalysisHudKind) -> Result<(), String> {
    let module_id = kind.module_id();
    let label = kind.window_label();
    if app.get_webview_window(label).is_none() {
        init_analysis_hud_window(app, kind)?;
    }
    let runtime = app.state::<CounterStrafingRuntime>();
    let (mut settings, hud_layout) = {
        let inner = runtime.inner.lock().unwrap();
        (inner.settings.clone(), inner.hud_layout.clone())
    };
    let window = app
        .get_webview_window(label)
        .ok_or_else(|| format!("HUD 窗口不存在: {label}"))?;
    apply_analysis_hud_bounds(&window, &hud_layout, module_id);
    if desktop_module_visible(&settings, module_id) {
        window
            .show()
            .map_err(|error| format!("显示 HUD 失败: {error}"))?;
    }
    let _ = window.set_ignore_cursor_events(desktop_module_locked(&settings, module_id));
    match kind {
        AnalysisHudKind::RecoilTrace => settings.recoil_trace_hud_visible = true,
        AnalysisHudKind::AirStrafeSync => settings.air_strafe_sync_hud_visible = true,
    }
    let settings_to_save = settings.clone();
    let status = {
        let mut inner = runtime.inner.lock().unwrap();
        inner.settings = settings;
        match kind {
            AnalysisHudKind::RecoilTrace => {
                AnalysisHudStatus::Recoil(build_recoil_snapshot(&inner))
            }
            AnalysisHudKind::AirStrafeSync => {
                AnalysisHudStatus::AirSync(build_air_sync_snapshot(&inner))
            }
        }
    };
    let _ = save_counter_strafing_settings(&settings_to_save);
    match status {
        AnalysisHudStatus::Recoil(snapshot) => {
            let _ = app.emit("recoil-trace-status", snapshot);
        }
        AnalysisHudStatus::AirSync(snapshot) => {
            let _ = app.emit("air-strafe-sync-status", snapshot);
        }
    }
    Ok(())
}

fn apply_desktop_hud_presence(
    app: &AppHandle,
    document: &HudLayoutDocumentV3,
    settings: &CounterStrafingSettings,
    module_id: &str,
    listening: bool,
) {
    let should_show = listening && desktop_layout_visible(document, module_id);
    let Some(label) = desktop_hud_window_label(module_id) else {
        return;
    };
    if let Some(window) = app.get_webview_window(label) {
        match module_id {
            "shooting-error" => sync_hud_window(&window, settings),
            "counter-strafing-assessment" => sync_assessment_hud_window(&window, settings),
            id => {
                apply_analysis_hud_bounds(&window, document, id);
                let _ = window.set_ignore_cursor_events(desktop_layout_locked(document, id));
            }
        }
        if should_show {
            let _ = window.show();
        } else {
            let _ = window.hide();
        }
    }
}

fn init_analysis_hud_window(app: &AppHandle, kind: AnalysisHudKind) -> Result<(), String> {
    let module_id = kind.module_id();
    let runtime = app.state::<CounterStrafingRuntime>();
    let (settings, hud_layout) = {
        let inner = runtime.inner.lock().unwrap();
        (inner.settings.clone(), inner.hud_layout.clone())
    };
    let placement = hud_layout
        .desktop
        .modules
        .iter()
        .find(|module| module.id == module_id);
    let width = placement.map(|module| module.width).unwrap_or(360.0);
    let height = placement.map(|module| module.height).unwrap_or(160.0);
    let window = WebviewWindowBuilder::new(
        app,
        kind.window_label(),
        WebviewUrl::App(kind.page().into()),
    )
    .title("")
    .decorations(false)
    .transparent(true)
    .shadow(false)
    .always_on_top(true)
    .skip_taskbar(true)
    .resizable(true)
    .closable(false)
    .minimizable(false)
    .maximizable(false)
    .visible(false)
    .focused(false)
    .inner_size(width, height)
    .build()
    .map_err(|error| format!("创建 HUD 窗口失败: {error}"))?;
    hud_window::harden_hud_window(&window);
    apply_analysis_hud_bounds(&window, &hud_layout, module_id);
    let _ = window.set_ignore_cursor_events(desktop_module_locked(&settings, module_id));
    Ok(())
}

fn save_analysis_hud_bounds(
    state: &CounterStrafingRuntime,
    app: &AppHandle,
    kind: AnalysisHudKind,
    x: i32,
    y: i32,
    width: f64,
    height: f64,
) -> Result<(), String> {
    persist_desktop_module_bounds(state, app, kind.module_id(), x, y, width, height)
}

fn hide_analysis_hud(
    state: &CounterStrafingRuntime,
    app: &AppHandle,
    kind: AnalysisHudKind,
) -> Result<(), String> {
    if let Some(window) = app.get_webview_window(kind.window_label()) {
        let _ = window.hide();
    }
    let mut inner = state.inner.lock().unwrap();
    match kind {
        AnalysisHudKind::RecoilTrace => inner.settings.recoil_trace_hud_visible = false,
        AnalysisHudKind::AirStrafeSync => inner.settings.air_strafe_sync_hud_visible = false,
    }
    save_counter_strafing_settings(&inner.settings)?;
    match kind {
        AnalysisHudKind::RecoilTrace => {
            let snapshot = build_recoil_snapshot(&inner);
            drop(inner);
            let _ = app.emit("recoil-trace-status", snapshot);
        }
        AnalysisHudKind::AirStrafeSync => {
            let snapshot = build_air_sync_snapshot(&inner);
            drop(inner);
            let _ = app.emit("air-strafe-sync-status", snapshot);
        }
    }
    Ok(())
}

fn apply_analysis_hud_bounds(
    window: &tauri::WebviewWindow,
    document: &HudLayoutDocumentV3,
    module_id: &str,
) {
    let Some(module) = document
        .desktop
        .modules
        .iter()
        .find(|module| module.id == module_id)
    else {
        return;
    };
    apply_desktop_placement_to_window(window, module);
}

fn apply_desktop_placement_to_window(window: &tauri::WebviewWindow, module: &DesktopHudPlacement) {
    let width = module.width.clamp(120.0, 1920.0);
    let height = module.height.clamp(80.0, 1080.0);
    let _ = window.set_size(tauri::Size::Logical(tauri::LogicalSize { width, height }));
    let (screen, scale_factor) =
        resolve_app_monitor(window.app_handle(), module.monitor_id.as_deref());
    let max_x = (screen.width as f64 / scale_factor - width).max(0.0);
    let max_y = (screen.height as f64 / scale_factor - height).max(0.0);
    let (anchor_x, anchor_y) = anchor_origin(module.anchor, max_x, max_y);
    let logical_x = (anchor_x + module.offset_x).clamp(0.0, max_x);
    let logical_y = (anchor_y + module.offset_y).clamp(0.0, max_y);
    let x = screen.x + (logical_x * scale_factor).round() as i32;
    let y = screen.y + (logical_y * scale_factor).round() as i32;
    let _ = window.set_position(tauri::Position::Physical(tauri::PhysicalPosition { x, y }));
}

fn desktop_hud_window_label(module_id: &str) -> Option<&'static str> {
    match module_id {
        "shooting-error" => Some(HUD_WINDOW_LABEL),
        "counter-strafing-assessment" => Some(ASSESSMENT_HUD_WINDOW_LABEL),
        "recoil-trace" => Some(RECOIL_HUD_WINDOW_LABEL),
        "air-strafe-sync" => Some(AIR_SYNC_HUD_WINDOW_LABEL),
        _ => None,
    }
}

pub fn desktop_module_id_for_hud_label(label: &str) -> Option<&'static str> {
    match label {
        HUD_WINDOW_LABEL => Some("shooting-error"),
        ASSESSMENT_HUD_WINDOW_LABEL => Some("counter-strafing-assessment"),
        RECOIL_HUD_WINDOW_LABEL => Some("recoil-trace"),
        AIR_SYNC_HUD_WINDOW_LABEL => Some("air-strafe-sync"),
        _ => None,
    }
}

fn run_hud_command_on_main_thread<T, F>(app: &AppHandle, f: F) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce(&AppHandle) -> Result<T, String> + Send + 'static,
{
    let (tx, rx) = std::sync::mpsc::sync_channel::<Result<T, String>>(1);
    let app_for_main = app.clone();
    app.run_on_main_thread(move || {
        let _ = tx.send(f(&app_for_main));
    })
    .map_err(|e| format!("调度 HUD 主线程任务失败: {e}"))?;
    rx.recv()
        .map_err(|e| format!("HUD 主线程任务未返回: {e}"))?
}

pub fn init_hud_window(app: &AppHandle) -> Result<(), String> {
    if app.get_webview_window(HUD_WINDOW_LABEL).is_some() {
        return Ok(());
    }

    let window = WebviewWindowBuilder::new(
        app,
        HUD_WINDOW_LABEL,
        WebviewUrl::App("counter-strafing-hud.html".into()),
    )
    .title("")
    .decorations(false)
    .transparent(true)
    .shadow(false)
    .always_on_top(true)
    .skip_taskbar(true)
    .resizable(true)
    .closable(false)
    .minimizable(false)
    .maximizable(false)
    .visible(false)
    .focused(false)
    .inner_size(HUD_WIDTH, HUD_HEIGHT)
    .build()
    .map_err(|e| format!("创建 HUD 窗口失败: {e}"))?;

    hud_window::harden_hud_window(&window);

    let settings = load_counter_strafing_settings().unwrap_or_default();
    sync_hud_window(&window, &settings);

    Ok(())
}

pub fn init_assessment_hud_window(app: &AppHandle) -> Result<(), String> {
    if app
        .get_webview_window(ASSESSMENT_HUD_WINDOW_LABEL)
        .is_some()
    {
        return Ok(());
    }

    let window = WebviewWindowBuilder::new(
        app,
        ASSESSMENT_HUD_WINDOW_LABEL,
        WebviewUrl::App("counter-strafing-assessment-hud.html".into()),
    )
    .title("")
    .decorations(false)
    .transparent(true)
    .shadow(false)
    .always_on_top(true)
    .skip_taskbar(true)
    .resizable(true)
    .closable(false)
    .minimizable(false)
    .maximizable(false)
    .visible(false)
    .focused(false)
    .inner_size(ASSESSMENT_HUD_WIDTH, ASSESSMENT_HUD_HEIGHT)
    .build()
    .map_err(|e| format!("创建急停评估 HUD 窗口失败: {e}"))?;

    hud_window::harden_hud_window(&window);

    let settings = load_counter_strafing_settings().unwrap_or_default();
    sync_assessment_hud_window(&window, &settings);

    Ok(())
}

fn sync_assessment_hud_window(window: &tauri::WebviewWindow, settings: &CounterStrafingSettings) {
    hud_window::harden_hud_window(window);
    apply_assessment_hud_bounds(window, settings);
    let _ = window.set_ignore_cursor_events(settings.assessment_hud_locked);
}

fn apply_assessment_hud_bounds(window: &tauri::WebviewWindow, settings: &CounterStrafingSettings) {
    if let (Some(x), Some(y), Some(width), Some(height)) = (
        settings.assessment_hud_x,
        settings.assessment_hud_y,
        settings.assessment_hud_width,
        settings.assessment_hud_height,
    ) {
        let _ = window.set_size(tauri::Size::Physical(tauri::PhysicalSize {
            width: clamp_hud_width(width).round() as u32,
            height: clamp_hud_height(height).round() as u32,
        }));
        let _ = window.set_position(tauri::Position::Physical(tauri::PhysicalPosition { x, y }));
        return;
    }

    let logical_w = settings
        .assessment_hud_width
        .unwrap_or(ASSESSMENT_HUD_WIDTH);
    let logical_h = settings
        .assessment_hud_height
        .unwrap_or(ASSESSMENT_HUD_HEIGHT);
    let _ = window.set_size(tauri::Size::Logical(tauri::LogicalSize {
        width: logical_w,
        height: logical_h,
    }));
    let (width, height) = window
        .inner_size()
        .map(|size| (size.width as i32, size.height as i32))
        .unwrap_or((logical_w.round() as i32, logical_h.round() as i32));
    position_hud_window(window, settings.assessment_hud_anchor, width, height);
}

fn preserve_assessment_hud_bounds(
    target: &mut CounterStrafingSettings,
    source: &CounterStrafingSettings,
) {
    let disk = load_counter_strafing_settings().unwrap_or_default();
    let saved_x = source.assessment_hud_x.or(disk.assessment_hud_x);
    let saved_y = source.assessment_hud_y.or(disk.assessment_hud_y);
    let saved_w = source.assessment_hud_width.or(disk.assessment_hud_width);
    let saved_h = source.assessment_hud_height.or(disk.assessment_hud_height);

    target.assessment_hud_x = saved_x;
    target.assessment_hud_y = saved_y;
    target.assessment_hud_width = saved_w;
    target.assessment_hud_height = saved_h;
}

fn sync_hud_window(window: &tauri::WebviewWindow, settings: &CounterStrafingSettings) {
    hud_window::harden_hud_window(window);
    apply_hud_bounds(window, settings);
    let _ = window.set_ignore_cursor_events(settings.hud_locked);
}

fn apply_hud_bounds(window: &tauri::WebviewWindow, settings: &CounterStrafingSettings) {
    if let (Some(x), Some(y), Some(width), Some(height)) = (
        settings.hud_x,
        settings.hud_y,
        settings.hud_width,
        settings.hud_height,
    ) {
        let _ = window.set_size(tauri::Size::Physical(tauri::PhysicalSize {
            width: clamp_hud_width(width).round() as u32,
            height: clamp_hud_height(height).round() as u32,
        }));
        let _ = window.set_position(tauri::Position::Physical(tauri::PhysicalPosition { x, y }));
        return;
    }

    let logical_w = settings.hud_width.unwrap_or(HUD_WIDTH);
    let logical_h = settings.hud_height.unwrap_or(HUD_HEIGHT);
    let _ = window.set_size(tauri::Size::Logical(tauri::LogicalSize {
        width: logical_w,
        height: logical_h,
    }));
    let (width, height) = window
        .inner_size()
        .map(|size| (size.width as i32, size.height as i32))
        .unwrap_or((logical_w.round() as i32, logical_h.round() as i32));
    let (x, y) = if settings.assessment_hud_visible
        && settings.assessment_hud_x.is_none()
        && settings.assessment_hud_y.is_none()
    {
        shooting_hud_position_below_assessment(window.app_handle(), settings, width, height)
    } else {
        let rect = win_input::resolve_hud_target_rect();
        hud_position(&rect, settings.hud_anchor, width, height)
    };
    let _ = window.set_position(tauri::Position::Physical(tauri::PhysicalPosition { x, y }));
}

fn preserve_hud_bounds(target: &mut CounterStrafingSettings, source: &CounterStrafingSettings) {
    let disk = load_counter_strafing_settings().unwrap_or_default();
    let saved_x = source.hud_x.or(disk.hud_x);
    let saved_y = source.hud_y.or(disk.hud_y);
    let saved_w = source.hud_width.or(disk.hud_width);
    let saved_h = source.hud_height.or(disk.hud_height);

    target.hud_x = saved_x;
    target.hud_y = saved_y;
    target.hud_width = saved_w;
    target.hud_height = saved_h;
}

fn position_hud_window(window: &tauri::WebviewWindow, anchor: HudAnchor, width: i32, height: i32) {
    let rect = win_input::resolve_hud_target_rect();
    let (x, y) = hud_position(&rect, anchor, width, height);
    let _ = window.set_position(tauri::Position::Physical(tauri::PhysicalPosition { x, y }));
}

fn hud_position(rect: &ScreenRect, anchor: HudAnchor, width: i32, height: i32) -> (i32, i32) {
    let x = match anchor {
        HudAnchor::TopLeft | HudAnchor::BottomLeft => rect.x + HUD_MARGIN,
        HudAnchor::TopCenter | HudAnchor::BottomCenter => rect.x + (rect.width - width) / 2,
        HudAnchor::TopRight | HudAnchor::BottomRight => rect.x + rect.width - width - HUD_MARGIN,
    };
    let y = match anchor {
        HudAnchor::TopLeft | HudAnchor::TopCenter | HudAnchor::TopRight => rect.y + HUD_MARGIN,
        HudAnchor::BottomLeft | HudAnchor::BottomCenter | HudAnchor::BottomRight => {
            rect.y + rect.height - height - HUD_MARGIN
        }
    };
    (x, y)
}

fn assessment_hud_rect(settings: &CounterStrafingSettings) -> (i32, i32, i32, i32) {
    if let (Some(x), Some(y), Some(width), Some(height)) = (
        settings.assessment_hud_x,
        settings.assessment_hud_y,
        settings.assessment_hud_width,
        settings.assessment_hud_height,
    ) {
        return (
            x,
            y,
            clamp_hud_width(width).round() as i32,
            clamp_hud_height(height).round() as i32,
        );
    }

    let logical_w = settings
        .assessment_hud_width
        .unwrap_or(ASSESSMENT_HUD_WIDTH);
    let logical_h = settings
        .assessment_hud_height
        .unwrap_or(ASSESSMENT_HUD_HEIGHT);
    let width = logical_w.round() as i32;
    let height = logical_h.round() as i32;
    let rect = win_input::resolve_hud_target_rect();
    let (x, y) = hud_position(&rect, settings.assessment_hud_anchor, width, height);
    (x, y, width, height)
}

fn shooting_hud_position_below_assessment(
    app: &AppHandle,
    settings: &CounterStrafingSettings,
    shooting_width: i32,
    _shooting_height: i32,
) -> (i32, i32) {
    if let Some(assessment) = app.get_webview_window(ASSESSMENT_HUD_WINDOW_LABEL) {
        if let (Ok(pos), Ok(size)) = (assessment.outer_position(), assessment.inner_size()) {
            let center_x = pos.x + size.width as i32 / 2;
            let x = center_x - shooting_width / 2;
            let y = pos.y + size.height as i32 + HUD_STACK_GAP;
            return (x, y);
        }
    }

    let (assessment_x, assessment_y, assessment_w, assessment_h) = assessment_hud_rect(settings);
    let center_x = assessment_x + assessment_w / 2;
    let x = center_x - shooting_width / 2;
    let y = assessment_y + assessment_h + HUD_STACK_GAP;
    (x, y)
}
