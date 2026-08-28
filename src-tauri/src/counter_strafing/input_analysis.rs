use crate::counter_strafing::thread_join::lock_with_timeout;
use crate::counter_strafing::types::{
    default_hud_background_color, default_recoil_trace_stroke_color,
    default_recoil_trace_stroke_width, AirStrafeDirectionState, AirStrafeSyncRecord,
    AirStrafeSyncSnapshot, CounterStrafingSettings, InputBinding, RawInputEvent, RawInputKind,
    RecoilShotConfirmationMode, RecoilTraceRecord, RecoilTraceSnapshot, RecoilTrimReason,
    TracePoint,
};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const RECOIL_BIN_SECS: f64 = 0.002;
const RECOIL_POINTS: usize = 128;
const RECOIL_MAX_DURATION_SECS: f64 = 10.0;
const RECOIL_HISTORY_LIMIT: usize = 100;
const RECOIL_FINISH_DELAY_SECS: f64 = 0.080;
const RECOIL_CHANGEPOINT_COSINE: f64 = 0.25;
const RECOIL_BASIC_TAIL_MAX_SECS: f64 = 0.150;
const RECOIL_BASIC_BODY_MIN_BINS: usize = 10;
const ANALYSIS_LOCK_SLICE: Duration = Duration::from_millis(1);
const EVENT_LOCK_CHUNK: usize = 32;
const SNAPSHOT_LOCK_WAIT: Duration = Duration::from_millis(80);
const CONTEXT_LOCK_WAIT: Duration = Duration::from_millis(20);
const AIR_BIN_SECS: f64 = 0.008;
const AIR_TURN_WINDOW_BINS: usize = 3;
const AIR_HISTORY_LIMIT: usize = 100;
const AIR_MIN_COVERAGE: f64 = 0.15;
const AIR_MIN_VALID_SECS: f64 = 0.1;
const AIR_SYNC_MODEL_VERSION: u32 = 2;

#[derive(Debug, Clone, Default)]
pub struct InputAnalysisContext {
    pub allowed: bool,
    pub recoil_allowed: bool,
    pub input_only: bool,
}

#[derive(Debug, Clone)]
pub struct AmmoDropObservation {
    pub seq: u64,
    pub weapon_name: String,
    pub previous_ammo: i64,
    pub ammo: i64,
    pub interval_start_secs: f64,
    pub interval_end_secs: f64,
}

#[derive(Debug, Clone, Copy, Default)]
struct RecoilBin {
    dx: f64,
    dy: f64,
}

impl RecoilBin {
    fn magnitude(self) -> f64 {
        (self.dx * self.dx + self.dy * self.dy).sqrt()
    }
}

struct ActiveRecoil {
    started_at: f64,
    last_event_at: f64,
    input_only: bool,
    bins: Vec<RecoilBin>,
    invalid_reason: Option<String>,
    released_at: Option<f64>,
    pending_finish_at: Option<f64>,
    ammo_drops: Vec<AmmoDropObservation>,
}

impl ActiveRecoil {
    fn new(time_secs: f64, context: &InputAnalysisContext) -> Self {
        Self {
            started_at: time_secs,
            last_event_at: time_secs,
            input_only: context.input_only,
            bins: vec![RecoilBin::default()],
            invalid_reason: None,
            released_at: None,
            pending_finish_at: None,
            ammo_drops: Vec::new(),
        }
    }

    fn add_move(&mut self, time_secs: f64, dx: i32, dy: i32) {
        let elapsed = (time_secs - self.started_at).max(0.0);
        let bin_index = (elapsed / RECOIL_BIN_SECS).floor() as usize;
        if bin_index >= (RECOIL_MAX_DURATION_SECS / RECOIL_BIN_SECS) as usize {
            self.invalid_reason = Some("输入段超时".to_string());
            return;
        }
        if self.bins.len() <= bin_index {
            self.bins.resize(bin_index + 1, RecoilBin::default());
        }
        self.bins[bin_index].dx += dx as f64;
        self.bins[bin_index].dy += dy as f64;
        self.last_event_at = time_secs;
    }

    fn observe_ammo_drops(&mut self, drops: &[AmmoDropObservation]) {
        for drop in drops {
            if drop.ammo >= drop.previous_ammo || drop.weapon_name.is_empty() {
                continue;
            }
            if drop.interval_end_secs < self.started_at {
                continue;
            }
            if self.ammo_drops.last().is_some_and(|previous| {
                previous.seq == drop.seq || previous.weapon_name != drop.weapon_name
            }) {
                continue;
            }
            self.ammo_drops.push(drop.clone());
        }
    }
}

struct RecoilAnalyzer {
    enabled: bool,
    context_allowed: bool,
    fire_binding: InputBinding,
    active: Option<ActiveRecoil>,
    history: VecDeque<RecoilTraceRecord>,
    last_trace: Option<RecoilTraceRecord>,
    invalid_reason: Option<String>,
    dropped_input_events: u64,
    revision: u64,
}

impl RecoilAnalyzer {
    fn new(settings: &CounterStrafingSettings) -> Self {
        Self {
            enabled: false,
            context_allowed: false,
            fire_binding: settings.key_map.fire.clone(),
            active: None,
            history: VecDeque::with_capacity(RECOIL_HISTORY_LIMIT),
            last_trace: None,
            invalid_reason: None,
            dropped_input_events: 0,
            revision: 0,
        }
    }

    fn update_settings(&mut self, settings: &CounterStrafingSettings) {
        self.fire_binding = settings.key_map.fire.clone();
        self.revision = self.revision.wrapping_add(1);
    }

    fn set_enabled(&mut self, enabled: bool) {
        if self.enabled == enabled {
            return;
        }
        self.enabled = enabled;
        if !enabled {
            self.active = None;
        }
        self.revision = self.revision.wrapping_add(1);
    }

    fn input_dropped(&mut self, dropped_total: u64) {
        if dropped_total == self.dropped_input_events {
            return;
        }
        self.dropped_input_events = dropped_total;
        if let Some(active) = self.active.as_mut() {
            active.invalid_reason = Some("原始输入队列溢出".to_string());
        }
        self.invalid_reason = Some("原始输入队列溢出，当前样本已失效".to_string());
        self.revision = self.revision.wrapping_add(1);
    }

    fn handle_event(&mut self, event: RawInputEvent, context: &InputAnalysisContext) {
        if !self.enabled {
            return;
        }
        self.set_context_allowed(context.recoil_allowed);

        if event_matches_binding(event, &self.fire_binding) {
            let is_down = event_is_down(event).unwrap_or(true);
            if is_down {
                if self
                    .active
                    .as_ref()
                    .is_some_and(|active| active.released_at.is_some())
                {
                    if let Some(released_at) =
                        self.active.as_ref().and_then(|active| active.released_at)
                    {
                        self.finish(released_at);
                    }
                } else if self.active.is_some() {
                    self.discard_active("Missing fire-button release; trace discarded");
                }
                if context.recoil_allowed && self.active.is_none() {
                    self.active = Some(ActiveRecoil::new(event.time_secs, context));
                    self.invalid_reason = None;
                    self.revision = self.revision.wrapping_add(1);
                }
            } else if let Some(active) = self.active.as_mut() {
                if active.released_at.is_none() {
                    active.released_at = Some(event.time_secs);
                    active.pending_finish_at = Some(event.time_secs + RECOIL_FINISH_DELAY_SECS);
                    self.revision = self.revision.wrapping_add(1);
                }
            }
            return;
        }

        if let RawInputKind::MouseMove { dx, dy } = event.kind {
            if let Some(active) = self.active.as_mut() {
                active.add_move(event.time_secs, dx, dy);
                self.revision = self.revision.wrapping_add(1);
            }
        }
    }

    fn set_context_allowed(&mut self, allowed: bool) -> bool {
        if self.context_allowed == allowed {
            return false;
        }
        self.context_allowed = allowed;
        self.revision = self.revision.wrapping_add(1);
        true
    }

    fn observe_ammo_drops(&mut self, drops: &[AmmoDropObservation]) {
        if drops.is_empty() {
            return;
        }
        if let Some(active) = self.active.as_mut() {
            active.observe_ammo_drops(drops);
            self.revision = self.revision.wrapping_add(1);
        }
    }

    fn tick(&mut self, now: f64, context: &InputAnalysisContext) {
        self.set_context_allowed(context.recoil_allowed);
        if self.active.as_ref().is_some_and(|active| {
            !now.is_finite() || now - active.started_at >= RECOIL_MAX_DURATION_SECS
        }) {
            self.discard_active("Fire button held for over 10 seconds; trace discarded");
            return;
        }
        if let Some(pending_finish_at) = self
            .active
            .as_ref()
            .and_then(|active| active.pending_finish_at)
        {
            if now >= pending_finish_at {
                if let Some(released_at) =
                    self.active.as_ref().and_then(|active| active.released_at)
                {
                    self.finish(released_at);
                }
            }
        }
    }

    fn finish(&mut self, ended_at: f64) {
        let Some(active) = self.active.take() else {
            return;
        };
        let elapsed = ended_at - active.started_at;
        if !ended_at.is_finite() || elapsed < 0.0 || elapsed >= RECOIL_MAX_DURATION_SECS {
            self.invalid_reason =
                Some("Fire button held for over 10 seconds; trace discarded".to_string());
            self.revision = self.revision.wrapping_add(1);
            return;
        }
        let raw_duration = elapsed.max(RECOIL_BIN_SECS).min(RECOIL_MAX_DURATION_SECS);
        if let Some(reason) = active.invalid_reason {
            self.invalid_reason = Some(reason);
            self.revision = self.revision.wrapping_add(1);
            return;
        }

        let trimmed = trim_recoil_segment(
            &active.bins,
            active.started_at,
            ended_at,
            active.input_only,
            &active.ammo_drops,
        );
        if trimmed.dry_fire {
            self.invalid_reason = Some("未检测到弹药下降，已忽略干火输入段".to_string());
            self.revision = self.revision.wrapping_add(1);
            return;
        }
        let duration = trimmed
            .duration_secs
            .max(RECOIL_BIN_SECS)
            .min(RECOIL_MAX_DURATION_SECS);
        let points = resample_recoil(&trimmed.bins, duration);
        let Some(last) = points.last().copied() else {
            self.invalid_reason = Some("输入段没有可用鼠标位移".to_string());
            self.revision = self.revision.wrapping_add(1);
            return;
        };
        let timestamp_ms = unix_ms().max(
            self.last_trace
                .as_ref()
                .map(|record| record.timestamp_ms.saturating_add(1))
                .unwrap_or(0),
        );
        let record = RecoilTraceRecord {
            timestamp_ms,
            duration_ms: duration * 1000.0,
            input_only: active.input_only,
            points,
            total_x: last.x,
            total_y: last.y,
            raw_duration_ms: raw_duration * 1000.0,
            trimmed_tail_ms: trimmed.trimmed_tail_secs * 1000.0,
            trim_reason: trimmed.trim_reason,
            shot_confirmation_mode: trimmed.shot_confirmation_mode,
        };
        self.last_trace = Some(record.clone());
        self.history.push_back(record);
        while self.history.len() > RECOIL_HISTORY_LIMIT {
            self.history.pop_front();
        }
        self.invalid_reason = None;
        self.revision = self.revision.wrapping_add(1);
    }

    fn discard_active(&mut self, reason: &str) {
        self.active = None;
        self.invalid_reason = Some(reason.to_string());
        self.revision = self.revision.wrapping_add(1);
    }

    fn clear(&mut self) {
        self.active = None;
        self.history.clear();
        self.last_trace = None;
        self.invalid_reason = None;
        self.revision = self.revision.wrapping_add(1);
    }

    fn snapshot(&self, history_limit: usize) -> RecoilTraceSnapshot {
        let live_trace = self.active.as_ref().map(|active| {
            let duration = (active.last_event_at - active.started_at).max(RECOIL_BIN_SECS);
            let points = resample_recoil(&active.bins, duration);
            let last = points.last().copied().unwrap_or_default();
            RecoilTraceRecord {
                timestamp_ms: unix_ms(),
                duration_ms: duration * 1000.0,
                input_only: active.input_only,
                points,
                total_x: last.x,
                total_y: last.y,
                raw_duration_ms: duration * 1000.0,
                trimmed_tail_ms: 0.0,
                trim_reason: RecoilTrimReason::None,
                shot_confirmation_mode: RecoilShotConfirmationMode::None,
            }
        });
        let samples: Vec<&RecoilTraceRecord> = self.history.iter().collect();
        let (average_trace, horizontal_dispersion, vertical_compensation, repeatability) =
            recoil_group_stats(&samples);

        RecoilTraceSnapshot {
            revision: self.revision,
            listening: self.enabled,
            active: self.active.is_some(),
            context_allowed: self.context_allowed,
            input_only: self
                .active
                .as_ref()
                .map(|active| active.input_only)
                .or_else(|| self.last_trace.as_ref().map(|record| record.input_only))
                .unwrap_or(true),
            sample_valid: self.invalid_reason.is_none(),
            invalid_reason: self.invalid_reason.clone(),
            dropped_input_events: self.dropped_input_events,
            input_diagnostics: Default::default(),
            hud_visible: false,
            hud_locked: false,
            hud_opacity: 1.0,
            hud_background_color: default_hud_background_color(),
            counts_per_pixel: 10.0,
            stroke_width: default_recoil_trace_stroke_width(),
            stroke_color: default_recoil_trace_stroke_color(),
            live_trace,
            last_trace: self.last_trace.clone(),
            average_trace: (samples.len() >= 3)
                .then_some(average_trace)
                .unwrap_or_default(),
            session_sample_count: self.history.len(),
            horizontal_dispersion,
            vertical_compensation,
            repeatability,
            recent_traces: self
                .history
                .iter()
                .skip(self.history.len().saturating_sub(history_limit))
                .cloned()
                .collect(),
        }
    }
}

#[derive(Clone, Copy, Default)]
struct AirTurnBin {
    dx: i64,
    first_left_at: Option<f64>,
    first_right_at: Option<f64>,
}

#[derive(Clone, Copy)]
struct PendingAirSwitch {
    direction: i8,
    turn_started_at: f64,
}

struct ActiveAirSync {
    started_at: f64,
    next_bin_at: f64,
    ends_at: f64,
    input_only: bool,
    a_down: bool,
    d_down: bool,
    mouse_dx: i64,
    mouse_first_left_at: Option<f64>,
    mouse_first_right_at: Option<f64>,
    turn_bins: VecDeque<AirTurnBin>,
    filtered_direction: i8,
    last_turn_direction: i8,
    last_turn_started_at: Option<f64>,
    exclusive_key_direction: i8,
    exclusive_key_acquired_at: Option<f64>,
    matched_secs: f64,
    valid_turn_secs: f64,
    opposed_secs: f64,
    overlap_secs: f64,
    dead_air_secs: f64,
    direction_state: AirStrafeDirectionState,
    pending_switch: Option<PendingAirSwitch>,
    pending_accel: bool,
    accel_count: u32,
    switch_offsets: Vec<f64>,
    missed_switch_count: u32,
    invalid_reason: Option<String>,
}

struct AirSyncAnalyzer {
    enabled: bool,
    context_allowed: bool,
    left_binding: InputBinding,
    right_binding: InputBinding,
    jump_primary: InputBinding,
    jump_secondary: InputBinding,
    window_secs: f64,
    noise_threshold: i64,
    keys_a_down: bool,
    keys_d_down: bool,
    active: Option<ActiveAirSync>,
    history: VecDeque<AirStrafeSyncRecord>,
    last_record: Option<AirStrafeSyncRecord>,
    dropped_input_events: u64,
    revision: u64,
}

impl AirSyncAnalyzer {
    fn new(settings: &CounterStrafingSettings) -> Self {
        Self {
            enabled: false,
            context_allowed: false,
            left_binding: settings.key_map.left.clone(),
            right_binding: settings.key_map.right.clone(),
            jump_primary: settings.key_map.jump_primary.clone(),
            jump_secondary: settings.key_map.jump_secondary.clone(),
            window_secs: (settings.air_sync_window_ms / 1000.0).clamp(0.2, 2.0),
            noise_threshold: settings.air_sync_noise_threshold.max(2) as i64,
            keys_a_down: false,
            keys_d_down: false,
            active: None,
            history: VecDeque::with_capacity(AIR_HISTORY_LIMIT),
            last_record: None,
            dropped_input_events: 0,
            revision: 0,
        }
    }

    fn update_settings(&mut self, settings: &CounterStrafingSettings) {
        self.left_binding = settings.key_map.left.clone();
        self.right_binding = settings.key_map.right.clone();
        self.jump_primary = settings.key_map.jump_primary.clone();
        self.jump_secondary = settings.key_map.jump_secondary.clone();
        self.window_secs = (settings.air_sync_window_ms / 1000.0).clamp(0.2, 2.0);
        self.noise_threshold = settings.air_sync_noise_threshold.max(2) as i64;
        self.revision = self.revision.wrapping_add(1);
    }

    fn set_enabled(&mut self, enabled: bool) {
        if self.enabled == enabled {
            return;
        }
        self.enabled = enabled;
        if !enabled {
            self.active = None;
            self.keys_a_down = false;
            self.keys_d_down = false;
        }
        self.revision = self.revision.wrapping_add(1);
    }

    fn input_dropped(&mut self, dropped_total: u64) {
        if dropped_total == self.dropped_input_events {
            return;
        }
        self.dropped_input_events = dropped_total;
        if let Some(active) = self.active.as_mut() {
            active.invalid_reason = Some("原始输入队列溢出".to_string());
        }
        self.revision = self.revision.wrapping_add(1);
    }

    fn handle_event(&mut self, event: RawInputEvent, context: &InputAnalysisContext) {
        if !self.enabled {
            return;
        }
        self.set_context_allowed(context.allowed);
        self.advance_to(event.time_secs);

        if let Some(is_down) = binding_state(event, &self.left_binding) {
            self.keys_a_down = is_down;
            if let Some(active) = self.active.as_mut() {
                active.a_down = is_down;
                update_air_key_timing(active, event.time_secs);
            }
        }
        if let Some(is_down) = binding_state(event, &self.right_binding) {
            self.keys_d_down = is_down;
            if let Some(active) = self.active.as_mut() {
                active.d_down = is_down;
                update_air_key_timing(active, event.time_secs);
            }
        }

        if event_matches_binding(event, &self.jump_primary)
            || event_matches_binding(event, &self.jump_secondary)
        {
            if context.allowed && event_is_down(event).unwrap_or(true) && self.active.is_none() {
                self.active = Some(ActiveAirSync {
                    started_at: event.time_secs,
                    next_bin_at: event.time_secs + AIR_BIN_SECS,
                    ends_at: event.time_secs + self.window_secs,
                    input_only: context.input_only,
                    a_down: self.keys_a_down,
                    d_down: self.keys_d_down,
                    mouse_dx: 0,
                    mouse_first_left_at: None,
                    mouse_first_right_at: None,
                    turn_bins: VecDeque::with_capacity(AIR_TURN_WINDOW_BINS),
                    filtered_direction: 0,
                    last_turn_direction: 0,
                    last_turn_started_at: None,
                    exclusive_key_direction: exclusive_air_key_direction(
                        self.keys_a_down,
                        self.keys_d_down,
                    ),
                    exclusive_key_acquired_at: exclusive_air_key_direction(
                        self.keys_a_down,
                        self.keys_d_down,
                    )
                    .ne(&0)
                    .then_some(event.time_secs),
                    matched_secs: 0.0,
                    valid_turn_secs: 0.0,
                    opposed_secs: 0.0,
                    overlap_secs: 0.0,
                    dead_air_secs: 0.0,
                    direction_state: AirStrafeDirectionState::BelowThreshold,
                    pending_switch: None,
                    pending_accel: false,
                    accel_count: 0,
                    switch_offsets: Vec::with_capacity(16),
                    missed_switch_count: 0,
                    invalid_reason: None,
                });
                self.revision = self.revision.wrapping_add(1);
            }
            return;
        }

        if let RawInputKind::MouseMove { dx, .. } = event.kind {
            if let Some(active) = self.active.as_mut() {
                active.mouse_dx = active.mouse_dx.saturating_add(dx as i64);
                if dx < 0 && active.mouse_first_left_at.is_none() {
                    active.mouse_first_left_at = Some(event.time_secs);
                } else if dx > 0 && active.mouse_first_right_at.is_none() {
                    active.mouse_first_right_at = Some(event.time_secs);
                }
            }
        }
    }

    fn advance_to(&mut self, now: f64) {
        let Some(active) = self.active.as_mut() else {
            return;
        };
        if !now.is_finite() || now + f64::EPSILON < active.started_at {
            active.invalid_reason = Some("Invalid input timestamp".to_string());
            self.finish_active();
            return;
        }
        let target = now.min(active.ends_at);
        let pending_bins = if active.next_bin_at <= target + f64::EPSILON {
            (((target - active.next_bin_at) / AIR_BIN_SECS).floor() as usize).saturating_add(1)
        } else {
            0
        };
        if pending_bins > 256 {
            active.invalid_reason = Some("Input time span exceeded the scoring window".to_string());
            self.finish_active();
            return;
        }
        for _ in 0..pending_bins {
            score_air_bin(
                active,
                AIR_BIN_SECS,
                active.next_bin_at,
                self.noise_threshold,
            );
            active.next_bin_at += AIR_BIN_SECS;
            self.revision = self.revision.wrapping_add(1);
        }
        if now >= active.ends_at {
            let last_full_bin = active.next_bin_at - AIR_BIN_SECS;
            let remainder = (active.ends_at - last_full_bin).clamp(0.0, AIR_BIN_SECS);
            if remainder > 0.000_001 {
                score_air_bin(active, remainder, active.ends_at, self.noise_threshold);
            }
            self.finish_active();
        }
    }

    fn finish_active(&mut self) {
        let Some(mut active) = self.active.take() else {
            return;
        };
        if active.pending_switch.take().is_some() {
            active.missed_switch_count = active.missed_switch_count.saturating_add(1);
        }
        let duration_secs = (active.ends_at - active.started_at).max(AIR_BIN_SECS);
        let coordination = ratio_or_zero(active.matched_secs, active.valid_turn_secs);
        let coverage = ratio_or_zero(active.valid_turn_secs, duration_secs);
        let sync = ratio_or_zero(active.matched_secs, duration_secs);
        let rated = active.invalid_reason.is_none()
            && coverage >= AIR_MIN_COVERAGE
            && active.valid_turn_secs >= AIR_MIN_VALID_SECS;
        let invalid_reason = active.invalid_reason;
        let switch_sample_count = active.switch_offsets.len() as u32;
        let switch_error_ms = if active.switch_offsets.is_empty() {
            0.0
        } else {
            active
                .switch_offsets
                .iter()
                .map(|offset| offset.abs())
                .sum::<f64>()
                * 1000.0
                / active.switch_offsets.len() as f64
        };
        let switch_offset_ms = if active.switch_offsets.is_empty() {
            0.0
        } else {
            active.switch_offsets.iter().sum::<f64>() * 1000.0 / active.switch_offsets.len() as f64
        };
        let timestamp_ms = unix_ms().max(
            self.last_record
                .as_ref()
                .map(|record| record.timestamp_ms.saturating_add(1))
                .unwrap_or(0),
        );
        let record = AirStrafeSyncRecord {
            model_version: AIR_SYNC_MODEL_VERSION,
            timestamp_ms,
            duration_ms: duration_secs * 1000.0,
            sync_rate: sync,
            coordination_rate: coordination,
            coverage_rate: coverage,
            opposed_rate: ratio_or_zero(active.opposed_secs, duration_secs),
            overlap_rate: ratio_or_zero(active.overlap_secs, duration_secs),
            dead_air_rate: ratio_or_zero(active.dead_air_secs, duration_secs),
            valid_turn_ms: active.valid_turn_secs * 1000.0,
            matched_ms: active.matched_secs * 1000.0,
            accel_count: active.accel_count,
            switch_error_ms,
            switch_offset_ms,
            switch_sample_count,
            missed_switch_count: active.missed_switch_count,
            rated,
            invalid_reason,
            input_only: active.input_only,
        };
        self.last_record = Some(record.clone());
        self.history.push_back(record);
        while self.history.len() > AIR_HISTORY_LIMIT {
            self.history.pop_front();
        }
        self.revision = self.revision.wrapping_add(1);
    }

    fn set_context_allowed(&mut self, allowed: bool) -> bool {
        if self.context_allowed == allowed {
            return false;
        }
        self.context_allowed = allowed;
        self.revision = self.revision.wrapping_add(1);
        true
    }

    fn tick(&mut self, now: f64, context: &InputAnalysisContext) {
        self.set_context_allowed(context.allowed);
        self.advance_to(now);
    }

    fn clear(&mut self) {
        self.active = None;
        self.history.clear();
        self.last_record = None;
        self.revision = self.revision.wrapping_add(1);
    }

    fn snapshot(&self, now: f64, history_limit: usize) -> AirStrafeSyncSnapshot {
        let (active, input_only, sync, coordination, coverage, elapsed, direction) = self
            .active
            .as_ref()
            .map(|active| {
                let elapsed = (now - active.started_at).clamp(0.0, self.window_secs);
                let elapsed_denominator = elapsed.max(AIR_BIN_SECS).min(self.window_secs);
                (
                    true,
                    active.input_only,
                    active.matched_secs / elapsed_denominator,
                    ratio_or_zero(active.matched_secs, active.valid_turn_secs),
                    active.valid_turn_secs / elapsed_denominator,
                    elapsed * 1000.0,
                    active.direction_state,
                )
            })
            .unwrap_or_else(|| {
                let record = self.last_record.as_ref();
                (
                    false,
                    record.map(|value| value.input_only).unwrap_or(true),
                    record.map(|value| value.sync_rate).unwrap_or(0.0),
                    record.map(|value| value.coordination_rate).unwrap_or(0.0),
                    record.map(|value| value.coverage_rate).unwrap_or(0.0),
                    0.0,
                    AirStrafeDirectionState::Idle,
                )
            });
        let rated: Vec<&AirStrafeSyncRecord> =
            self.history.iter().filter(|record| record.rated).collect();
        let total_duration: f64 = rated.iter().map(|record| record.duration_ms).sum();
        let total_matched: f64 = rated.iter().map(|record| record.matched_ms).sum();
        let total_valid_turn: f64 = rated.iter().map(|record| record.valid_turn_ms).sum();
        AirStrafeSyncSnapshot {
            model_version: AIR_SYNC_MODEL_VERSION,
            revision: self.revision,
            listening: self.enabled,
            active,
            context_allowed: self.context_allowed,
            input_only,
            current_sync_rate: sync.clamp(0.0, 1.0),
            current_coordination_rate: coordination.clamp(0.0, 1.0),
            current_coverage_rate: coverage.clamp(0.0, 1.0),
            current_accel_count: self
                .active
                .as_ref()
                .map(|active| active.accel_count)
                .or_else(|| self.last_record.as_ref().map(|record| record.accel_count))
                .unwrap_or(0),
            elapsed_ms: elapsed,
            inferred_window_ms: self.window_secs * 1000.0,
            direction_state: direction,
            last_record: self.last_record.clone(),
            session_sync_rate: ratio_or_zero(total_matched, total_duration),
            session_coordination_rate: ratio_or_zero(total_matched, total_valid_turn),
            session_coverage_rate: ratio_or_zero(total_valid_turn, total_duration),
            session_accel_count: rated.iter().map(|record| record.accel_count).sum(),
            valid_jump_count: rated.len(),
            dropped_input_events: self.dropped_input_events,
            input_diagnostics: Default::default(),
            hud_visible: false,
            hud_locked: false,
            hud_opacity: 1.0,
            hud_background_color: default_hud_background_color(),
            recent_records: self
                .history
                .iter()
                .skip(self.history.len().saturating_sub(history_limit))
                .cloned()
                .collect(),
            left_key_label: "A".to_string(),
            right_key_label: "D".to_string(),
        }
    }
}

/// Runtime-facing analysis state. Recoil and air-sync deliberately use different locks so
/// their recording, statistics and snapshots remain independent while sharing Raw Input.
/// `*_enabled` atomics are the stop gate: disable is instant even when a batch holds the mutex.
#[derive(Clone)]
pub struct SharedInputAnalysis {
    recoil: Arc<Mutex<RecoilAnalyzer>>,
    air_sync: Arc<Mutex<AirSyncAnalyzer>>,
    recoil_enabled: Arc<AtomicBool>,
    air_sync_enabled: Arc<AtomicBool>,
}

impl SharedInputAnalysis {
    pub fn new(settings: &CounterStrafingSettings) -> Self {
        let this = Self {
            recoil: Arc::new(Mutex::new(RecoilAnalyzer::new(settings))),
            air_sync: Arc::new(Mutex::new(AirSyncAnalyzer::new(settings))),
            recoil_enabled: Arc::new(AtomicBool::new(false)),
            air_sync_enabled: Arc::new(AtomicBool::new(false)),
        };
        #[cfg(test)]
        {
            this.set_recoil_enabled(true);
            this.set_air_sync_enabled(true);
        }
        this
    }

    pub fn update_settings(&self, settings: &CounterStrafingSettings) {
        if let Some(mut recoil) =
            lock_with_timeout(&self.recoil, CONTEXT_LOCK_WAIT, ANALYSIS_LOCK_SLICE)
        {
            recoil.update_settings(settings);
        }
        if let Some(mut air_sync) =
            lock_with_timeout(&self.air_sync, CONTEXT_LOCK_WAIT, ANALYSIS_LOCK_SLICE)
        {
            air_sync.update_settings(settings);
        }
    }

    pub fn apply_context(&self, context: &InputAnalysisContext) -> (bool, bool) {
        let recoil_changed =
            lock_with_timeout(&self.recoil, CONTEXT_LOCK_WAIT, ANALYSIS_LOCK_SLICE)
                .map(|mut recoil| recoil.set_context_allowed(context.recoil_allowed))
                .unwrap_or(false);
        let air_sync_changed =
            lock_with_timeout(&self.air_sync, CONTEXT_LOCK_WAIT, ANALYSIS_LOCK_SLICE)
                .map(|mut air_sync| air_sync.set_context_allowed(context.allowed))
                .unwrap_or(false);
        (recoil_changed, air_sync_changed)
    }

    pub fn set_recoil_enabled(&self, enabled: bool) {
        self.recoil_enabled.store(enabled, Ordering::Release);
        if let Some(mut recoil) =
            lock_with_timeout(&self.recoil, SNAPSHOT_LOCK_WAIT, ANALYSIS_LOCK_SLICE)
        {
            recoil.set_enabled(enabled);
        }
    }

    pub fn set_air_sync_enabled(&self, enabled: bool) {
        self.air_sync_enabled.store(enabled, Ordering::Release);
        if let Some(mut air_sync) =
            lock_with_timeout(&self.air_sync, SNAPSHOT_LOCK_WAIT, ANALYSIS_LOCK_SLICE)
        {
            air_sync.set_enabled(enabled);
        }
    }

    pub fn try_set_recoil_enabled(&self, enabled: bool, timeout: Duration) -> Result<(), String> {
        self.recoil_enabled.store(enabled, Ordering::Release);
        if let Some(mut recoil) = lock_with_timeout(&self.recoil, timeout, ANALYSIS_LOCK_SLICE) {
            recoil.set_enabled(enabled);
        }
        Ok(())
    }

    pub fn try_set_air_sync_enabled(&self, enabled: bool, timeout: Duration) -> Result<(), String> {
        self.air_sync_enabled.store(enabled, Ordering::Release);
        if let Some(mut air_sync) = lock_with_timeout(&self.air_sync, timeout, ANALYSIS_LOCK_SLICE)
        {
            air_sync.set_enabled(enabled);
        }
        Ok(())
    }

    fn sync_recoil_gate(&self, recoil: &mut RecoilAnalyzer) -> bool {
        let enabled = self.recoil_enabled.load(Ordering::Acquire);
        if recoil.enabled != enabled {
            recoil.set_enabled(enabled);
        }
        enabled
    }

    fn sync_air_sync_gate(&self, air_sync: &mut AirSyncAnalyzer) -> bool {
        let enabled = self.air_sync_enabled.load(Ordering::Acquire);
        if air_sync.enabled != enabled {
            air_sync.set_enabled(enabled);
        }
        enabled
    }

    pub fn observe_ammo_drops(&self, drops: &[AmmoDropObservation]) {
        if drops.is_empty() || !self.recoil_enabled.load(Ordering::Acquire) {
            return;
        }
        if let Some(mut recoil) =
            lock_with_timeout(&self.recoil, CONTEXT_LOCK_WAIT, ANALYSIS_LOCK_SLICE)
        {
            if self.sync_recoil_gate(&mut recoil) {
                recoil.observe_ammo_drops(drops);
            }
        }
    }

    pub fn handle_recoil_events(
        &self,
        events: &[RawInputEvent],
        context: &InputAnalysisContext,
        dropped_total: u64,
    ) -> bool {
        if events.is_empty() || !self.recoil_enabled.load(Ordering::Acquire) {
            return false;
        }
        let mut changed = false;
        for chunk in events.chunks(EVENT_LOCK_CHUNK) {
            if !self.recoil_enabled.load(Ordering::Acquire) {
                break;
            }
            let mut recoil = self.recoil.lock().unwrap();
            if !self.sync_recoil_gate(&mut recoil) {
                break;
            }
            let previous_revision = recoil.revision;
            recoil.input_dropped(dropped_total);
            for event in chunk {
                recoil.handle_event(*event, context);
            }
            changed |= recoil.revision != previous_revision;
        }
        changed
    }

    pub fn handle_air_sync_events(
        &self,
        events: &[RawInputEvent],
        context: &InputAnalysisContext,
        dropped_total: u64,
    ) -> bool {
        if events.is_empty() || !self.air_sync_enabled.load(Ordering::Acquire) {
            return false;
        }
        let mut changed = false;
        for chunk in events.chunks(EVENT_LOCK_CHUNK) {
            if !self.air_sync_enabled.load(Ordering::Acquire) {
                break;
            }
            let mut air_sync = self.air_sync.lock().unwrap();
            if !self.sync_air_sync_gate(&mut air_sync) {
                break;
            }
            let previous_revision = air_sync.revision;
            air_sync.input_dropped(dropped_total);
            for event in chunk {
                air_sync.handle_event(*event, context);
            }
            changed |= air_sync.revision != previous_revision;
        }
        changed
    }

    pub fn tick_recoil(&self, now: f64, context: &InputAnalysisContext, dropped_total: u64) {
        if !self.recoil_enabled.load(Ordering::Acquire) {
            return;
        }
        if let Some(mut recoil) =
            lock_with_timeout(&self.recoil, CONTEXT_LOCK_WAIT, ANALYSIS_LOCK_SLICE)
        {
            if self.sync_recoil_gate(&mut recoil) {
                recoil.input_dropped(dropped_total);
                recoil.tick(now, context);
            }
        }
    }

    pub fn tick_air_sync(&self, now: f64, context: &InputAnalysisContext, dropped_total: u64) {
        if !self.air_sync_enabled.load(Ordering::Acquire) {
            return;
        }
        if let Some(mut air_sync) =
            lock_with_timeout(&self.air_sync, CONTEXT_LOCK_WAIT, ANALYSIS_LOCK_SLICE)
        {
            if self.sync_air_sync_gate(&mut air_sync) {
                air_sync.input_dropped(dropped_total);
                air_sync.tick(now, context);
            }
        }
    }

    fn recoil_snapshot_with_limit(&self, limit: usize) -> RecoilTraceSnapshot {
        let listening = self.recoil_enabled.load(Ordering::Acquire);
        let Some(mut recoil) =
            lock_with_timeout(&self.recoil, SNAPSHOT_LOCK_WAIT, ANALYSIS_LOCK_SLICE)
        else {
            return RecoilTraceSnapshot {
                listening,
                ..Default::default()
            };
        };
        let _ = self.sync_recoil_gate(&mut recoil);
        let mut snapshot = recoil.snapshot(limit);
        snapshot.listening = listening;
        if !listening {
            snapshot.active = false;
            snapshot.live_trace = None;
        }
        snapshot
    }

    fn air_sync_snapshot_with_limit(&self, now: f64, limit: usize) -> AirStrafeSyncSnapshot {
        let listening = self.air_sync_enabled.load(Ordering::Acquire);
        let Some(mut air_sync) =
            lock_with_timeout(&self.air_sync, SNAPSHOT_LOCK_WAIT, ANALYSIS_LOCK_SLICE)
        else {
            return AirStrafeSyncSnapshot {
                listening,
                ..Default::default()
            };
        };
        let _ = self.sync_air_sync_gate(&mut air_sync);
        let mut snapshot = air_sync.snapshot(now, limit);
        snapshot.listening = listening;
        if !listening {
            snapshot.active = false;
        }
        snapshot
    }

    pub fn recoil_snapshot(&self) -> RecoilTraceSnapshot {
        self.recoil_snapshot_with_limit(usize::MAX)
    }

    pub fn air_sync_snapshot(&self, now: f64) -> AirStrafeSyncSnapshot {
        self.air_sync_snapshot_with_limit(now, usize::MAX)
    }

    pub fn recoil_live_snapshot(&self) -> RecoilTraceSnapshot {
        self.recoil_snapshot_with_limit(0)
    }

    pub fn air_sync_live_snapshot(&self, now: f64) -> AirStrafeSyncSnapshot {
        self.air_sync_snapshot_with_limit(now, 0)
    }

    pub fn recoil_emission_probe(&self) -> Option<(u64, u64)> {
        let recoil = self.recoil.try_lock().ok()?;
        Some((
            recoil.revision,
            recoil
                .last_trace
                .as_ref()
                .map(|record| record.timestamp_ms)
                .unwrap_or(0),
        ))
    }

    pub fn air_sync_emission_probe(&self) -> Option<(u64, u64)> {
        let air_sync = self.air_sync.try_lock().ok()?;
        Some((
            air_sync.revision,
            air_sync
                .last_record
                .as_ref()
                .map(|record| record.timestamp_ms)
                .unwrap_or(0),
        ))
    }

    pub fn recoil_snapshot_tail(&self, limit: usize) -> RecoilTraceSnapshot {
        self.recoil_snapshot_with_limit(limit)
    }

    pub fn air_sync_snapshot_tail(&self, now: f64, limit: usize) -> AirStrafeSyncSnapshot {
        self.air_sync_snapshot_with_limit(now, limit)
    }

    pub fn recoil_active(&self) -> bool {
        self.recoil_enabled.load(Ordering::Acquire)
            && self
                .recoil
                .try_lock()
                .map(|recoil| recoil.active.is_some())
                .unwrap_or(true)
    }

    pub fn air_sync_active(&self) -> bool {
        self.air_sync_enabled.load(Ordering::Acquire)
            && self
                .air_sync
                .try_lock()
                .map(|air_sync| air_sync.active.is_some())
                .unwrap_or(true)
    }

    pub fn clear_recoil(&self) {
        if let Some(mut recoil) =
            lock_with_timeout(&self.recoil, SNAPSHOT_LOCK_WAIT, ANALYSIS_LOCK_SLICE)
        {
            recoil.clear();
        }
    }

    pub fn clear_air_sync(&self) {
        if let Some(mut air_sync) =
            lock_with_timeout(&self.air_sync, SNAPSHOT_LOCK_WAIT, ANALYSIS_LOCK_SLICE)
        {
            air_sync.clear();
        }
    }

    #[cfg(test)]
    pub fn handle_event(
        &self,
        event: RawInputEvent,
        context: &InputAnalysisContext,
        dropped_total: u64,
    ) {
        self.handle_recoil_events(&[event], context, dropped_total);
        self.handle_air_sync_events(&[event], context, dropped_total);
    }

    #[cfg(test)]
    pub fn tick(&self, now: f64, context: &InputAnalysisContext, dropped_total: u64) {
        self.tick_recoil(now, context, dropped_total);
        self.tick_air_sync(now, context, dropped_total);
    }
}

fn exclusive_air_key_direction(a_down: bool, d_down: bool) -> i8 {
    match (a_down, d_down) {
        (true, false) => -1,
        (false, true) => 1,
        _ => 0,
    }
}

fn update_air_key_timing(active: &mut ActiveAirSync, time_secs: f64) {
    let direction = exclusive_air_key_direction(active.a_down, active.d_down);
    if direction == active.exclusive_key_direction {
        return;
    }
    active.exclusive_key_direction = direction;
    active.exclusive_key_acquired_at = (direction != 0).then_some(time_secs);

    if active
        .pending_switch
        .is_some_and(|pending| pending.direction == direction)
    {
        if let Some(pending) = active.pending_switch.take() {
            active
                .switch_offsets
                .push(time_secs - pending.turn_started_at);
        }
    }
}

fn air_turn_started_at(active: &ActiveAirSync, direction: i8, fallback: f64) -> f64 {
    active
        .turn_bins
        .iter()
        .filter_map(|bin| {
            if direction < 0 {
                bin.first_left_at
            } else {
                bin.first_right_at
            }
        })
        .next()
        .unwrap_or(fallback)
}

fn start_air_turn(active: &mut ActiveAirSync, direction: i8, turn_started_at: f64) {
    if direction == 0 || direction == active.last_turn_direction {
        return;
    }

    if active.last_turn_direction != 0 {
        if active.pending_switch.take().is_some() {
            active.missed_switch_count = active.missed_switch_count.saturating_add(1);
        }
        let acquired_during_previous_turn = active
            .exclusive_key_acquired_at
            .zip(active.last_turn_started_at)
            .is_some_and(|(acquired_at, previous_turn_at)| {
                acquired_at + f64::EPSILON >= previous_turn_at
            });
        if active.exclusive_key_direction == direction && acquired_during_previous_turn {
            if let Some(acquired_at) = active.exclusive_key_acquired_at {
                active.switch_offsets.push(acquired_at - turn_started_at);
            }
        } else {
            active.pending_switch = Some(PendingAirSwitch {
                direction,
                turn_started_at,
            });
        }
    }

    active.last_turn_direction = direction;
    active.last_turn_started_at = Some(turn_started_at);
    active.pending_accel = true;
}

fn filtered_air_direction(previous: i8, rolling_dx: i64, noise_threshold: i64) -> i8 {
    let enter_threshold = noise_threshold.max(1);
    let exit_threshold = (enter_threshold + 1) / 2;
    match previous {
        -1 if rolling_dx >= enter_threshold => 1,
        -1 if rolling_dx <= -exit_threshold => -1,
        1 if rolling_dx <= -enter_threshold => -1,
        1 if rolling_dx >= exit_threshold => 1,
        _ if rolling_dx <= -enter_threshold => -1,
        _ if rolling_dx >= enter_threshold => 1,
        _ => 0,
    }
}

fn ratio_or_zero(numerator: f64, denominator: f64) -> f64 {
    if denominator <= f64::EPSILON {
        0.0
    } else {
        (numerator / denominator).clamp(0.0, 1.0)
    }
}

fn score_air_bin(active: &mut ActiveAirSync, duration: f64, bin_end_at: f64, noise_threshold: i64) {
    active.turn_bins.push_back(AirTurnBin {
        dx: active.mouse_dx,
        first_left_at: active.mouse_first_left_at,
        first_right_at: active.mouse_first_right_at,
    });
    while active.turn_bins.len() > AIR_TURN_WINDOW_BINS {
        active.turn_bins.pop_front();
    }
    let rolling_dx = active.turn_bins.iter().map(|bin| bin.dx).sum();
    let direction = filtered_air_direction(active.filtered_direction, rolling_dx, noise_threshold);
    active.filtered_direction = direction;

    if direction != 0 && direction != active.last_turn_direction {
        let turn_started_at = air_turn_started_at(
            active,
            direction,
            (bin_end_at - duration).max(active.started_at),
        );
        start_air_turn(active, direction, turn_started_at);
    }

    let one_key = active.a_down ^ active.d_down;
    let matched = (direction < 0 && active.a_down && !active.d_down)
        || (direction > 0 && active.d_down && !active.a_down);
    let opposed = direction != 0 && one_key && !matched;

    if direction != 0 {
        active.valid_turn_secs += duration;
    }
    if matched {
        active.matched_secs += duration;
    }
    if opposed {
        active.opposed_secs += duration;
    }
    if active.a_down && active.d_down {
        active.overlap_secs += duration;
    } else if !active.a_down && !active.d_down {
        active.dead_air_secs += duration;
    }

    active.direction_state = if direction == 0 {
        AirStrafeDirectionState::BelowThreshold
    } else if active.a_down && active.d_down {
        AirStrafeDirectionState::BothKeys
    } else if !one_key {
        AirStrafeDirectionState::NoKey
    } else if direction < 0 && active.a_down {
        AirStrafeDirectionState::LeftMatched
    } else if direction > 0 && active.d_down {
        AirStrafeDirectionState::RightMatched
    } else if direction < 0 {
        AirStrafeDirectionState::LeftOpposed
    } else {
        AirStrafeDirectionState::RightOpposed
    };

    if matched && active.pending_accel {
        active.accel_count = active.accel_count.saturating_add(1);
        active.pending_accel = false;
    }
    active.mouse_dx = 0;
    active.mouse_first_left_at = None;
    active.mouse_first_right_at = None;
}

struct TrimmedRecoil {
    bins: Vec<RecoilBin>,
    duration_secs: f64,
    trimmed_tail_secs: f64,
    trim_reason: RecoilTrimReason,
    shot_confirmation_mode: RecoilShotConfirmationMode,
    dry_fire: bool,
}

fn bin_count_for_duration(duration_secs: f64) -> usize {
    ((duration_secs / RECOIL_BIN_SECS).floor() as usize).saturating_add(1)
}

fn truncate_bins(bins: &[RecoilBin], duration_secs: f64) -> Vec<RecoilBin> {
    let count = bin_count_for_duration(duration_secs).min(bins.len().max(1));
    let mut truncated = bins.iter().copied().take(count).collect::<Vec<_>>();
    if truncated.is_empty() {
        truncated.push(RecoilBin::default());
    }
    truncated
}

fn median_f64(values: &mut [f64]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    values.sort_by(|a, b| a.total_cmp(b));
    let mid = values.len() / 2;
    if values.len() % 2 == 0 {
        (values[mid - 1] + values[mid]) * 0.5
    } else {
        values[mid]
    }
}

fn mad_f64(values: &[f64], median: f64) -> f64 {
    let mut deviations: Vec<f64> = values.iter().map(|value| (value - median).abs()).collect();
    median_f64(&mut deviations)
}

fn mean_direction(bins: &[RecoilBin]) -> Option<(f64, f64)> {
    let dx: f64 = bins.iter().map(|bin| bin.dx).sum();
    let dy: f64 = bins.iter().map(|bin| bin.dy).sum();
    let mag = (dx * dx + dy * dy).sqrt();
    if mag <= f64::EPSILON {
        None
    } else {
        Some((dx / mag, dy / mag))
    }
}

fn cosine_similarity(a: (f64, f64), b: (f64, f64)) -> f64 {
    a.0 * b.0 + a.1 * b.1
}

fn last_overlapping_drop<'a>(
    drops: &'a [AmmoDropObservation],
    started_at: f64,
    released_at: f64,
) -> Option<&'a AmmoDropObservation> {
    drops.iter().rev().find(|drop| {
        drop.interval_end_secs >= started_at
            && drop.interval_start_secs <= released_at + RECOIL_FINISH_DELAY_SECS
    })
}

fn nonzero_bins(bins: &[RecoilBin]) -> Vec<RecoilBin> {
    bins.iter()
        .copied()
        .filter(|bin| bin.magnitude() > 1.0e-6)
        .collect()
}

fn consecutive_quiet_secs(bins: &[RecoilBin], threshold: f64) -> f64 {
    let mut longest = 0usize;
    let mut current = 0usize;
    for bin in bins {
        if bin.magnitude() < threshold {
            current += 1;
            longest = longest.max(current);
        } else {
            current = 0;
        }
    }
    longest as f64 * RECOIL_BIN_SECS
}

fn changepoint_cutoff(
    bins: &[RecoilBin],
    started_at: f64,
    window_start: f64,
    window_end: f64,
) -> Option<f64> {
    if window_end <= window_start + RECOIL_BIN_SECS {
        return None;
    }
    let window_start_index =
        ((window_start - started_at).max(0.0) / RECOIL_BIN_SECS).floor() as usize;
    let window_end_index = bin_count_for_duration(window_end - started_at).min(bins.len());
    if window_end_index <= window_start_index + 1 {
        return None;
    }
    let body = &bins[..window_start_index.min(bins.len())];
    let body_nonzero = nonzero_bins(body);
    if body_nonzero.len() < 4 {
        return None;
    }
    let Some(body_dir) = mean_direction(&body_nonzero) else {
        return None;
    };
    let mut body_mags: Vec<f64> = body_nonzero.iter().map(|bin| bin.magnitude()).collect();
    let body_median = median_f64(&mut body_mags).max(1.0);
    let body_mad = mad_f64(
        &body_nonzero
            .iter()
            .map(|bin| bin.magnitude())
            .collect::<Vec<_>>(),
        body_median,
    )
    .max(body_median * 0.25);
    let speed_threshold = (body_median + 3.0 * body_mad).max(body_median * 2.0);
    let search_start = window_start_index.max(window_end_index.saturating_sub(40));

    let mut clip_at = None;
    let mut suffix_dx = 0.0;
    let mut suffix_dy = 0.0;
    let mut suffix_mag = 0.0;
    for index in (search_start..window_end_index).rev() {
        let bin = bins[index];
        suffix_dx += bin.dx;
        suffix_dy += bin.dy;
        suffix_mag += bin.magnitude();
        let suffix_bins = &bins[index..window_end_index];
        let Some(suffix_dir) = mean_direction(suffix_bins) else {
            if clip_at.is_some() {
                break;
            }
            continue;
        };
        let duration = (window_end_index - index) as f64 * RECOIL_BIN_SECS;
        let suffix_speed =
            (suffix_dx * suffix_dx + suffix_dy * suffix_dy).sqrt() / duration.max(RECOIL_BIN_SECS);
        let direction_break = cosine_similarity(body_dir, suffix_dir) < RECOIL_CHANGEPOINT_COSINE;
        let speed_break = suffix_speed > speed_threshold && suffix_mag > body_median * 4.0;
        if direction_break && speed_break {
            clip_at = Some(index);
            continue;
        }
        if clip_at.is_some() {
            break;
        }
    }
    clip_at.and_then(|index| {
        let cutoff = started_at + index as f64 * RECOIL_BIN_SECS;
        (cutoff > started_at + RECOIL_BIN_SECS).then_some(cutoff)
    })
}

fn basic_outlier_cutoff(bins: &[RecoilBin], started_at: f64, released_at: f64) -> Option<f64> {
    let raw_duration = (released_at - started_at).max(RECOIL_BIN_SECS);
    if bins.len() < RECOIL_BASIC_BODY_MIN_BINS + 3 {
        return None;
    }
    let tail_secs = RECOIL_BASIC_TAIL_MAX_SECS
        .min(raw_duration * 0.2)
        .max(RECOIL_BIN_SECS * 8.0);
    let tail_bins = bin_count_for_duration(tail_secs).min(bins.len() / 5).max(8);
    if bins.len() <= tail_bins + RECOIL_BASIC_BODY_MIN_BINS {
        return None;
    }
    let split = bins.len() - tail_bins;
    let body = &bins[..split];
    let tail = &bins[split..];
    let body_nonzero = nonzero_bins(body);
    if body_nonzero.len() < RECOIL_BASIC_BODY_MIN_BINS {
        return None;
    }
    let mut body_mags: Vec<f64> = body_nonzero.iter().map(|bin| bin.magnitude()).collect();
    let body_median = median_f64(&mut body_mags).max(1.0);
    let body_mad = mad_f64(
        &body_nonzero
            .iter()
            .map(|bin| bin.magnitude())
            .collect::<Vec<_>>(),
        body_median,
    )
    .max(body_median * 0.25);
    let outlier_threshold = body_median + 4.0 * body_mad;
    let tail_peak = tail.iter().map(|bin| bin.magnitude()).fold(0.0, f64::max);
    let amplitude_outlier = tail_peak > outlier_threshold && tail_peak > body_median * 3.0;
    if !amplitude_outlier {
        return None;
    }

    let quiet_threshold = body_median * 0.3;
    let silence = consecutive_quiet_secs(tail, quiet_threshold) >= 0.040;
    let changepoint = match (
        mean_direction(&body_nonzero),
        mean_direction(&nonzero_bins(tail)),
    ) {
        (Some(body_dir), Some(tail_dir)) => cosine_similarity(body_dir, tail_dir) < 0.3,
        _ => false,
    };
    if !(silence || changepoint) {
        return None;
    }

    let burst_index = tail
        .iter()
        .position(|bin| bin.magnitude() > outlier_threshold)?;
    Some(started_at + (split + burst_index) as f64 * RECOIL_BIN_SECS)
}

fn trim_recoil_segment(
    bins: &[RecoilBin],
    started_at: f64,
    released_at: f64,
    input_only: bool,
    drops: &[AmmoDropObservation],
) -> TrimmedRecoil {
    let raw_duration = (released_at - started_at).max(RECOIL_BIN_SECS);
    if !input_only {
        let Some(last_drop) = last_overlapping_drop(drops, started_at, released_at) else {
            return TrimmedRecoil {
                bins: truncate_bins(bins, raw_duration),
                duration_secs: raw_duration,
                trimmed_tail_secs: 0.0,
                trim_reason: RecoilTrimReason::None,
                shot_confirmation_mode: RecoilShotConfirmationMode::None,
                dry_fire: true,
            };
        };
        let mut cutoff = released_at
            .min(last_drop.interval_end_secs)
            .max(started_at + RECOIL_BIN_SECS);
        let mut reason = if cutoff + 1.0e-6 < released_at {
            RecoilTrimReason::GsiTailBound
        } else {
            RecoilTrimReason::None
        };
        let window_start = last_drop.interval_start_secs.clamp(started_at, cutoff);
        if let Some(change_cutoff) = changepoint_cutoff(bins, started_at, window_start, cutoff) {
            if change_cutoff < cutoff {
                cutoff = change_cutoff;
                reason = RecoilTrimReason::GsiChangePoint;
            }
        }
        let duration = cutoff - started_at;
        return TrimmedRecoil {
            bins: truncate_bins(bins, duration),
            duration_secs: duration,
            trimmed_tail_secs: (raw_duration - duration).max(0.0),
            trim_reason: reason,
            shot_confirmation_mode: RecoilShotConfirmationMode::GsiAmmoDrop,
            dry_fire: false,
        };
    }

    if let Some(cutoff) = basic_outlier_cutoff(bins, started_at, released_at) {
        let duration = (cutoff - started_at).max(RECOIL_BIN_SECS);
        return TrimmedRecoil {
            bins: truncate_bins(bins, duration),
            duration_secs: duration,
            trimmed_tail_secs: (raw_duration - duration).max(0.0),
            trim_reason: RecoilTrimReason::BasicOutlier,
            shot_confirmation_mode: RecoilShotConfirmationMode::None,
            dry_fire: false,
        };
    }

    TrimmedRecoil {
        bins: bins.to_vec(),
        duration_secs: raw_duration,
        trimmed_tail_secs: 0.0,
        trim_reason: RecoilTrimReason::None,
        shot_confirmation_mode: RecoilShotConfirmationMode::None,
        dry_fire: false,
    }
}

fn resample_recoil(bins: &[RecoilBin], duration_secs: f64) -> Vec<TracePoint> {
    if bins.is_empty() {
        return Vec::new();
    }
    let mut cumulative = Vec::with_capacity(bins.len() + 1);
    cumulative.push((0.0, 0.0));
    let mut x = 0.0;
    let mut y = 0.0;
    for bin in bins {
        x += bin.dx;
        y += bin.dy;
        cumulative.push((x, y));
    }
    (0..RECOIL_POINTS)
        .map(|index| {
            let t = index as f64 / (RECOIL_POINTS - 1) as f64;
            let position = (t * duration_secs / RECOIL_BIN_SECS).clamp(0.0, bins.len() as f64);
            let lower = position.floor() as usize;
            let upper = position.ceil() as usize;
            let alpha = position - lower as f64;
            let from = cumulative[lower.min(cumulative.len() - 1)];
            let to = cumulative[upper.min(cumulative.len() - 1)];
            TracePoint {
                t,
                x: from.0 + (to.0 - from.0) * alpha,
                y: from.1 + (to.1 - from.1) * alpha,
            }
        })
        .collect()
}

fn recoil_group_stats(samples: &[&RecoilTraceRecord]) -> (Vec<TracePoint>, f64, f64, f64) {
    if samples.is_empty() {
        return (Vec::new(), 0.0, 0.0, 0.0);
    }
    let point_count = samples
        .iter()
        .map(|sample| sample.points.len())
        .min()
        .unwrap_or(0);
    if point_count == 0 {
        return (Vec::new(), 0.0, 0.0, 0.0);
    }
    let average: Vec<TracePoint> = (0..point_count)
        .map(|index| TracePoint {
            t: samples[0].points[index].t,
            x: samples
                .iter()
                .map(|sample| sample.points[index].x)
                .sum::<f64>()
                / samples.len() as f64,
            y: samples
                .iter()
                .map(|sample| sample.points[index].y)
                .sum::<f64>()
                / samples.len() as f64,
        })
        .collect();
    let variance = samples
        .iter()
        .flat_map(|sample| {
            average
                .iter()
                .zip(&sample.points)
                .map(|(mean, point)| (point.x - mean.x).powi(2))
        })
        .sum::<f64>()
        / (samples.len() * point_count) as f64;
    let horizontal_dispersion = variance.sqrt();
    let vertical_compensation = samples
        .iter()
        .map(|sample| sample.total_y.abs())
        .sum::<f64>()
        / samples.len() as f64;
    let average_span = average
        .last()
        .map(|point| point.x.abs() + point.y.abs())
        .unwrap_or(0.0)
        .max(1.0);
    let repeatability = (1.0 - horizontal_dispersion / average_span).clamp(0.0, 1.0);
    (
        average,
        horizontal_dispersion,
        vertical_compensation,
        repeatability,
    )
}

fn event_matches_binding(event: RawInputEvent, binding: &InputBinding) -> bool {
    match (event.kind, binding) {
        (RawInputKind::Key { vk: event_vk, .. }, InputBinding::Keyboard { vk, .. }) => {
            event_vk == *vk
        }
        (
            RawInputKind::MouseButton {
                button: event_button,
                ..
            },
            InputBinding::Mouse { button, .. },
        ) => event_button == *button,
        (
            RawInputKind::Wheel {
                direction: event_direction,
            },
            InputBinding::Wheel { direction, .. },
        ) => event_direction == *direction,
        (_, InputBinding::Disabled { .. }) => false,
        _ => false,
    }
}

fn binding_state(event: RawInputEvent, binding: &InputBinding) -> Option<bool> {
    event_matches_binding(event, binding).then(|| event_is_down(event).unwrap_or(true))
}

fn event_is_down(event: RawInputEvent) -> Option<bool> {
    match event.kind {
        RawInputKind::Key { is_down, .. } | RawInputKind::MouseButton { is_down, .. } => {
            Some(is_down)
        }
        RawInputKind::Wheel { .. } => Some(true),
        RawInputKind::MouseMove { .. } => None,
    }
}

fn unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis().min(u64::MAX as u128) as u64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::counter_strafing::types::{
        RecoilShotConfirmationMode, RecoilTrimReason, WheelDirection,
    };

    fn context() -> InputAnalysisContext {
        InputAnalysisContext {
            allowed: true,
            recoil_allowed: true,
            input_only: true,
        }
    }

    fn raw(kind: RawInputKind, time_secs: f64) -> RawInputEvent {
        RawInputEvent { kind, time_secs }
    }

    fn test_active_air_sync(duration_secs: f64) -> ActiveAirSync {
        ActiveAirSync {
            started_at: 0.0,
            next_bin_at: AIR_BIN_SECS,
            ends_at: duration_secs,
            input_only: true,
            a_down: false,
            d_down: false,
            mouse_dx: 0,
            mouse_first_left_at: None,
            mouse_first_right_at: None,
            turn_bins: VecDeque::with_capacity(AIR_TURN_WINDOW_BINS),
            filtered_direction: 0,
            last_turn_direction: 0,
            last_turn_started_at: None,
            exclusive_key_direction: 0,
            exclusive_key_acquired_at: None,
            matched_secs: 0.0,
            valid_turn_secs: 0.0,
            opposed_secs: 0.0,
            overlap_secs: 0.0,
            dead_air_secs: 0.0,
            direction_state: AirStrafeDirectionState::BelowThreshold,
            pending_switch: None,
            pending_accel: false,
            accel_count: 0,
            switch_offsets: Vec::new(),
            missed_switch_count: 0,
            invalid_reason: None,
        }
    }

    fn air_record(matched_ms: f64, valid_turn_ms: f64, duration_ms: f64) -> AirStrafeSyncRecord {
        AirStrafeSyncRecord {
            model_version: AIR_SYNC_MODEL_VERSION,
            timestamp_ms: duration_ms as u64,
            duration_ms,
            sync_rate: ratio_or_zero(matched_ms, duration_ms),
            coordination_rate: ratio_or_zero(matched_ms, valid_turn_ms),
            coverage_rate: ratio_or_zero(valid_turn_ms, duration_ms),
            opposed_rate: 0.0,
            overlap_rate: 0.0,
            dead_air_rate: 0.0,
            valid_turn_ms,
            matched_ms,
            accel_count: 1,
            switch_error_ms: 0.0,
            switch_offset_ms: 0.0,
            switch_sample_count: 0,
            missed_switch_count: 0,
            rated: true,
            invalid_reason: None,
            input_only: true,
        }
    }

    fn replay_recoil(hz: usize) -> RecoilTraceRecord {
        let settings = CounterStrafingSettings::default();
        let engine = SharedInputAnalysis::new(&settings);
        let context = context();
        engine.handle_event(
            raw(
                RawInputKind::MouseButton {
                    button: 0,
                    is_down: true,
                },
                0.0,
            ),
            &context,
            0,
        );
        let samples = hz / 2;
        let mut emitted_x = 0i32;
        let mut emitted_y = 0i32;
        for index in 1..=samples {
            let target_x = ((index * 800) / samples) as i32;
            let target_y = -(((index * 400) / samples) as i32);
            let dx = target_x - emitted_x;
            let dy = target_y - emitted_y;
            emitted_x = target_x;
            emitted_y = target_y;
            engine.handle_event(
                raw(RawInputKind::MouseMove { dx, dy }, index as f64 / hz as f64),
                &context,
                0,
            );
        }
        engine.handle_event(
            raw(
                RawInputKind::MouseButton {
                    button: 0,
                    is_down: false,
                },
                0.5,
            ),
            &context,
            0,
        );
        engine.tick(0.7, &context, 0);
        engine.recoil_snapshot().last_trace.unwrap()
    }

    #[test]
    fn recoil_endpoint_is_polling_rate_invariant_from_125_to_8000_hz() {
        let low = replay_recoil(125);
        let high = replay_recoil(8000);
        assert_eq!(low.points.len(), RECOIL_POINTS);
        assert_eq!(high.points.len(), RECOIL_POINTS);
        assert!((low.total_x - high.total_x).abs() <= 1.0);
        assert!((low.total_y - high.total_y).abs() <= 1.0);
        assert!((low.points[64].x - high.points[64].x).abs() <= 14.0);
    }

    #[test]
    fn air_sync_polling_rate_error_stays_within_one_bin() {
        fn replay(hz: usize) -> AirStrafeSyncRecord {
            let settings = CounterStrafingSettings::default();
            let engine = SharedInputAnalysis::new(&settings);
            engine.set_recoil_enabled(false);
            let context = context();
            engine.handle_event(
                raw(
                    RawInputKind::Key {
                        vk: 0x41,
                        is_down: true,
                    },
                    0.0,
                ),
                &context,
                0,
            );
            engine.handle_event(
                raw(
                    RawInputKind::Key {
                        vk: 0x20,
                        is_down: true,
                    },
                    0.001,
                ),
                &context,
                0,
            );
            let samples = (0.755 * hz as f64).ceil() as usize;
            for index in 1..=samples {
                engine.handle_event(
                    raw(
                        RawInputKind::MouseMove { dx: -2, dy: 0 },
                        0.001 + index as f64 / hz as f64,
                    ),
                    &context,
                    0,
                );
            }
            engine.tick(0.8, &context, 0);
            engine.air_sync_snapshot(0.8).last_record.unwrap()
        }
        let low = replay(125);
        let mid = replay(1000);
        let high = replay(8000);
        assert!(low.rated && mid.rated && high.rated);
        for candidate in [&low, &mid] {
            assert!((candidate.matched_ms - high.matched_ms).abs() <= 8.0 + f64::EPSILON);
            assert!((candidate.valid_turn_ms - high.valid_turn_ms).abs() <= 8.0 + f64::EPSILON);
        }
    }

    #[test]
    fn air_sync_half_window_perfect_turn_separates_coordination_and_effectiveness() {
        let mut settings = CounterStrafingSettings::default();
        settings.air_sync_window_ms = 400.0;
        let engine = SharedInputAnalysis::new(&settings);
        engine.set_recoil_enabled(false);
        let context = context();
        engine.handle_event(
            raw(
                RawInputKind::Key {
                    vk: 0x41,
                    is_down: true,
                },
                0.0,
            ),
            &context,
            0,
        );
        engine.handle_event(
            raw(
                RawInputKind::Key {
                    vk: 0x20,
                    is_down: true,
                },
                0.0,
            ),
            &context,
            0,
        );
        for index in 0..23 {
            engine.handle_event(
                raw(
                    RawInputKind::MouseMove { dx: -2, dy: 0 },
                    0.004 + index as f64 * AIR_BIN_SECS,
                ),
                &context,
                0,
            );
        }
        engine.tick(0.4, &context, 0);
        let record = engine.air_sync_snapshot(0.4).last_record.unwrap();

        assert!(record.rated);
        assert!((record.coordination_rate - 1.0).abs() < f64::EPSILON);
        assert!((record.sync_rate - 0.5).abs() < 0.000_001);
        assert!((record.coverage_rate - 0.5).abs() < 0.000_001);
        assert!(
            (record.sync_rate - record.coordination_rate * record.coverage_rate).abs() < 0.000_001
        );
    }

    #[test]
    fn air_sync_classifies_matched_opposed_overlap_and_dead_air_bins() {
        let mut active = test_active_air_sync(0.032);
        let states = [(true, false), (false, true), (true, true), (false, false)];
        for (index, (a_down, d_down)) in states.into_iter().enumerate() {
            active.a_down = a_down;
            active.d_down = d_down;
            active.mouse_dx = -2;
            active.mouse_first_left_at = Some(index as f64 * AIR_BIN_SECS + 0.001);
            score_air_bin(
                &mut active,
                AIR_BIN_SECS,
                (index + 1) as f64 * AIR_BIN_SECS,
                2,
            );
        }

        assert!((active.valid_turn_secs - 0.032).abs() < f64::EPSILON);
        assert!((active.matched_secs - 0.008).abs() < f64::EPSILON);
        assert!((active.opposed_secs - 0.008).abs() < f64::EPSILON);
        assert!((active.overlap_secs - 0.008).abs() < f64::EPSILON);
        assert!((active.dead_air_secs - 0.008).abs() < f64::EPSILON);
    }

    #[test]
    fn air_sync_sustained_micro_turn_passes_the_three_bin_filter() {
        let mut settings = CounterStrafingSettings::default();
        settings.air_sync_window_ms = 300.0;
        let engine = SharedInputAnalysis::new(&settings);
        engine.set_recoil_enabled(false);
        let context = context();
        for vk in [0x41, 0x20] {
            engine.handle_event(
                raw(RawInputKind::Key { vk, is_down: true }, 0.0),
                &context,
                0,
            );
        }
        for index in 0..30 {
            engine.handle_event(
                raw(
                    RawInputKind::MouseMove { dx: -1, dy: 0 },
                    0.004 + index as f64 * AIR_BIN_SECS,
                ),
                &context,
                0,
            );
        }
        engine.tick(0.3, &context, 0);
        let record = engine.air_sync_snapshot(0.3).last_record.unwrap();
        assert!(record.rated);
        assert!(record.coordination_rate > 0.99);
        assert!(record.valid_turn_ms >= 200.0);
    }

    #[test]
    fn air_sync_direction_filter_uses_exit_and_reversal_hysteresis() {
        assert_eq!(filtered_air_direction(0, 4, 4), 1);
        assert_eq!(filtered_air_direction(1, 2, 4), 1);
        assert_eq!(filtered_air_direction(1, 1, 4), 0);
        assert_eq!(filtered_air_direction(1, -3, 4), 0);
        assert_eq!(filtered_air_direction(1, -4, 4), -1);
        assert_eq!(filtered_air_direction(-1, -2, 4), -1);
        assert_eq!(filtered_air_direction(-1, -1, 4), 0);
    }

    #[test]
    fn air_sync_switch_timing_is_signed_and_excludes_the_first_turn() {
        let mut active = test_active_air_sync(0.4);
        start_air_turn(&mut active, -1, 0.1);

        active.d_down = true;
        update_air_key_timing(&mut active, 0.18);
        start_air_turn(&mut active, 1, 0.2);

        active.d_down = false;
        update_air_key_timing(&mut active, 0.25);
        start_air_turn(&mut active, -1, 0.3);
        active.a_down = true;
        update_air_key_timing(&mut active, 0.33);

        assert_eq!(active.switch_offsets.len(), 2);
        assert!((active.switch_offsets[0] + 0.02).abs() < 0.000_001);
        assert!((active.switch_offsets[1] - 0.03).abs() < 0.000_001);

        let mut analyzer = AirSyncAnalyzer::new(&CounterStrafingSettings::default());
        analyzer.window_secs = 0.4;
        analyzer.active = Some(active);
        analyzer.finish_active();
        let record = analyzer.last_record.unwrap();
        assert_eq!(record.switch_sample_count, 2);
        assert!((record.switch_offset_ms - 5.0).abs() < 0.000_001);
        assert!((record.switch_error_ms - 25.0).abs() < 0.000_001);
        assert_eq!(record.missed_switch_count, 0);
    }

    #[test]
    fn air_sync_unfinished_switch_counts_as_missed_without_polluting_error() {
        let mut active = test_active_air_sync(0.4);
        start_air_turn(&mut active, -1, 0.1);
        start_air_turn(&mut active, 1, 0.2);

        let mut analyzer = AirSyncAnalyzer::new(&CounterStrafingSettings::default());
        analyzer.window_secs = 0.4;
        analyzer.active = Some(active);
        analyzer.finish_active();
        let record = analyzer.last_record.unwrap();
        assert_eq!(record.switch_sample_count, 0);
        assert_eq!(record.switch_offset_ms, 0.0);
        assert_eq!(record.switch_error_ms, 0.0);
        assert_eq!(record.missed_switch_count, 1);
    }

    #[test]
    fn air_sync_session_rates_aggregate_raw_totals() {
        let mut analyzer = AirSyncAnalyzer::new(&CounterStrafingSettings::default());
        analyzer.history.push_back(air_record(100.0, 100.0, 200.0));
        analyzer.history.push_back(air_record(100.0, 300.0, 600.0));
        let snapshot = analyzer.snapshot(0.0, 100);

        assert!((snapshot.session_coordination_rate - 0.5).abs() < 0.000_001);
        assert!((snapshot.session_sync_rate - 0.25).abs() < 0.000_001);
        assert!((snapshot.session_coverage_rate - 0.5).abs() < 0.000_001);
        assert!(
            (snapshot.session_sync_rate
                - snapshot.session_coordination_rate * snapshot.session_coverage_rate)
                .abs()
                < 0.000_001
        );
    }

    #[test]
    fn queue_overflow_invalidates_active_samples() {
        let settings = CounterStrafingSettings::default();
        let engine = SharedInputAnalysis::new(&settings);
        let context = context();
        engine.handle_event(
            raw(
                RawInputKind::MouseButton {
                    button: 0,
                    is_down: true,
                },
                0.0,
            ),
            &context,
            0,
        );
        engine.handle_event(
            raw(RawInputKind::MouseMove { dx: 5, dy: 5 }, 0.01),
            &context,
            1,
        );
        engine.handle_event(
            raw(
                RawInputKind::MouseButton {
                    button: 0,
                    is_down: false,
                },
                0.1,
            ),
            &context,
            1,
        );
        let snapshot = engine.recoil_snapshot();
        assert!(snapshot.last_trace.is_none());
        assert_eq!(snapshot.dropped_input_events, 1);
        assert!(!snapshot.sample_valid);
    }

    #[test]
    fn recoil_finalizes_after_the_gsi_wait_window() {
        let settings = CounterStrafingSettings::default();
        let engine = SharedInputAnalysis::new(&settings);
        let start_context = InputAnalysisContext {
            allowed: true,
            recoil_allowed: true,
            input_only: false,
        };
        engine.handle_event(
            raw(
                RawInputKind::MouseButton {
                    button: 0,
                    is_down: true,
                },
                0.0,
            ),
            &start_context,
            0,
        );
        engine.handle_event(
            raw(RawInputKind::MouseMove { dx: 12, dy: 40 }, 0.25),
            &start_context,
            0,
        );
        engine.handle_event(
            raw(
                RawInputKind::MouseButton {
                    button: 0,
                    is_down: false,
                },
                0.5,
            ),
            &start_context,
            0,
        );
        assert!(engine.recoil_snapshot().last_trace.is_none());
        assert!(engine.recoil_snapshot().active);
        engine.observe_ammo_drops(&[AmmoDropObservation {
            seq: 1,
            weapon_name: "weapon_ak47".into(),
            previous_ammo: 30,
            ammo: 29,
            interval_start_secs: 0.24,
            interval_end_secs: 0.30,
        }]);
        engine.tick(0.581, &start_context, 0);
        let trace = engine.recoil_snapshot().last_trace.unwrap();
        assert!((trace.duration_ms - 300.0).abs() < 1.0);
        assert_eq!(
            trace.shot_confirmation_mode,
            RecoilShotConfirmationMode::GsiAmmoDrop
        );
        assert_eq!(trace.total_x, 12.0);
        assert_eq!(trace.total_y, 40.0);
    }

    #[test]
    fn active_recoil_uses_the_context_captured_at_button_down() {
        let settings = CounterStrafingSettings::default();
        let engine = SharedInputAnalysis::new(&settings);
        let input_only = context();
        engine.handle_event(
            raw(
                RawInputKind::MouseButton {
                    button: 0,
                    is_down: true,
                },
                0.0,
            ),
            &input_only,
            0,
        );
        engine.handle_event(
            raw(RawInputKind::MouseMove { dx: 8, dy: 18 }, 0.1),
            &input_only,
            0,
        );

        let identified = InputAnalysisContext {
            input_only: false,
            ..input_only
        };
        engine.handle_event(
            raw(RawInputKind::MouseMove { dx: 4, dy: 12 }, 0.2),
            &identified,
            0,
        );
        engine.handle_event(
            raw(
                RawInputKind::MouseButton {
                    button: 0,
                    is_down: false,
                },
                0.3,
            ),
            &identified,
            0,
        );
        engine.tick(0.5, &identified, 0);

        let snapshot = engine.recoil_snapshot();
        let trace = snapshot
            .last_trace
            .expect("context changes must not discard an active input segment");
        assert_eq!(trace.total_x, 12.0);
        assert_eq!(trace.total_y, 30.0);
        assert!(trace.input_only);
        assert!(snapshot.context_allowed);
    }

    #[test]
    fn recoil_held_for_ten_seconds_is_discarded_even_when_release_arrives() {
        let settings = CounterStrafingSettings::default();
        let engine = SharedInputAnalysis::new(&settings);
        let context = context();
        engine.handle_event(
            raw(
                RawInputKind::MouseButton {
                    button: 0,
                    is_down: true,
                },
                0.0,
            ),
            &context,
            0,
        );
        engine.handle_event(
            raw(RawInputKind::MouseMove { dx: 20, dy: 40 }, 0.5),
            &context,
            0,
        );
        engine.tick(10.0, &context, 0);
        engine.handle_event(
            raw(
                RawInputKind::MouseButton {
                    button: 0,
                    is_down: false,
                },
                10.01,
            ),
            &context,
            0,
        );

        let snapshot = engine.recoil_snapshot();
        assert!(!snapshot.active);
        assert_eq!(snapshot.session_sample_count, 0);
        assert!(snapshot.last_trace.is_none());
        assert!(!snapshot.sample_valid);
    }

    #[test]
    fn recoil_average_uses_every_complete_trace_regardless_of_duration() {
        let settings = CounterStrafingSettings::default();
        let engine = SharedInputAnalysis::new(&settings);
        let context = context();
        for (index, (duration, dx)) in [(0.1, 10), (0.5, 30), (1.0, 80)].into_iter().enumerate() {
            let start = index as f64 * 2.0;
            engine.handle_event(
                raw(
                    RawInputKind::MouseButton {
                        button: 0,
                        is_down: true,
                    },
                    start,
                ),
                &context,
                0,
            );
            engine.handle_event(
                raw(
                    RawInputKind::MouseMove { dx, dy: dx * 2 },
                    start + duration / 2.0,
                ),
                &context,
                0,
            );
            engine.handle_event(
                raw(
                    RawInputKind::MouseButton {
                        button: 0,
                        is_down: false,
                    },
                    start + duration,
                ),
                &context,
                0,
            );
            engine.tick(
                start + duration + RECOIL_FINISH_DELAY_SECS + 0.001,
                &context,
                0,
            );
        }

        let snapshot = engine.recoil_snapshot();
        assert_eq!(snapshot.session_sample_count, 3);
        let endpoint = snapshot.average_trace.last().copied().unwrap();
        assert!((endpoint.x - 40.0).abs() < 0.001);
        assert!((endpoint.y - 80.0).abs() < 0.001);
    }

    #[test]
    fn snapshots_expose_when_game_context_blocks_recording() {
        let settings = CounterStrafingSettings::default();
        let engine = SharedInputAnalysis::new(&settings);
        let blocked = InputAnalysisContext::default();
        engine.tick(0.0, &blocked, 0);
        assert!(!engine.recoil_snapshot().context_allowed);
        assert!(!engine.air_sync_snapshot(0.0).context_allowed);

        let allowed = context();
        engine.tick(0.1, &allowed, 0);
        assert!(engine.recoil_snapshot().context_allowed);
        assert!(engine.air_sync_snapshot(0.1).context_allowed);
    }

    #[test]
    fn applying_filter_context_unblocks_snapshots_without_waiting_for_input() {
        let settings = CounterStrafingSettings::default();
        let engine = SharedInputAnalysis::new(&settings);
        engine.tick(0.0, &InputAnalysisContext::default(), 0);
        assert!(!engine.recoil_snapshot().context_allowed);
        assert!(!engine.air_sync_snapshot(0.0).context_allowed);

        let (recoil_changed, air_sync_changed) = engine.apply_context(&context());
        assert!(recoil_changed);
        assert!(air_sync_changed);
        assert!(engine.recoil_snapshot().context_allowed);
        assert!(engine.air_sync_snapshot(0.0).context_allowed);
        assert_eq!(engine.apply_context(&context()), (false, false));
    }

    #[test]
    fn air_sync_conflicting_keys_never_count_as_matched_time() {
        let settings = CounterStrafingSettings::default();
        let engine = SharedInputAnalysis::new(&settings);
        let context = context();
        for vk in [0x41, 0x44, 0x20] {
            engine.handle_event(
                raw(RawInputKind::Key { vk, is_down: true }, 0.0),
                &context,
                0,
            );
        }
        for index in 1..=30 {
            engine.handle_event(
                raw(
                    RawInputKind::MouseMove { dx: -3, dy: 0 },
                    index as f64 * AIR_BIN_SECS,
                ),
                &context,
                0,
            );
        }
        let active = engine.air_sync_snapshot(0.25);
        assert_eq!(active.direction_state, AirStrafeDirectionState::BothKeys);
        engine.tick(0.8, &context, 0);
        let record = engine.air_sync_snapshot(0.8).last_record.unwrap();
        assert!(record.coverage_rate > 0.15);
        assert_eq!(record.sync_rate, 0.0);
        assert_eq!(record.coordination_rate, 0.0);
        assert!(record.overlap_rate > 0.15);
    }

    #[test]
    fn air_sync_sub_threshold_mouse_jitter_is_unrated() {
        let mut settings = CounterStrafingSettings::default();
        settings.air_sync_noise_threshold = 3;
        let engine = SharedInputAnalysis::new(&settings);
        let context = context();
        engine.handle_event(
            raw(
                RawInputKind::Key {
                    vk: 0x41,
                    is_down: true,
                },
                0.0,
            ),
            &context,
            0,
        );
        engine.handle_event(
            raw(
                RawInputKind::Key {
                    vk: 0x20,
                    is_down: true,
                },
                0.0,
            ),
            &context,
            0,
        );
        for index in 1..=90 {
            let dx = if index % 2 == 0 { 1 } else { -1 };
            engine.handle_event(
                raw(
                    RawInputKind::MouseMove { dx, dy: 0 },
                    index as f64 * AIR_BIN_SECS,
                ),
                &context,
                0,
            );
        }
        engine.tick(0.8, &context, 0);
        let record = engine.air_sync_snapshot(0.8).last_record.unwrap();
        assert!(!record.rated);
        assert_eq!(record.model_version, AIR_SYNC_MODEL_VERSION);
        assert_eq!(record.coverage_rate, 0.0);
        assert_eq!(record.sync_rate, 0.0);
        assert_eq!(record.coordination_rate, 0.0);
    }

    #[test]
    fn wheel_jump_binding_starts_only_one_active_window() {
        let settings = CounterStrafingSettings::default();
        let engine = SharedInputAnalysis::new(&settings);
        let context = context();
        let event = raw(
            RawInputKind::Wheel {
                direction: WheelDirection::Down,
            },
            0.0,
        );
        engine.handle_event(event, &context, 0);
        engine.handle_event(
            raw(
                RawInputKind::Wheel {
                    direction: WheelDirection::Down,
                },
                0.02,
            ),
            &context,
            0,
        );
        assert!(engine.air_sync_snapshot(0.02).active);
        engine.tick(0.8, &context, 0);
        assert_eq!(engine.air_sync_snapshot(0.8).recent_records.len(), 1);
    }

    #[test]
    fn active_air_sync_rates_use_elapsed_inferred_time() {
        let settings = CounterStrafingSettings::default();
        let engine = SharedInputAnalysis::new(&settings);
        let context = context();
        engine.handle_event(
            raw(
                RawInputKind::Key {
                    vk: 0x41,
                    is_down: true,
                },
                0.0,
            ),
            &context,
            0,
        );
        engine.handle_event(
            raw(
                RawInputKind::Key {
                    vk: 0x20,
                    is_down: true,
                },
                0.0,
            ),
            &context,
            0,
        );
        for index in 1..=25 {
            engine.handle_event(
                raw(
                    RawInputKind::MouseMove { dx: -3, dy: 0 },
                    index as f64 * AIR_BIN_SECS,
                ),
                &context,
                0,
            );
        }
        engine.tick(0.208, &context, 0);
        let snapshot = engine.air_sync_snapshot(0.208);
        assert!(snapshot.active);
        assert!(snapshot.current_sync_rate > 0.9);
        assert!(snapshot.current_coordination_rate > 0.99);
        assert!(snapshot.current_coverage_rate > 0.9);
    }

    #[test]
    fn active_air_window_uses_the_context_captured_at_jump_start() {
        let settings = CounterStrafingSettings::default();
        let engine = SharedInputAnalysis::new(&settings);
        engine.set_recoil_enabled(false);
        let context = context();
        engine.handle_event(
            raw(
                RawInputKind::Key {
                    vk: 0x20,
                    is_down: true,
                },
                0.0,
            ),
            &context,
            0,
        );
        let invalid_context = InputAnalysisContext {
            allowed: false,
            ..context
        };
        engine.handle_event(
            raw(
                RawInputKind::Key {
                    vk: 0x41,
                    is_down: true,
                },
                0.01,
            ),
            &invalid_context,
            0,
        );
        for index in 1..80 {
            engine.handle_event(
                raw(
                    RawInputKind::MouseMove { dx: -4, dy: 0 },
                    index as f64 * AIR_BIN_SECS,
                ),
                &invalid_context,
                0,
            );
        }
        engine.tick(0.7, &invalid_context, 0);
        let snapshot = engine.air_sync_snapshot(0.1);
        assert!(snapshot.active);
        assert!(snapshot.last_record.is_none());
        engine.tick(0.8, &invalid_context, 0);
        let record = engine.air_sync_snapshot(0.8).last_record.unwrap();
        assert!(record.coverage_rate > 0.7);
        assert!(record.sync_rate > 0.8);
        assert!(record.input_only);
    }

    #[test]
    fn context_filter_can_reject_recoil_without_disabling_air_sync() {
        let settings = CounterStrafingSettings::default();
        let engine = SharedInputAnalysis::new(&settings);
        let context = InputAnalysisContext {
            allowed: true,
            recoil_allowed: false,
            input_only: false,
        };
        engine.handle_event(
            raw(
                RawInputKind::MouseButton {
                    button: 0,
                    is_down: true,
                },
                0.0,
            ),
            &context,
            0,
        );
        engine.handle_event(
            raw(
                RawInputKind::Key {
                    vk: 0x20,
                    is_down: true,
                },
                0.01,
            ),
            &context,
            0,
        );
        assert!(!engine.recoil_snapshot().active);
        assert!(engine.air_sync_snapshot(0.01).active);
    }

    #[test]
    fn analyzers_have_independent_lifecycle_and_clear_boundaries() {
        let settings = CounterStrafingSettings::default();
        let engine = SharedInputAnalysis::new(&settings);
        let context = context();

        engine.set_air_sync_enabled(false);
        engine.handle_event(
            raw(
                RawInputKind::MouseButton {
                    button: 0,
                    is_down: true,
                },
                0.0,
            ),
            &context,
            0,
        );
        engine.handle_event(
            raw(RawInputKind::MouseMove { dx: 8, dy: 24 }, 0.1),
            &context,
            0,
        );
        engine.handle_event(
            raw(
                RawInputKind::MouseButton {
                    button: 0,
                    is_down: false,
                },
                0.2,
            ),
            &context,
            0,
        );
        engine.tick(0.4, &context, 0);

        assert!(engine.recoil_snapshot().listening);
        assert_eq!(engine.recoil_snapshot().session_sample_count, 1);
        assert!(!engine.air_sync_snapshot(0.4).listening);

        engine.clear_air_sync();
        assert_eq!(engine.recoil_snapshot().session_sample_count, 1);
        engine.set_recoil_enabled(false);
        engine.set_air_sync_enabled(true);
        assert!(!engine.recoil_snapshot().listening);
        assert!(engine.air_sync_snapshot(0.4).listening);

        engine.clear_recoil();
        assert_eq!(engine.recoil_snapshot().session_sample_count, 0);
    }

    #[test]
    fn shared_analyzers_do_not_block_each_others_snapshots() {
        let settings = CounterStrafingSettings::default();
        let shared = SharedInputAnalysis::new(&settings);
        let recoil_guard = shared.recoil.lock().unwrap();
        let air_reader = shared.clone();
        let (tx, rx) = std::sync::mpsc::channel();

        let handle = std::thread::spawn(move || {
            let snapshot = air_reader.air_sync_snapshot(0.0);
            tx.send(snapshot.listening).unwrap();
        });

        assert!(rx
            .recv_timeout(std::time::Duration::from_millis(100))
            .is_ok());
        drop(recoil_guard);
        handle.join().unwrap();
    }

    #[test]
    fn shared_recoil_batch_accepts_8000hz_without_touching_air_stats() {
        let settings = CounterStrafingSettings::default();
        let shared = SharedInputAnalysis::new(&settings);
        shared.set_recoil_enabled(true);
        shared.set_air_sync_enabled(false);
        let context = context();
        let mut events = Vec::with_capacity(4_002);
        events.push(raw(
            RawInputKind::MouseButton {
                button: 0,
                is_down: true,
            },
            0.0,
        ));
        for index in 1..=4_000 {
            events.push(raw(
                RawInputKind::MouseMove { dx: 1, dy: -1 },
                index as f64 / 8_000.0,
            ));
        }
        events.push(raw(
            RawInputKind::MouseButton {
                button: 0,
                is_down: false,
            },
            0.5,
        ));

        shared.handle_recoil_events(&events, &context, 0);
        shared.tick_recoil(0.7, &context, 0);

        let recoil = shared.recoil_snapshot();
        let air = shared.air_sync_snapshot(0.7);
        assert_eq!(recoil.session_sample_count, 1);
        assert!((recoil.last_trace.unwrap().total_x - 4_000.0).abs() <= 1.0);
        assert_eq!(air.valid_jump_count, 0);
        assert!(air.recent_records.is_empty());
    }

    #[test]
    fn matched_direction_changes_count_as_air_accels() {
        let settings = CounterStrafingSettings::default();
        let engine = SharedInputAnalysis::new(&settings);
        engine.set_air_sync_enabled(true);
        let context = context();
        engine.handle_event(
            raw(
                RawInputKind::Key {
                    vk: 0x41,
                    is_down: true,
                },
                0.0,
            ),
            &context,
            0,
        );
        engine.handle_event(
            raw(
                RawInputKind::Key {
                    vk: 0x20,
                    is_down: true,
                },
                0.0,
            ),
            &context,
            0,
        );
        for index in 1..=20 {
            engine.handle_event(
                raw(
                    RawInputKind::MouseMove { dx: -3, dy: 0 },
                    index as f64 * AIR_BIN_SECS,
                ),
                &context,
                0,
            );
        }
        assert_eq!(engine.air_sync_snapshot(0.16).current_accel_count, 1);

        engine.handle_event(
            raw(
                RawInputKind::Key {
                    vk: 0x41,
                    is_down: false,
                },
                0.17,
            ),
            &context,
            0,
        );
        engine.handle_event(
            raw(
                RawInputKind::Key {
                    vk: 0x44,
                    is_down: true,
                },
                0.17,
            ),
            &context,
            0,
        );
        for index in 22..=45 {
            engine.handle_event(
                raw(
                    RawInputKind::MouseMove { dx: 3, dy: 0 },
                    index as f64 * AIR_BIN_SECS,
                ),
                &context,
                0,
            );
        }
        let live = engine.air_sync_snapshot(0.36);
        assert_eq!(live.current_accel_count, 2);

        engine.tick(0.8, &context, 0);
        let finished = engine.air_sync_snapshot(0.8);
        assert_eq!(finished.current_accel_count, 2);
        assert_eq!(finished.last_record.unwrap().accel_count, 2);
        assert_eq!(finished.session_accel_count, 2);
    }

    fn enhanced_context() -> InputAnalysisContext {
        InputAnalysisContext {
            allowed: true,
            recoil_allowed: true,
            input_only: false,
        }
    }

    fn fire(engine: &SharedInputAnalysis, context: &InputAnalysisContext, down: bool, time: f64) {
        engine.handle_event(
            raw(
                RawInputKind::MouseButton {
                    button: 0,
                    is_down: down,
                },
                time,
            ),
            context,
            0,
        );
    }

    fn move_mouse(
        engine: &SharedInputAnalysis,
        context: &InputAnalysisContext,
        dx: i32,
        dy: i32,
        time: f64,
    ) {
        engine.handle_event(raw(RawInputKind::MouseMove { dx, dy }, time), context, 0);
    }

    fn spray(
        engine: &SharedInputAnalysis,
        context: &InputAnalysisContext,
        start: f64,
        end: f64,
        dx: i32,
        dy: i32,
    ) {
        let mut time = start;
        while time <= end {
            move_mouse(engine, context, dx, dy, time);
            time += RECOIL_BIN_SECS;
        }
    }

    fn finish_recoil(
        engine: &SharedInputAnalysis,
        context: &InputAnalysisContext,
        released_at: f64,
    ) {
        fire(engine, context, false, released_at);
        engine.tick(released_at + RECOIL_FINISH_DELAY_SECS + 0.001, context, 0);
    }

    #[test]
    fn enhanced_dry_fire_without_ammo_drop_is_discarded() {
        let engine = SharedInputAnalysis::new(&CounterStrafingSettings::default());
        engine.set_recoil_enabled(true);
        let context = enhanced_context();
        fire(&engine, &context, true, 0.0);
        spray(&engine, &context, 0.0, 0.2, 0, -4);
        finish_recoil(&engine, &context, 0.2);
        let snapshot = engine.recoil_snapshot();
        assert_eq!(snapshot.session_sample_count, 0);
        assert!(!snapshot.sample_valid);
        assert!(snapshot.invalid_reason.is_some());
    }

    #[test]
    fn enhanced_mode_clips_to_last_ammo_drop_upper_bound() {
        let engine = SharedInputAnalysis::new(&CounterStrafingSettings::default());
        engine.set_recoil_enabled(true);
        let context = enhanced_context();
        fire(&engine, &context, true, 0.0);
        spray(&engine, &context, 0.0, 0.32, 0, -3);
        engine.observe_ammo_drops(&[AmmoDropObservation {
            seq: 1,
            weapon_name: "weapon_ak47".into(),
            previous_ammo: 1,
            ammo: 0,
            interval_start_secs: 0.28,
            interval_end_secs: 0.32,
        }]);
        spray(&engine, &context, 0.34, 0.52, 80, 20);
        finish_recoil(&engine, &context, 0.52);
        let record = engine.recoil_snapshot().last_trace.unwrap();
        assert_eq!(
            record.shot_confirmation_mode,
            RecoilShotConfirmationMode::GsiAmmoDrop
        );
        assert!(record.trimmed_tail_ms > 100.0);
        assert!(record.total_x.abs() < 40.0);
        assert_eq!(record.trim_reason, RecoilTrimReason::GsiTailBound);
    }

    #[test]
    fn enhanced_mode_accepts_a_delayed_gsi_packet_before_finish() {
        let engine = SharedInputAnalysis::new(&CounterStrafingSettings::default());
        engine.set_recoil_enabled(true);
        let context = enhanced_context();
        fire(&engine, &context, true, 0.0);
        spray(&engine, &context, 0.0, 0.48, 1, -3);
        fire(&engine, &context, false, 0.50);
        engine.observe_ammo_drops(&[AmmoDropObservation {
            seq: 4,
            weapon_name: "weapon_ak47".into(),
            previous_ammo: 18,
            ammo: 17,
            interval_start_secs: 0.46,
            interval_end_secs: 0.56,
        }]);
        engine.tick(0.581, &context, 0);
        let snapshot = engine.recoil_snapshot();
        let record = snapshot.last_trace.unwrap();
        assert_eq!(
            record.shot_confirmation_mode,
            RecoilShotConfirmationMode::GsiAmmoDrop
        );
        assert_eq!(snapshot.session_sample_count, 1);
    }

    #[test]
    fn enhanced_mode_clips_a_changepoint_inside_the_gsi_window() {
        let engine = SharedInputAnalysis::new(&CounterStrafingSettings::default());
        engine.set_recoil_enabled(true);
        let context = enhanced_context();
        fire(&engine, &context, true, 0.0);
        spray(&engine, &context, 0.0, 0.40, 0, -3);
        spray(&engine, &context, 0.40, 0.44, 0, -3);
        spray(&engine, &context, 0.45, 0.50, 90, 0);
        engine.observe_ammo_drops(&[AmmoDropObservation {
            seq: 8,
            weapon_name: "weapon_ak47".into(),
            previous_ammo: 12,
            ammo: 11,
            interval_start_secs: 0.40,
            interval_end_secs: 0.50,
        }]);
        finish_recoil(&engine, &context, 0.50);
        let record = engine.recoil_snapshot().last_trace.unwrap();
        assert_eq!(
            record.shot_confirmation_mode,
            RecoilShotConfirmationMode::GsiAmmoDrop
        );
        assert!(
            record.trim_reason == RecoilTrimReason::GsiChangePoint
                || record.trim_reason == RecoilTrimReason::GsiTailBound
        );
        assert!(record.total_x.abs() < 80.0);
    }

    #[test]
    fn basic_mode_trims_a_high_confidence_tail_outlier() {
        let engine = SharedInputAnalysis::new(&CounterStrafingSettings::default());
        engine.set_recoil_enabled(true);
        let context = context();
        fire(&engine, &context, true, 0.0);
        spray(&engine, &context, 0.0, 0.36, 0, -3);
        spray(&engine, &context, 0.36, 0.42, 0, 0);
        spray(&engine, &context, 0.43, 0.52, 70, 0);
        finish_recoil(&engine, &context, 0.52);
        let record = engine.recoil_snapshot().last_trace.unwrap();
        assert_eq!(record.trim_reason, RecoilTrimReason::BasicOutlier);
        assert!(record.trimmed_tail_ms > 40.0);
        assert!(record.total_x.abs() < 80.0);
    }

    #[test]
    fn basic_mode_keeps_normal_spray_gaps() {
        let engine = SharedInputAnalysis::new(&CounterStrafingSettings::default());
        engine.set_recoil_enabled(true);
        let context = context();
        fire(&engine, &context, true, 0.0);
        let mut time = 0.0;
        while time <= 0.48 {
            let in_gap = (time * 50.0) as i32 % 5 == 4;
            move_mouse(&engine, &context, 0, if in_gap { 0 } else { -3 }, time);
            time += RECOIL_BIN_SECS;
        }
        finish_recoil(&engine, &context, 0.48);
        let record = engine.recoil_snapshot().last_trace.unwrap();
        assert_eq!(record.trim_reason, RecoilTrimReason::None);
        assert!(record.trimmed_tail_ms < 1.0);
        assert!((record.duration_ms - record.raw_duration_ms).abs() < 1.0);
    }

    #[test]
    fn disable_flips_the_gate_while_the_analyzer_lock_is_held() {
        let shared = SharedInputAnalysis::new(&CounterStrafingSettings::default());
        let guard = shared.air_sync.lock().unwrap();
        let clone = shared.clone();
        let started = std::time::Instant::now();
        assert!(clone
            .try_set_air_sync_enabled(false, std::time::Duration::from_millis(40))
            .is_ok());
        assert!(started.elapsed() < std::time::Duration::from_millis(200));
        drop(guard);
        assert!(!clone.air_sync_snapshot(0.2).listening);
    }

    #[test]
    fn concurrent_snapshots_complete_during_512_event_batches() {
        let shared = SharedInputAnalysis::new(&CounterStrafingSettings::default());
        shared.set_air_sync_enabled(true);
        shared.set_recoil_enabled(true);
        let producer = shared.clone();
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let stop_for_thread = stop.clone();
        let handle = std::thread::spawn(move || {
            let context = context();
            let mut events = Vec::with_capacity(512);
            while !stop_for_thread.load(std::sync::atomic::Ordering::Relaxed) {
                events.clear();
                for index in 0..512 {
                    events.push(raw(
                        RawInputKind::MouseMove { dx: -1, dy: 0 },
                        index as f64 * 0.001,
                    ));
                }
                producer.handle_air_sync_events(&events, &context, 0);
                producer.handle_recoil_events(&events, &context, 0);
            }
        });
        let started = std::time::Instant::now();
        for _ in 0..40 {
            let _ = shared.air_sync_snapshot(0.2);
            let _ = shared.recoil_snapshot();
        }
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
        handle.join().unwrap();
        let disable_started = std::time::Instant::now();
        shared
            .try_set_air_sync_enabled(false, std::time::Duration::from_millis(400))
            .unwrap();
        shared
            .try_set_recoil_enabled(false, std::time::Duration::from_millis(400))
            .unwrap();
        assert!(started.elapsed() < std::time::Duration::from_secs(2));
        assert!(disable_started.elapsed() < std::time::Duration::from_millis(400));
        assert!(!shared.air_sync_snapshot(0.2).listening);
        assert!(!shared.recoil_snapshot().listening);
    }

    #[test]
    fn stale_input_only_fallback_keeps_a_normal_spray() {
        let engine = SharedInputAnalysis::new(&CounterStrafingSettings::default());
        engine.set_recoil_enabled(true);
        let context = context();
        fire(&engine, &context, true, 0.0);
        spray(&engine, &context, 0.0, 0.36, 0, -3);
        finish_recoil(&engine, &context, 0.36);
        let snapshot = engine.recoil_snapshot();
        let record = snapshot.last_trace.unwrap();
        assert_eq!(snapshot.session_sample_count, 1);
        assert!(record.input_only);
        assert_eq!(record.trim_reason, RecoilTrimReason::None);
        assert_eq!(
            record.shot_confirmation_mode,
            RecoilShotConfirmationMode::None
        );
    }

    #[test]
    fn enhanced_mode_keeps_last_drop_bound_after_reload_motion() {
        let engine = SharedInputAnalysis::new(&CounterStrafingSettings::default());
        engine.set_recoil_enabled(true);
        let context = enhanced_context();
        fire(&engine, &context, true, 0.0);
        spray(&engine, &context, 0.0, 0.30, 0, -3);
        engine.observe_ammo_drops(&[AmmoDropObservation {
            seq: 2,
            weapon_name: "weapon_ak47".into(),
            previous_ammo: 1,
            ammo: 0,
            interval_start_secs: 0.26,
            interval_end_secs: 0.30,
        }]);
        spray(&engine, &context, 0.32, 0.50, 40, 12);
        finish_recoil(&engine, &context, 0.50);
        let record = engine.recoil_snapshot().last_trace.unwrap();
        assert_eq!(
            record.shot_confirmation_mode,
            RecoilShotConfirmationMode::GsiAmmoDrop
        );
        assert_eq!(record.trim_reason, RecoilTrimReason::GsiTailBound);
        assert!(record.trimmed_tail_ms > 100.0);
        assert!(record.total_x.abs() < 50.0);
    }
}
