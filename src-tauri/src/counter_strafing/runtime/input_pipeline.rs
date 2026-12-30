// Shared Raw Input consumer, per-module dispatch, coalesced emissions, and IPC snapshots.
struct ConsumerShared {
    stop_flag: Arc<AtomicBool>,
    snapshot_signal: Option<ipc_server::SnapshotSignal>,
    ipc_stream_queue: ipc_server::IpcStreamQueue,
    last_stats_emit: Option<Instant>,
    dropped_counter: Arc<AtomicU64>,
    control: Option<Arc<CollectorControl>>,
}

struct CollectorControl {
    counter_strafing_enabled: AtomicBool,
    moving_crosshair_enabled: AtomicBool,
    recoil_enabled: AtomicBool,
    air_sync_enabled: AtomicBool,
    binding_capture_active: AtomicBool,
    analysis: SharedInputAnalysis,
    gsi: GsiInputReader,
}

impl CollectorControl {
    fn new(
        counter_strafing_enabled: bool,
        moving_crosshair_enabled: bool,
        recoil_enabled: bool,
        air_sync_enabled: bool,
        analysis: SharedInputAnalysis,
        gsi: GsiInputReader,
    ) -> Self {
        Self {
            counter_strafing_enabled: AtomicBool::new(counter_strafing_enabled),
            moving_crosshair_enabled: AtomicBool::new(moving_crosshair_enabled),
            recoil_enabled: AtomicBool::new(recoil_enabled),
            air_sync_enabled: AtomicBool::new(air_sync_enabled),
            binding_capture_active: AtomicBool::new(false),
            analysis,
            gsi,
        }
    }

    fn pump_recoil_ammo_drops(&self) {
        if !self.recoil_enabled.load(Ordering::Acquire) {
            return;
        }
        let drops = self.gsi.drain_ammo_drops();
        if !drops.is_empty() {
            self.analysis.observe_ammo_drops(&drops);
        }
    }
}

struct PendingShot {
    record: ShootingErrorRecord,
    ready_at: Instant,
    context_generation: u64,
}

fn emit_shooting_record_now(
    app: &AppHandle,
    shared: &Arc<Mutex<ConsumerShared>>,
    record: ShootingErrorRecord,
) {
    let _ = app.emit("counter-strafing-shot", &record);
    if let Ok(guard) = shared.lock() {
        guard.ipc_stream_queue.push_shooting_record(&record);
        if let Some(signal) = guard.snapshot_signal.as_ref() {
            signal.bump();
        }
    }
}

fn emit_assessment_record_now(
    app: &AppHandle,
    shared: &Arc<Mutex<ConsumerShared>>,
    record: CounterStrafingAssessmentRecord,
) {
    let _ = app.emit("counter-strafing-assessment-record", &record);
    if let Ok(guard) = shared.lock() {
        guard.ipc_stream_queue.push_assessment_record(&record);
        if let Some(signal) = guard.snapshot_signal.as_ref() {
            signal.bump();
        }
    }
}

fn emit_stats_snapshots_coalesced(app: &AppHandle, shared: &Arc<Mutex<ConsumerShared>>) {
    let should_emit = {
        let mut guard = match shared.lock() {
            Ok(guard) => guard,
            Err(_) => return,
        };
        let now = Instant::now();
        if guard
            .last_stats_emit
            .is_some_and(|t| now.duration_since(t) < SNAPSHOT_STATS_COALESCE)
        {
            false
        } else {
            guard.last_stats_emit = Some(now);
            true
        }
    };
    if !should_emit {
        return;
    }

    let (shooting_snap, assessment_snap) = {
        let runtime = app.state::<CounterStrafingRuntime>();
        let inner = runtime.inner.lock().unwrap();
        (
            build_realtime_snapshot(&inner),
            build_realtime_assessment_snapshot(&inner),
        )
    };
    let _ = app.emit("counter-strafing-snapshot", shooting_snap);
    let _ = app.emit("counter-strafing-assessment-snapshot", assessment_snap);
}

fn process_single_event_locked(
    inner: &mut RuntimeInner,
    event: &InputEvent,
    count_filtered_input: bool,
) -> (
    Option<ShootingErrorRecord>,
    Option<CounterStrafingAssessmentRecord>,
) {
    let binding = event_to_binding(event);
    let role = inner.settings.key_map.role_for_binding(&binding);
    if let Some(role) = role {
        let shooting = role == BindingRole::Fire;
        let decision = inner.gsi.decision(shooting);
        sync_context_mode(inner, decision.mode, event.time_secs);
        let needs_last_shot_confirmation = shooting
            && decision.mode == SampleContextMode::Enhanced
            && decision.reason == Some(GsiIgnoreReason::EmptyMagazine);
        if !decision.allowed && !needs_last_shot_confirmation {
            let should_count = if shooting {
                event.is_down
            } else {
                !event.is_down
            };
            if count_filtered_input && should_count {
                if let Some(reason) = decision.reason {
                    inner.gsi.record_ignored(reason);
                }
            }
            reset_input_context(inner, event.time_secs);
            return (None, None);
        }
    }

    if let Some(role) = role {
        if matches!(
            role,
            BindingRole::Left
                | BindingRole::Right
                | BindingRole::Forward
                | BindingRole::Back
                | BindingRole::Crouch
        ) {
            let settings = inner.settings.clone();
            inner
                .moving_crosshair
                .handle_role(role, event.is_down, event.time_secs, &settings);
        }
    } else if let InputSource::Keyboard(vk) = event.source {
        // Shift 是 CS2 默认静步键；键位表没有单独的 Walk 角色。
        if matches!(vk, 0x10 | 0xA0 | 0xA1) {
            let decision = inner.gsi.decision(false);
            sync_context_mode(inner, decision.mode, event.time_secs);
            if !decision.allowed {
                reset_input_context(inner, event.time_secs);
                return (None, None);
            }
            let settings = inner.settings.clone();
            inner
                .moving_crosshair
                .set_walking(event.is_down, event.time_secs, &settings);
        }
    }

    let mut assessment_record = None;
    if let Some(role) = role {
        if matches!(
            role,
            BindingRole::Left | BindingRole::Right | BindingRole::Forward | BindingRole::Back
        ) {
            let decision = inner.gsi.decision(false);
            assessment_record = inner
                .assessment_engine
                .as_mut()
                .and_then(|engine| engine.handle_movement(role, event.is_down, event.time_secs));
            if let Some(record) = assessment_record.as_mut() {
                record.context_mode = decision.mode;
                if let Some(engine) = inner.assessment_engine.as_mut() {
                    engine.update_last_record_context(record, decision.mode);
                }
            }
        }
    }

    let shot_record = inner
        .engine
        .as_mut()
        .and_then(|engine| engine.handle_event(*event));
    (shot_record, assessment_record)
}

fn sync_context_mode(inner: &mut RuntimeInner, mode: SampleContextMode, _time: f64) {
    if inner.context_mode != mode {
        inner.context_mode = mode;
        inner.context_generation = inner.context_generation.wrapping_add(1);
        // A healthy GSI reconnect must not erase the velocity accumulated from valid
        // in-game movement. Invalid contexts are reset separately at the rejection site.
        if let Some(engine) = inner.assessment_engine.as_mut() {
            engine.reset_input_state();
        }
    }
}

fn reset_input_context(inner: &mut RuntimeInner, time: f64) {
    inner.context_generation = inner.context_generation.wrapping_add(1);
    if let Some(engine) = inner.engine.as_mut() {
        engine.reset_input_context(time);
    }
    if let Some(engine) = inner.assessment_engine.as_mut() {
        engine.reset_input_state();
    }
    inner.moving_crosshair.reset(time);
}

fn sync_input_analysis_context(inner: &RuntimeInner) {
    let Some(analysis) = inner.input_analysis.as_ref() else {
        return;
    };
    analysis.apply_context(&inner.gsi.input_analysis_context());
}

fn finalize_shot(
    inner: &mut RuntimeInner,
    mut record: ShootingErrorRecord,
    time: f64,
) -> Option<ShootingErrorRecord> {
    let GsiDecision {
        mode,
        allowed,
        reason,
        weapon_name,
        shot_confirmed,
    } = inner.gsi.decision(true);
    sync_context_mode(inner, mode, time);
    if !allowed {
        if let Some(engine) = inner.engine.as_mut() {
            engine.discard_record(&record);
        }
        if let Some(reason) = reason {
            inner.gsi.record_ignored(reason);
        }
        return None;
    }
    record.context_mode = mode;
    record.weapon_name = weapon_name.clone();
    record.shot_confirmed = shot_confirmed;
    if shot_confirmed {
        if let Some(weapon_name) = weapon_name.as_deref() {
            inner.gsi.claim_shot_confirmation(weapon_name);
        }
    }
    if let Some(engine) = inner.engine.as_mut() {
        engine.update_last_record_context(&record, mode, weapon_name, shot_confirmed);
    }
    Some(record)
}

fn stage_shot(
    inner: &mut RuntimeInner,
    record: ShootingErrorRecord,
    time: f64,
    pending: &mut Vec<PendingShot>,
    ready: &mut Vec<ShootingErrorRecord>,
) {
    let decision = inner.gsi.decision(true);
    sync_context_mode(inner, decision.mode, time);
    let needs_last_shot_confirmation = decision.mode == SampleContextMode::Enhanced
        && !decision.allowed
        && decision.reason == Some(GsiIgnoreReason::EmptyMagazine);
    if needs_last_shot_confirmation {
        if let Some(engine) = inner.engine.as_mut() {
            engine.discard_record(&record);
        }
        pending.push(PendingShot {
            record,
            ready_at: Instant::now() + GSI_CONFIRM_DELAY,
            context_generation: inner.context_generation,
        });
    } else if let Some(record) = finalize_shot(inner, record, time) {
        ready.push(record);
    }
}

fn flush_confirmed_shots(
    app: &AppHandle,
    shared: &Arc<Mutex<ConsumerShared>>,
    pending: &mut Vec<PendingShot>,
) -> bool {
    let now = Instant::now();
    let split_at = pending.partition_point(|shot| shot.ready_at <= now);
    if split_at == 0 {
        return false;
    }
    let due: Vec<_> = pending.drain(..split_at).collect();
    let mut ready = Vec::new();
    {
        let runtime = app.state::<CounterStrafingRuntime>();
        let mut inner = runtime.inner.lock().unwrap();
        if !inner.counter_strafing_listening {
            pending.clear();
            return false;
        }
        let current_mode = inner.gsi.decision(true).mode;
        sync_context_mode(&mut inner, current_mode, win_input::qpc_secs());
        for shot in due {
            if shot.context_generation != inner.context_generation {
                continue;
            }
            if let Some(engine) = inner.engine.as_mut() {
                engine.restore_record(shot.record.clone());
            }
            if let Some(record) = finalize_shot(&mut inner, shot.record, win_input::qpc_secs()) {
                ready.push(record);
            }
        }
    }
    for record in ready {
        emit_shooting_record_now(app, shared, record);
    }
    true
}

fn drain_engine_shots_locked(
    inner: &mut RuntimeInner,
    now: f64,
    pending: &mut Vec<PendingShot>,
    out: &mut Vec<ShootingErrorRecord>,
) {
    if !inner.counter_strafing_listening {
        return;
    }
    let mut raw = Vec::new();
    if let Some(engine) = inner.engine.as_mut() {
        engine.drain_due_samples(now, &mut raw);
    }
    for record in raw {
        stage_shot(inner, record, now, pending, out);
    }
}

fn process_timeline_event_locked(
    inner: &mut RuntimeInner,
    event: &InputEvent,
    pending_shots: &mut Vec<PendingShot>,
    ready_shots: &mut Vec<ShootingErrorRecord>,
    count_filtered_input: bool,
) -> Option<CounterStrafingAssessmentRecord> {
    // Settle samples due before this event while the previous input state is still active.
    drain_engine_shots_locked(inner, event.time_secs, pending_shots, ready_shots);

    let (shot, assessment) = process_single_event_locked(inner, event, count_filtered_input);
    if let Some(record) = shot {
        stage_shot(inner, record, event.time_secs, pending_shots, ready_shots);
    }
    assessment
}

fn dispatch_consumer_events(
    app: &AppHandle,
    shared: &Arc<Mutex<ConsumerShared>>,
    events: &[InputEvent],
    pending_shots: &mut Vec<PendingShot>,
    count_filtered_input: bool,
) {
    if events.is_empty() {
        return;
    }

    let now = win_input::qpc_secs();
    let mut had_any_record = false;

    let mut drained_shots = Vec::new();
    for event in events {
        drained_shots.clear();
        let assessment = {
            let runtime = app.state::<CounterStrafingRuntime>();
            let mut inner = runtime.inner.lock().unwrap();
            process_timeline_event_locked(
                &mut inner,
                event,
                pending_shots,
                &mut drained_shots,
                count_filtered_input,
            )
        };

        if let Some(record) = assessment {
            emit_assessment_record_now(app, shared, record);
            had_any_record = true;
        }
        for record in drained_shots.drain(..) {
            emit_shooting_record_now(app, shared, record);
            had_any_record = true;
        }
    }

    let mut final_shots = Vec::new();
    {
        let runtime = app.state::<CounterStrafingRuntime>();
        let mut inner = runtime.inner.lock().unwrap();
        let logical_now = events
            .iter()
            .map(|event| event.time_secs)
            .fold(now, f64::max);
        drain_engine_shots_locked(&mut inner, logical_now, pending_shots, &mut final_shots);
    }
    for record in final_shots {
        emit_shooting_record_now(app, shared, record);
        had_any_record = true;
    }

    if had_any_record {
        emit_stats_snapshots_coalesced(app, shared);
    } else {
        let runtime = app.state::<CounterStrafingRuntime>();
        let pending = {
            let mut inner = runtime.inner.lock().unwrap();
            collect_periodic_emissions(&mut inner)
        };
        flush_periodic_emissions(app, pending);
    }
}

fn reconcile_stuck_inputs(
    app: &AppHandle,
    shared: &Arc<Mutex<ConsumerShared>>,
    now: f64,
    pending_shots: &mut Vec<PendingShot>,
) {
    if !app
        .state::<CounterStrafingRuntime>()
        .inner
        .lock()
        .unwrap()
        .counter_strafing_listening
    {
        pending_shots.clear();
        return;
    }
    let stuck_events = {
        let runtime = app.state::<CounterStrafingRuntime>();
        let inner = runtime.inner.lock().unwrap();
        inner
            .engine
            .as_ref()
            .map(|engine| {
                let mut events = engine.collect_stuck_presses(
                    &inner.settings.key_map,
                    win_input::is_binding_physically_pressed,
                    now,
                );
                events.extend(engine.collect_stuck_releases(
                    &inner.settings.key_map,
                    win_input::is_binding_physically_pressed,
                    now,
                ));
                events
            })
            .unwrap_or_default()
    };

    if !stuck_events.is_empty() {
        dispatch_consumer_events(app, shared, &stuck_events, pending_shots, false);
    }

    let assessment_records = {
        let runtime = app.state::<CounterStrafingRuntime>();
        let mut inner = runtime.inner.lock().unwrap();
        let key_map = inner.settings.key_map.clone();
        let Some(assessment) = inner.assessment_engine.as_ref() else {
            return;
        };
        let roles_to_release: Vec<_> = [
            BindingRole::Left,
            BindingRole::Right,
            BindingRole::Forward,
            BindingRole::Back,
        ]
        .into_iter()
        .filter(|role| {
            assessment.is_movement_pressed(*role)
                && !win_input::is_binding_physically_pressed(key_map.binding_for_role(*role))
        })
        .collect();

        if roles_to_release.is_empty() {
            Vec::new()
        } else {
            let decision = inner.gsi.decision(false);
            apply_reconciled_assessment_releases(&mut inner, &roles_to_release, decision, now)
        }
    };

    let mut had_assessment = false;
    for record in assessment_records {
        emit_assessment_record_now(app, shared, record);
        had_assessment = true;
    }
    if had_assessment {
        emit_stats_snapshots_coalesced(app, shared);
    }
}

fn apply_reconciled_assessment_releases(
    inner: &mut RuntimeInner,
    roles_to_release: &[BindingRole],
    decision: GsiDecision,
    now: f64,
) -> Vec<CounterStrafingAssessmentRecord> {
    sync_context_mode(inner, decision.mode, now);
    if !decision.allowed {
        // These releases are inferred by the stuck-key safety check, not received input.
        // Reset stale state without presenting the idle reconciliation as filtered data.
        reset_input_context(inner, now);
        return Vec::new();
    }

    let Some(assessment) = inner.assessment_engine.as_mut() else {
        return Vec::new();
    };
    let mut records = Vec::new();
    for role in roles_to_release {
        if let Some(record) = assessment.handle_movement(*role, false, now) {
            records.push(record);
        }
    }
    for record in &mut records {
        record.context_mode = decision.mode;
        assessment.update_last_record_context(record, decision.mode);
    }
    records
}

fn consumer_loop(
    app: AppHandle,
    rx: crossbeam_channel::Receiver<RawInputEvent>,
    shared: Arc<Mutex<ConsumerShared>>,
) {
    let (stop_flag, dropped_counter, control) = {
        let shared = shared.lock().unwrap();
        (
            shared.stop_flag.clone(),
            shared.dropped_counter.clone(),
            shared.control.clone(),
        )
    };
    let mut pending_shots: Vec<PendingShot> = Vec::new();
    let mut raw_batch = Vec::with_capacity(MAX_EVENT_BATCH);
    let mut legacy_events = Vec::with_capacity(32);
    let mut analysis_context =
        crate::counter_strafing::input_analysis::InputAnalysisContext::default();
    let mut analysis_context_checked_at = Instant::now()
        .checked_sub(INPUT_ANALYSIS_CONTEXT_REFRESH)
        .unwrap_or_else(Instant::now);
    let mut next_analysis_tick = Instant::now();
    let mut next_counter_maintenance = Instant::now();
    let mut next_counter_due = None;
    let mut next_periodic_emit = Instant::now() + SNAPSHOT_EMIT_INTERVAL;
    let mut next_moving_crosshair_tick = Instant::now();

    while !stop_flag.load(Ordering::SeqCst) {
        let timeout = compute_consumer_timeout(
            control.as_deref(),
            next_analysis_tick,
            next_counter_maintenance,
            next_counter_due,
            next_periodic_emit,
            next_moving_crosshair_tick,
            pending_shots.first().map(|shot| shot.ready_at),
        );
        match rx.recv_timeout(timeout) {
            Ok(event) => {
                let should_check_capture = control
                    .as_ref()
                    .is_none_or(|control| control.binding_capture_active.load(Ordering::Acquire));
                let handled_capture = should_check_capture && {
                    let runtime = app.state::<CounterStrafingRuntime>();
                    let mut inner = runtime.inner.lock().unwrap();
                    if let (Some(role), Some(binding)) = (
                        inner.capturing_binding,
                        binding_from_capture_event(event, inner.binding_capture_started_at),
                    ) {
                        inner.settings.key_map.set_binding(role, binding);
                        let _ = save_counter_strafing_settings(&inner.settings);
                        let settings_clone = inner.settings.clone();
                        if let Some(engine) = inner.engine.as_mut() {
                            engine.update_settings(settings_clone.clone());
                        }
                        if let Some(engine) = inner.assessment_engine.as_mut() {
                            engine.update_settings(settings_clone.clone());
                        }
                        let analysis = inner.input_analysis.clone();
                        inner.capturing_binding = None;
                        inner.binding_capture_started_at = 0.0;
                        if let Some(control) = control.as_ref() {
                            control
                                .binding_capture_active
                                .store(false, Ordering::Release);
                        }
                        let snap = build_snapshot(&inner);
                        let capture_only = !any_runtime_module_listening(&inner);
                        if capture_only {
                            inner
                                .stop_flag
                                .as_ref()
                                .map(|f| f.store(true, Ordering::SeqCst));
                            inner.stop_flag = None;
                            retain_input_diagnostics(&mut inner);
                            let input = inner.input.take();
                            inner.consumer = None;
                            drop(inner);
                            if let Some(analysis) = analysis {
                                analysis.update_settings(&settings_clone);
                            }
                            if let Some(mut input) = input {
                                thread::spawn(move || input.stop());
                            }
                            let _ = app.emit("counter-strafing-snapshot", snap.clone());
                            let _ = app.emit("counter-strafing-status", snap);
                            break;
                        }
                        drop(inner);
                        if let Some(analysis) = analysis {
                            analysis.update_settings(&settings_clone);
                        }
                        let _ = app.emit("counter-strafing-snapshot", snap.clone());
                        let _ = app.emit("counter-strafing-status", snap);
                        true
                    } else {
                        false
                    }
                };

                if handled_capture {
                    continue;
                }
                if stop_flag.load(Ordering::SeqCst) {
                    break;
                }

                raw_batch.clear();
                collect_raw_event_batch(
                    &rx,
                    event,
                    &stop_flag,
                    &mut raw_batch,
                    MAX_EVENT_BATCH,
                    INPUT_EVENT_BATCH_WINDOW,
                );
                if stop_flag.load(Ordering::SeqCst) {
                    break;
                }
                let dropped_total = dropped_counter.load(Ordering::Relaxed);
                if let Some(control) = control.as_deref() {
                    let recoil_enabled = control.recoil_enabled.load(Ordering::Acquire);
                    let air_sync_enabled = control.air_sync_enabled.load(Ordering::Acquire);
                    if recoil_enabled {
                        control.pump_recoil_ammo_drops();
                    }
                    if (recoil_enabled || air_sync_enabled)
                        && analysis_context_checked_at.elapsed() >= INPUT_ANALYSIS_CONTEXT_REFRESH
                    {
                        analysis_context = control.gsi.input_analysis_context();
                        analysis_context_checked_at = Instant::now();
                    }
                    let recoil_changed = recoil_enabled
                        && control.analysis.handle_recoil_events(
                            &raw_batch,
                            &analysis_context,
                            dropped_total,
                        );
                    let air_sync_changed = air_sync_enabled
                        && control.analysis.handle_air_sync_events(
                            &raw_batch,
                            &analysis_context,
                            dropped_total,
                        );
                    if (recoil_changed || air_sync_changed) && !stop_flag.load(Ordering::SeqCst) {
                        emit_analysis_updates(&app, recoil_changed, air_sync_changed);
                    }

                    if control.counter_strafing_enabled.load(Ordering::Acquire) {
                        legacy_events.clear();
                        legacy_events
                            .extend(raw_batch.iter().filter_map(|event| event.legacy_event()));
                        if !legacy_events.is_empty() {
                            dispatch_consumer_events(
                                &app,
                                &shared,
                                &legacy_events,
                                &mut pending_shots,
                                true,
                            );
                            next_counter_due = current_counter_sample_due(&app);
                        }
                    }
                }

                if stop_flag.load(Ordering::SeqCst) {
                    break;
                }
                run_due_consumer_tasks(
                    &app,
                    &shared,
                    control.as_deref(),
                    dropped_total,
                    &mut analysis_context,
                    &mut analysis_context_checked_at,
                    &mut next_analysis_tick,
                    &mut next_counter_maintenance,
                    &mut next_counter_due,
                    &mut next_periodic_emit,
                    &mut next_moving_crosshair_tick,
                    &mut pending_shots,
                );
            }
            Err(crossbeam_channel::RecvTimeoutError::Timeout) => {
                if stop_flag.load(Ordering::SeqCst) {
                    break;
                }
                run_due_consumer_tasks(
                    &app,
                    &shared,
                    control.as_deref(),
                    dropped_counter.load(Ordering::Relaxed),
                    &mut analysis_context,
                    &mut analysis_context_checked_at,
                    &mut next_analysis_tick,
                    &mut next_counter_maintenance,
                    &mut next_counter_due,
                    &mut next_periodic_emit,
                    &mut next_moving_crosshair_tick,
                    &mut pending_shots,
                );
            }
            Err(crossbeam_channel::RecvTimeoutError::Disconnected) => break,
        }
    }
}

fn compute_consumer_timeout(
    control: Option<&CollectorControl>,
    next_analysis_tick: Instant,
    next_counter_maintenance: Instant,
    next_counter_due: Option<f64>,
    next_periodic_emit: Instant,
    next_moving_crosshair_tick: Instant,
    next_confirmation: Option<Instant>,
) -> Duration {
    let now = Instant::now();
    let mut timeout = MAX_RECV_TIMEOUT;
    if let Some(confirmation) = next_confirmation {
        timeout = timeout.min(confirmation.saturating_duration_since(now));
    }
    if let Some(control) = control {
        if (control.recoil_enabled.load(Ordering::Acquire) && control.analysis.recoil_active())
            || (control.air_sync_enabled.load(Ordering::Acquire)
                && control.analysis.air_sync_active())
        {
            timeout = timeout.min(next_analysis_tick.saturating_duration_since(now));
        }
        if control.counter_strafing_enabled.load(Ordering::Acquire) {
            if control.moving_crosshair_enabled.load(Ordering::Acquire) {
                timeout = timeout.min(next_moving_crosshair_tick.saturating_duration_since(now));
            }
            timeout = timeout.min(next_periodic_emit.saturating_duration_since(now));
            timeout = timeout.min(next_counter_maintenance.saturating_duration_since(now));
            if let Some(due) = next_counter_due {
                let wait = (due - win_input::qpc_secs()).max(0.0);
                timeout = timeout.min(Duration::from_secs_f64(wait));
            }
        }
    }
    timeout.clamp(MIN_RECV_TIMEOUT, MAX_RECV_TIMEOUT)
}

fn collect_raw_event_batch(
    rx: &crossbeam_channel::Receiver<RawInputEvent>,
    first: RawInputEvent,
    stop_flag: &AtomicBool,
    raw_batch: &mut Vec<RawInputEvent>,
    max_batch: usize,
    window: Duration,
) {
    raw_batch.push(first);
    if stop_flag.load(Ordering::SeqCst) {
        return;
    }
    let batch_deadline = Instant::now() + window;
    while raw_batch.len() < max_batch {
        if stop_flag.load(Ordering::SeqCst) {
            break;
        }
        let remaining = batch_deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            break;
        }
        match rx.recv_timeout(remaining) {
            Ok(next) => raw_batch.push(next),
            Err(crossbeam_channel::RecvTimeoutError::Timeout)
            | Err(crossbeam_channel::RecvTimeoutError::Disconnected) => break,
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn run_due_consumer_tasks(
    app: &AppHandle,
    shared: &Arc<Mutex<ConsumerShared>>,
    control: Option<&CollectorControl>,
    dropped_total: u64,
    analysis_context: &mut crate::counter_strafing::input_analysis::InputAnalysisContext,
    analysis_context_checked_at: &mut Instant,
    next_analysis_tick: &mut Instant,
    next_counter_maintenance: &mut Instant,
    next_counter_due: &mut Option<f64>,
    next_periodic_emit: &mut Instant,
    next_moving_crosshair_tick: &mut Instant,
    pending_shots: &mut Vec<PendingShot>,
) {
    let now_instant = Instant::now();
    let now = win_input::qpc_secs();

    if let Some(control) = control {
        let recoil_enabled = control.recoil_enabled.load(Ordering::Acquire);
        let air_sync_enabled = control.air_sync_enabled.load(Ordering::Acquire);
        if recoil_enabled {
            control.pump_recoil_ammo_drops();
        }
        let recoil_active = recoil_enabled && control.analysis.recoil_active();
        let air_sync_active = air_sync_enabled && control.analysis.air_sync_active();
        if (recoil_active || air_sync_active) && now_instant >= *next_analysis_tick {
            if analysis_context_checked_at.elapsed() >= INPUT_ANALYSIS_CONTEXT_REFRESH {
                *analysis_context = control.gsi.input_analysis_context();
                *analysis_context_checked_at = now_instant;
            }
            if recoil_active {
                control
                    .analysis
                    .tick_recoil(now, analysis_context, dropped_total);
            }
            if air_sync_active {
                control
                    .analysis
                    .tick_air_sync(now, analysis_context, dropped_total);
            }
            *next_analysis_tick = now_instant + INPUT_ANALYSIS_TICK_INTERVAL;
            emit_analysis_updates(app, recoil_active, air_sync_active);
        } else if (recoil_enabled || air_sync_enabled)
            && analysis_context_checked_at.elapsed() >= INPUT_ANALYSIS_CONTEXT_REFRESH
        {
            *analysis_context = control.gsi.input_analysis_context();
            *analysis_context_checked_at = now_instant;
            let (recoil_changed, air_sync_changed) =
                control.analysis.apply_context(analysis_context);
            if recoil_changed || air_sync_changed {
                emit_analysis_updates(
                    app,
                    recoil_enabled && recoil_changed,
                    air_sync_enabled && air_sync_changed,
                );
            }
        } else if !recoil_active && !air_sync_active {
            *next_analysis_tick = now_instant;
        }

        let counter_enabled = control.counter_strafing_enabled.load(Ordering::Acquire);
        let counter_due = next_counter_due.is_some_and(|due| due <= now);
        if counter_enabled && (counter_due || now_instant >= *next_counter_maintenance) {
            reconcile_stuck_inputs(app, shared, now, pending_shots);

            let mut tick_shots = Vec::new();
            {
                let runtime = app.state::<CounterStrafingRuntime>();
                let mut inner = runtime.inner.lock().unwrap();
                if inner.capturing_binding.is_none() {
                    drain_engine_shots_locked(&mut inner, now, pending_shots, &mut tick_shots);
                }
                *next_counter_due = inner
                    .counter_strafing_listening
                    .then(|| {
                        inner
                            .engine
                            .as_ref()
                            .and_then(|engine| engine.next_sample_due_time())
                    })
                    .flatten();
            }
            let had_tick_shots = !tick_shots.is_empty();
            for record in tick_shots {
                emit_shooting_record_now(app, shared, record);
            }
            let had_confirmed_shots = flush_confirmed_shots(app, shared, pending_shots);
            if had_tick_shots || had_confirmed_shots {
                emit_stats_snapshots_coalesced(app, shared);
            }
            *next_counter_maintenance = now_instant + COUNTER_MAINTENANCE_INTERVAL;
        } else if !counter_enabled {
            pending_shots.clear();
            *next_counter_due = None;
            *next_counter_maintenance = now_instant;
        }
    }

    if !pending_shots.is_empty() && flush_confirmed_shots(app, shared, pending_shots) {
        emit_stats_snapshots_coalesced(app, shared);
    }

    let counter_enabled =
        control.is_some_and(|control| control.counter_strafing_enabled.load(Ordering::Acquire));
    let moving_crosshair_enabled = control
        .is_some_and(|control| control.moving_crosshair_enabled.load(Ordering::Acquire));
    if counter_enabled && moving_crosshair_enabled && now_instant >= *next_moving_crosshair_tick {
        let snapshot = {
            let runtime = app.state::<CounterStrafingRuntime>();
            let mut inner = runtime.inner.lock().unwrap();
            if inner.settings.moving_crosshair_enabled && inner.counter_strafing_listening {
                let settings = inner.settings.clone();
                let weapon_name = inner.gsi.active_weapon_name();
                inner
                    .moving_crosshair
                    .set_max_speed_units(weapon_max_speed_units(weapon_name.as_deref()));
                inner.moving_crosshair.advance(now, &settings);
                let snapshot = build_moving_crosshair_snapshot(&inner);
                if inner.last_moving_crosshair_snapshot.as_ref() != Some(&snapshot) {
                    inner.last_moving_crosshair_snapshot = Some(snapshot.clone());
                    Some(snapshot)
                } else {
                    None
                }
            } else {
                None
            }
        };
        if let Some(snapshot) = snapshot {
            if let Ok(guard) = shared.lock() {
                guard.ipc_stream_queue.push_moving_crosshair(&snapshot);
                if let Some(signal) = guard.snapshot_signal.as_ref() {
                    signal.bump();
                }
            }
        }
        *next_moving_crosshair_tick = now_instant + MOVING_CROSSHAIR_INTERVAL;
    } else if !moving_crosshair_enabled {
        *next_moving_crosshair_tick = now_instant;
    }

    if counter_enabled && now_instant >= *next_periodic_emit {
        let pending = {
            let runtime = app.state::<CounterStrafingRuntime>();
            let mut inner = runtime.inner.lock().unwrap();
            collect_periodic_emissions(&mut inner)
        };
        flush_periodic_emissions(app, pending);
        *next_periodic_emit = now_instant + SNAPSHOT_EMIT_INTERVAL;
    }
}

fn current_counter_sample_due(app: &AppHandle) -> Option<f64> {
    let runtime = app.state::<CounterStrafingRuntime>();
    let inner = runtime.inner.lock().unwrap();
    inner
        .counter_strafing_listening
        .then(|| {
            inner
                .engine
                .as_ref()
                .and_then(|engine| engine.next_sample_due_time())
        })
        .flatten()
}

fn raw_event_to_binding(event: RawInputEvent) -> Option<InputBinding> {
    match event.kind {
        RawInputKind::Key { vk, .. } => Some(InputBinding::keyboard(vk, vk_label(vk))),
        RawInputKind::MouseButton { button, .. } => {
            Some(InputBinding::mouse(button, mouse_label(button)))
        }
        RawInputKind::Wheel { direction } => Some(InputBinding::wheel(
            direction,
            match direction {
                crate::counter_strafing::types::WheelDirection::Up => "滚轮上",
                crate::counter_strafing::types::WheelDirection::Down => "滚轮下",
            },
        )),
        RawInputKind::MouseMove { .. } => None,
    }
}

fn event_to_binding(event: &InputEvent) -> InputBinding {
    match event.source {
        InputSource::Keyboard(vk) => InputBinding::keyboard(vk, vk_label(vk)),
        InputSource::Mouse(button) => InputBinding::mouse(button, mouse_label(button)),
    }
}

const BINDING_CAPTURE_CLICK_GRACE_SECS: f64 = 0.12;

fn binding_from_capture_event(event: RawInputEvent, started_at: f64) -> Option<InputBinding> {
    if event.time_secs <= started_at {
        return None;
    }
    if matches!(
        event.kind,
        RawInputKind::MouseButton {
            button: 0,
            is_down: true
        }
    ) && event.time_secs < started_at + BINDING_CAPTURE_CLICK_GRACE_SECS
    {
        return None;
    }
    if !raw_event_is_down(event).unwrap_or(false) {
        return None;
    }
    raw_event_to_binding(event)
}

fn raw_event_is_down(event: RawInputEvent) -> Option<bool> {
    match event.kind {
        RawInputKind::Key { is_down, .. } | RawInputKind::MouseButton { is_down, .. } => {
            Some(is_down)
        }
        RawInputKind::Wheel { .. } => Some(true),
        RawInputKind::MouseMove { .. } => None,
    }
}

#[derive(Default)]
struct PeriodicEmissions {
    snapshot: Option<CounterStrafingSnapshot>,
    assessment_snapshot: Option<CounterStrafingAssessmentSnapshot>,
    snapshot_signal: Option<ipc_server::SnapshotSignal>,
}

#[derive(Default)]
struct AnalysisEmissions {
    recoil_live: Option<RecoilTraceSnapshot>,
    recoil_record: Option<RecoilTraceRecord>,
    air_sync_live: Option<AirStrafeSyncSnapshot>,
    air_sync_record: Option<AirStrafeSyncRecord>,
    snapshot_signal: Option<ipc_server::SnapshotSignal>,
}

#[cfg(test)]
fn collect_analysis_emissions(
    inner: &mut RuntimeInner,
    include_recoil: bool,
    include_air_sync: bool,
) -> AnalysisEmissions {
    let Some(analysis) = inner.input_analysis.as_ref() else {
        return AnalysisEmissions::default();
    };
    let now = Instant::now();
    let mut pending = AnalysisEmissions::default();

    if include_recoil {
        if let Some((revision, record_timestamp)) = analysis.recoil_emission_probe() {
        if revision != inner.last_recoil_revision {
            let completed =
                record_timestamp != 0 && record_timestamp != inner.last_recoil_record_timestamp;
            if completed {
                inner.last_recoil_record_timestamp = record_timestamp;
            }
            if completed
                || inner
                    .last_recoil_live_emit
                    .is_none_or(|last| now.duration_since(last) >= ANALYSIS_LIVE_EMIT_INTERVAL)
            {
                let mut recoil = analysis.recoil_live_snapshot();
                if completed {
                    pending.recoil_record = recoil.last_trace.clone();
                }
                decorate_recoil_snapshot(inner, &mut recoil);
                pending.recoil_live = Some(recoil);
                inner.last_recoil_live_emit = Some(now);
                inner.last_recoil_revision = pending
                    .recoil_live
                    .as_ref()
                    .map(|snapshot| snapshot.revision)
                    .unwrap_or(inner.last_recoil_revision);
            }
        }
        }
    }

    if include_air_sync {
        if let Some((revision, record_timestamp)) = analysis.air_sync_emission_probe() {
        if revision != inner.last_air_sync_revision {
            let completed =
                record_timestamp != 0 && record_timestamp != inner.last_air_sync_record_timestamp;
            if completed {
                inner.last_air_sync_record_timestamp = record_timestamp;
            }
            if completed
                || inner
                    .last_air_sync_live_emit
                    .is_none_or(|last| now.duration_since(last) >= ANALYSIS_LIVE_EMIT_INTERVAL)
            {
                let mut air_sync = analysis.air_sync_live_snapshot(win_input::qpc_secs());
                if completed {
                    pending.air_sync_record = air_sync.last_record.clone();
                }
                decorate_air_sync_snapshot(inner, &mut air_sync);
                pending.air_sync_live = Some(air_sync);
                inner.last_air_sync_live_emit = Some(now);
                inner.last_air_sync_revision = pending
                    .air_sync_live
                    .as_ref()
                    .map(|snapshot| snapshot.revision)
                    .unwrap_or(inner.last_air_sync_revision);
            }
        }
        }
    }

    if pending.recoil_live.is_some()
        || pending.recoil_record.is_some()
        || pending.air_sync_live.is_some()
        || pending.air_sync_record.is_some()
    {
        pending.snapshot_signal = inner.snapshot_signal.clone();
    }
    pending
}

fn flush_analysis_emissions(app: &AppHandle, pending: AnalysisEmissions) {
    if let Some(snapshot) = pending.recoil_live {
        let _ = app.emit("recoil-trace-live", snapshot);
    }
    if let Some(record) = pending.recoil_record {
        let _ = app.emit("recoil-trace-record", record);
    }
    if let Some(snapshot) = pending.air_sync_live {
        let _ = app.emit("air-strafe-sync-live", snapshot);
    }
    if let Some(record) = pending.air_sync_record {
        let _ = app.emit("air-strafe-sync-record", record);
    }
    if let Some(signal) = pending.snapshot_signal {
        signal.bump();
    }
}

fn emit_analysis_updates(app: &AppHandle, include_recoil: bool, include_air_sync: bool) {
    let runtime = app.state::<CounterStrafingRuntime>();
    let (analysis, last_recoil_revision, last_recoil_record_timestamp, last_recoil_live_emit,
        last_air_sync_revision, last_air_sync_record_timestamp, last_air_sync_live_emit) = {
        let inner = runtime.inner.lock().unwrap();
        (
            inner.input_analysis.clone(),
            inner.last_recoil_revision,
            inner.last_recoil_record_timestamp,
            inner.last_recoil_live_emit,
            inner.last_air_sync_revision,
            inner.last_air_sync_record_timestamp,
            inner.last_air_sync_live_emit,
        )
    };
    let Some(analysis) = analysis else {
        return;
    };
    let now = Instant::now();
    let mut pending = AnalysisEmissions::default();

    if include_recoil {
        if let Some((revision, record_timestamp)) = analysis.recoil_emission_probe() {
            if revision != last_recoil_revision {
                let completed =
                    record_timestamp != 0 && record_timestamp != last_recoil_record_timestamp;
                if completed
                    || last_recoil_live_emit
                        .is_none_or(|last| now.duration_since(last) >= ANALYSIS_LIVE_EMIT_INTERVAL)
                {
                    let recoil = analysis.recoil_live_snapshot();
                    if completed {
                        pending.recoil_record = recoil.last_trace.clone();
                    }
                    pending.recoil_live = Some(recoil);
                }
            }
        }
    }

    if include_air_sync {
        if let Some((revision, record_timestamp)) = analysis.air_sync_emission_probe() {
            if revision != last_air_sync_revision {
                let completed =
                    record_timestamp != 0 && record_timestamp != last_air_sync_record_timestamp;
                if completed
                    || last_air_sync_live_emit
                        .is_none_or(|last| now.duration_since(last) >= ANALYSIS_LIVE_EMIT_INTERVAL)
                {
                    let air_sync = analysis.air_sync_live_snapshot(win_input::qpc_secs());
                    if completed {
                        pending.air_sync_record = air_sync.last_record.clone();
                    }
                    pending.air_sync_live = Some(air_sync);
                }
            }
        }
    }

    if pending.recoil_live.is_none()
        && pending.recoil_record.is_none()
        && pending.air_sync_live.is_none()
        && pending.air_sync_record.is_none()
    {
        return;
    }

    {
        let mut inner = runtime.inner.lock().unwrap();
        if let Some(recoil) = pending.recoil_live.as_mut() {
            if recoil
                .last_trace
                .as_ref()
                .is_some_and(|record| record.timestamp_ms != inner.last_recoil_record_timestamp)
            {
                inner.last_recoil_record_timestamp = recoil
                    .last_trace
                    .as_ref()
                    .map(|record| record.timestamp_ms)
                    .unwrap_or(inner.last_recoil_record_timestamp);
            }
            decorate_recoil_snapshot(&inner, recoil);
            inner.last_recoil_live_emit = Some(now);
            inner.last_recoil_revision = recoil.revision;
        }
        if let Some(air_sync) = pending.air_sync_live.as_mut() {
            if air_sync
                .last_record
                .as_ref()
                .is_some_and(|record| record.timestamp_ms != inner.last_air_sync_record_timestamp)
            {
                inner.last_air_sync_record_timestamp = air_sync
                    .last_record
                    .as_ref()
                    .map(|record| record.timestamp_ms)
                    .unwrap_or(inner.last_air_sync_record_timestamp);
            }
            decorate_air_sync_snapshot(&inner, air_sync);
            inner.last_air_sync_live_emit = Some(now);
            inner.last_air_sync_revision = air_sync.revision;
        }
        pending.snapshot_signal = inner.snapshot_signal.clone();
    }
    flush_analysis_emissions(app, pending);
}

fn collect_periodic_emissions(inner: &mut RuntimeInner) -> PeriodicEmissions {
    let mut pending = PeriodicEmissions::default();
    let should_emit_snapshot = inner
        .last_snapshot_emit
        .map(|t| t.elapsed() >= SNAPSHOT_EMIT_INTERVAL)
        .unwrap_or(true);
    if should_emit_snapshot {
        inner.last_snapshot_emit = Some(Instant::now());
        pending.snapshot = Some(build_realtime_snapshot(inner));
    }

    let should_emit_assessment = inner
        .last_assessment_snapshot_emit
        .map(|t| t.elapsed() >= SNAPSHOT_EMIT_INTERVAL)
        .unwrap_or(true);
    if should_emit_assessment {
        inner.last_assessment_snapshot_emit = Some(Instant::now());
        pending.assessment_snapshot = Some(build_realtime_assessment_snapshot(inner));
    }

    if pending.snapshot.is_some() || pending.assessment_snapshot.is_some() {
        pending.snapshot_signal = inner.snapshot_signal.clone();
    }
    pending
}

fn flush_periodic_emissions(app: &AppHandle, pending: PeriodicEmissions) {
    let should_bump = pending.snapshot.is_some() || pending.assessment_snapshot.is_some();
    if let Some(snap) = pending.snapshot {
        let _ = app.emit("counter-strafing-snapshot", snap);
    }
    if let Some(snap) = pending.assessment_snapshot {
        let _ = app.emit("counter-strafing-assessment-snapshot", snap);
    }
    if should_bump {
        if let Some(signal) = pending.snapshot_signal {
            signal.bump();
        }
    }
}

fn build_snapshot(inner: &RuntimeInner) -> CounterStrafingSnapshot {
    let mut snap = if let Some(engine) = &inner.engine {
        engine.snapshot(
            inner.counter_strafing_listening,
            inner.counter_strafing_listening,
            inner.hud_visible,
            inner.capturing_binding,
        )
    } else if let Some(retained) = &inner.retained_snapshot {
        let mut retained = retained.clone();
        retained.active = inner.counter_strafing_listening;
        retained.listening = inner.counter_strafing_listening;
        retained.hud_visible = inner.hud_visible;
        retained.capturing_binding = inner.capturing_binding;
        retained.fire_active = false;
        retained
    } else {
        CounterStrafingSnapshot {
            active: inner.counter_strafing_listening,
            listening: inner.counter_strafing_listening,
            hud_visible: inner.hud_visible,
            capturing_binding: inner.capturing_binding,
            ..Default::default()
        }
    };
    snap.key_map = inner.settings.key_map.clone();
    snap.hud_locked = inner.settings.hud_locked;
    snap.locale = normalized_locale(&inner.locale).to_string();
    snap.hud_show_stable_bars = inner.settings.hud_show_stable_bars;
    snap.hud_show_tap_markers = inner.settings.hud_show_tap_markers;
    snap.assessment_hud_visible = inner.assessment_hud_visible;
    snap.assessment_hud_locked = inner.settings.assessment_hud_locked;
    snap.gsi_status = inner.gsi.status();
    apply_hud_display_to_snapshot(&mut snap, &inner.settings);
    snap
}

fn current_input_diagnostics(inner: &RuntimeInner) -> RawInputDiagnostics {
    inner
        .input
        .as_ref()
        .map(|input| input.diagnostics().snapshot())
        .unwrap_or_else(|| inner.input_diagnostics.clone())
}

fn analysis_hud_presentation(layout: &HudLayoutDocumentV3, module_id: &str) -> (bool, bool, f64) {
    let placement = layout
        .desktop
        .modules
        .iter()
        .find(|module| module.id == module_id);
    (
        placement.map(|module| module.visible).unwrap_or(true),
        placement.map(|module| module.locked).unwrap_or(false),
        placement
            .map(|module| module.opacity.clamp(0.15, 1.0))
            .unwrap_or(1.0),
    )
}

#[derive(Clone)]
struct RecoilHudDecor {
    listening: bool,
    input_diagnostics: RawInputDiagnostics,
    hud_visible: bool,
    hud_locked: bool,
    hud_opacity: f64,
    hud_background_color: String,
    counts_per_pixel: f64,
    stroke_width: f64,
    stroke_color: String,
}

#[derive(Clone)]
struct AirSyncHudDecor {
    listening: bool,
    input_diagnostics: RawInputDiagnostics,
    hud_visible: bool,
    hud_locked: bool,
    hud_opacity: f64,
    hud_background_color: String,
    left_key_label: String,
    right_key_label: String,
}

fn recoil_hud_decor(inner: &RuntimeInner) -> RecoilHudDecor {
    let (visible, locked, opacity) = analysis_hud_presentation(&inner.hud_layout, "recoil-trace");
    RecoilHudDecor {
        listening: inner.recoil_trace_listening,
        input_diagnostics: current_input_diagnostics(inner),
        hud_visible: visible && inner.settings.recoil_trace_hud_visible,
        hud_locked: locked,
        hud_opacity: opacity,
        hud_background_color: inner.settings.recoil_trace_hud_background_color.clone(),
        counts_per_pixel: inner.settings.recoil_trace_counts_per_pixel,
        stroke_width: inner.settings.recoil_trace_stroke_width,
        stroke_color: inner.settings.recoil_trace_stroke_color.clone(),
    }
}

fn apply_recoil_hud_decor(snapshot: &mut RecoilTraceSnapshot, decor: &RecoilHudDecor) {
    snapshot.listening = decor.listening;
    snapshot.input_diagnostics = decor.input_diagnostics.clone();
    snapshot.hud_visible = decor.hud_visible;
    snapshot.hud_locked = decor.hud_locked;
    snapshot.hud_opacity = decor.hud_opacity;
    snapshot.hud_background_color = decor.hud_background_color.clone();
    snapshot.counts_per_pixel = decor.counts_per_pixel;
    snapshot.stroke_width = decor.stroke_width;
    snapshot.stroke_color = decor.stroke_color.clone();
}

fn air_sync_hud_decor(inner: &RuntimeInner) -> AirSyncHudDecor {
    let (visible, locked, opacity) =
        analysis_hud_presentation(&inner.hud_layout, "air-strafe-sync");
    AirSyncHudDecor {
        listening: inner.air_strafe_sync_listening,
        input_diagnostics: current_input_diagnostics(inner),
        hud_visible: visible && inner.settings.air_strafe_sync_hud_visible,
        hud_locked: locked,
        hud_opacity: opacity,
        hud_background_color: inner.settings.air_strafe_sync_hud_background_color.clone(),
        left_key_label: inner.settings.key_map.left.label().to_string(),
        right_key_label: inner.settings.key_map.right.label().to_string(),
    }
}

fn apply_air_sync_hud_decor(snapshot: &mut AirStrafeSyncSnapshot, decor: &AirSyncHudDecor) {
    snapshot.listening = decor.listening;
    snapshot.input_diagnostics = decor.input_diagnostics.clone();
    snapshot.hud_visible = decor.hud_visible;
    snapshot.hud_locked = decor.hud_locked;
    snapshot.hud_opacity = decor.hud_opacity;
    snapshot.hud_background_color = decor.hud_background_color.clone();
    snapshot.left_key_label = decor.left_key_label.clone();
    snapshot.right_key_label = decor.right_key_label.clone();
}

fn decorate_recoil_snapshot(inner: &RuntimeInner, snapshot: &mut RecoilTraceSnapshot) {
    apply_recoil_hud_decor(snapshot, &recoil_hud_decor(inner));
}

fn decorate_air_sync_snapshot(inner: &RuntimeInner, snapshot: &mut AirStrafeSyncSnapshot) {
    apply_air_sync_hud_decor(snapshot, &air_sync_hud_decor(inner));
}

fn build_recoil_snapshot(inner: &RuntimeInner) -> RecoilTraceSnapshot {
    let mut snapshot = inner
        .input_analysis
        .as_ref()
        .map(SharedInputAnalysis::recoil_snapshot)
        .unwrap_or_default();
    decorate_recoil_snapshot(inner, &mut snapshot);
    snapshot
}

fn build_air_sync_snapshot(inner: &RuntimeInner) -> AirStrafeSyncSnapshot {
    let mut snapshot = inner
        .input_analysis
        .as_ref()
        .map(|analysis| analysis.air_sync_snapshot(win_input::qpc_secs()))
        .unwrap_or_default();
    decorate_air_sync_snapshot(inner, &mut snapshot);
    snapshot
}

fn build_assessment_snapshot(inner: &RuntimeInner) -> CounterStrafingAssessmentSnapshot {
    let mut snap = if let Some(engine) = &inner.assessment_engine {
        engine.snapshot(
            inner.counter_strafing_listening,
            inner.counter_strafing_listening,
            inner.assessment_hud_visible,
        )
    } else if let Some(retained) = &inner.retained_assessment_snapshot {
        let mut retained = retained.clone();
        retained.active = inner.counter_strafing_listening;
        retained.listening = inner.counter_strafing_listening;
        retained.hud_visible = inner.assessment_hud_visible;
        retained
    } else {
        CounterStrafingAssessmentSnapshot {
            active: inner.counter_strafing_listening,
            listening: inner.counter_strafing_listening,
            hud_visible: inner.assessment_hud_visible,
            ..Default::default()
        }
    };
    snap.locale = normalized_locale(&inner.locale).to_string();
    snap.hud_locked = inner.settings.assessment_hud_locked;
    apply_hud_display_to_assessment_snapshot(&mut snap, &inner.settings);
    snap
}

fn clear_session_data_locked(inner: &mut RuntimeInner) {
    if let Some(engine) = inner.engine.as_mut() {
        engine.clear_records();
    }
    if let Some(engine) = inner.assessment_engine.as_mut() {
        engine.clear_records();
    }
    inner.retained_snapshot = None;
    inner.retained_assessment_snapshot = None;
    inner.gsi.clear_ignored();
}

fn build_realtime_snapshot(inner: &RuntimeInner) -> CounterStrafingSnapshot {
    let mut snapshot = build_snapshot(inner);
    snapshot.shot_records = tail_records(snapshot.shot_records, REALTIME_RECORD_TAIL);
    snapshot
}

fn build_realtime_assessment_snapshot(inner: &RuntimeInner) -> CounterStrafingAssessmentSnapshot {
    let mut snapshot = build_assessment_snapshot(inner);
    snapshot.records = tail_records(snapshot.records, REALTIME_RECORD_TAIL);
    snapshot
}

fn normalized_locale(locale: &str) -> &'static str {
    if locale.eq_ignore_ascii_case("en-US") {
        "en-US"
    } else {
        "zh-CN"
    }
}

const WIDGET_IPC_TAIL: usize = 32;

fn tail_records<T: Clone>(records: Vec<T>, limit: usize) -> Vec<T> {
    if records.len() <= limit {
        records
    } else {
        records[records.len() - limit..].to_vec()
    }
}

fn build_gamebar_layout(
    inner: &RuntimeInner,
) -> crate::counter_strafing::types::GameBarWidgetLayout {
    let mut layout = gamebar_layout_from_settings(&inner.settings);
    layout.mode = HudLayoutMode::Panel;
    layout.canvas_width = inner.hud_layout.game_bar.design_width;
    layout.canvas_height = inner.hud_layout.game_bar.design_height;
    layout.modules =
        gamebar_modules_for_legacy_widget(&inner.hud_layout, inner.settings.game_bar_widget);
    layout.frames = crate::counter_strafing::hud_layout::gamebar_frames(&inner.hud_layout);
    layout.revision = inner.hud_layout.revision;
    if let Some(request) = inner.pending_gamebar_size_request.as_ref() {
        layout.resize_request_id = Some(request.request_id.clone());
        layout.requested_width = Some(request.width);
        layout.requested_height = Some(request.height);
    }
    layout
}

fn flush_gamebar_layout(queue: &ipc_server::IpcStreamQueue, layout: &GameBarWidgetLayout) {
    queue.push_layout(layout);
}

#[derive(Clone)]
struct GameBarRuntimePayload {
    assessment: CounterStrafingAssessmentSnapshot,
    shooting: ShootingHudIpcSnapshot,
    moving_crosshair: MovingCrosshairSnapshot,
    layout: GameBarWidgetLayout,
    analysis: Option<SharedInputAnalysis>,
    recoil_decor: RecoilHudDecor,
    air_decor: AirSyncHudDecor,
}

fn copy_gamebar_runtime_payload(inner: &RuntimeInner) -> GameBarRuntimePayload {
    let mut assessment = build_assessment_snapshot(inner);
    let any_listening = any_runtime_module_listening(inner);
    assessment.active = any_listening;
    assessment.listening = any_listening;
    assessment.records = tail_records(assessment.records, WIDGET_IPC_TAIL);

    let shooting_snap = build_snapshot(inner);
    let shooting = ShootingHudIpcSnapshot {
        listening: inner.counter_strafing_listening,
        shot_records: tail_records(shooting_snap.shot_records, WIDGET_IPC_TAIL),
        avg_error: shooting_snap.avg_error,
        stable_rate: shooting_snap.stable_rate,
        hud_show_stable_bars: shooting_snap.hud_show_stable_bars,
        hud_show_tap_markers: shooting_snap.hud_show_tap_markers,
        last_shot: shooting_snap.last_shot,
    };
    GameBarRuntimePayload {
        assessment,
        shooting,
        moving_crosshair: build_moving_crosshair_snapshot(inner),
        layout: build_gamebar_layout(inner),
        analysis: inner.input_analysis.clone(),
        recoil_decor: recoil_hud_decor(inner),
        air_decor: air_sync_hud_decor(inner),
    }
}

fn build_moving_crosshair_snapshot(inner: &RuntimeInner) -> MovingCrosshairSnapshot {
    inner.moving_crosshair.snapshot(
        &inner.settings,
        inner.counter_strafing_listening,
        inner.gsi.active_weapon_name(),
    )
}

fn assemble_gamebar_ipc_snapshot(payload: GameBarRuntimePayload) -> GameBarIpcSnapshot {
    let mut recoil_trace = payload
        .analysis
        .as_ref()
        .map(|analysis| analysis.recoil_snapshot_tail(REALTIME_RECOIL_TRACE_TAIL))
        .unwrap_or_default();
    apply_recoil_hud_decor(&mut recoil_trace, &payload.recoil_decor);
    let mut air_strafe_sync = payload
        .analysis
        .as_ref()
        .map(|analysis| {
            analysis.air_sync_snapshot_tail(win_input::qpc_secs(), REALTIME_AIR_SYNC_TAIL)
        })
        .unwrap_or_default();
    apply_air_sync_hud_decor(&mut air_strafe_sync, &payload.air_decor);
    GameBarIpcSnapshot {
        assessment: payload.assessment,
        shooting: Some(payload.shooting),
        recoil_trace: Some(recoil_trace),
        air_strafe_sync: Some(air_strafe_sync),
        moving_crosshair: Some(payload.moving_crosshair),
        layout: payload.layout,
    }
}

#[cfg(test)]
mod binding_capture_event_tests {
    use super::*;
    use crate::counter_strafing::types::WheelDirection;

    fn event(kind: RawInputKind, time_secs: f64) -> RawInputEvent {
        RawInputEvent { kind, time_secs }
    }

    #[test]
    fn ignores_events_that_were_already_in_the_queue() {
        let started_at = 10.0;
        let queued = event(
            RawInputKind::Key {
                vk: 0x20,
                is_down: true,
            },
            9.99,
        );
        assert!(binding_from_capture_event(queued, started_at).is_none());
    }

    #[test]
    fn ignores_the_left_click_that_started_capture() {
        let started_at = 10.0;
        let click = event(
            RawInputKind::MouseButton {
                button: 0,
                is_down: true,
            },
            10.05,
        );
        assert!(binding_from_capture_event(click, started_at).is_none());
    }

    #[test]
    fn accepts_the_next_key_or_wheel_after_capture_starts() {
        let started_at = 10.0;
        let key = event(
            RawInputKind::Key {
                vk: 0x20,
                is_down: true,
            },
            10.2,
        );
        let wheel = event(
            RawInputKind::Wheel {
                direction: WheelDirection::Down,
            },
            10.2,
        );
        assert_eq!(
            binding_from_capture_event(key, started_at),
            Some(InputBinding::keyboard(0x20, "Space"))
        );
        assert_eq!(
            binding_from_capture_event(wheel, started_at),
            Some(InputBinding::wheel(WheelDirection::Down, "滚轮下"))
        );
    }

    #[test]
    fn ignores_key_up_and_mouse_move() {
        let started_at = 10.0;
        let key_up = event(
            RawInputKind::Key {
                vk: 0x20,
                is_down: false,
            },
            10.2,
        );
        let move_event = event(RawInputKind::MouseMove { dx: 3, dy: -1 }, 10.2);
        assert!(binding_from_capture_event(key_up, started_at).is_none());
        assert!(binding_from_capture_event(move_event, started_at).is_none());
    }

    #[test]
    fn collect_raw_event_batch_exits_immediately_when_stop_flag_is_set() {
        let (tx, rx) = crossbeam_channel::bounded(8);
        let first = event(
            RawInputKind::Key {
                vk: 0x20,
                is_down: true,
            },
            1.0,
        );
        for index in 0..6 {
            tx.send(event(
                RawInputKind::Key {
                    vk: 0x41,
                    is_down: true,
                },
                1.1 + index as f64,
            ))
            .unwrap();
        }
        let stop_flag = AtomicBool::new(true);
        let mut raw_batch = Vec::new();
        collect_raw_event_batch(
            &rx,
            first,
            &stop_flag,
            &mut raw_batch,
            512,
            Duration::from_millis(50),
        );
        assert_eq!(raw_batch.len(), 1);
        assert_eq!(rx.len(), 6);
    }
}
