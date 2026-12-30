use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BindingRole {
    Forward,
    Back,
    Left,
    Right,
    Crouch,
    Fire,
    JumpPrimary,
    JumpSecondary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WheelDirection {
    Up,
    Down,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RawInputKind {
    Key { vk: u16, is_down: bool },
    MouseButton { button: u8, is_down: bool },
    MouseMove { dx: i32, dy: i32 },
    Wheel { direction: WheelDirection },
}

/// Fixed-size event emitted by the single Raw Input registration.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RawInputEvent {
    pub kind: RawInputKind,
    pub time_secs: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RawInputDiagnostics {
    #[serde(default)]
    pub received_events: u64,
    #[serde(default)]
    pub relevant_events: u64,
    #[serde(default)]
    pub dropped_events: u64,
    #[serde(default)]
    pub last_input_age_ms: Option<f64>,
    #[serde(default)]
    pub queue_peak: u64,
}

impl RawInputEvent {
    pub fn legacy_event(self) -> Option<InputEvent> {
        match self.kind {
            RawInputKind::Key { vk, is_down } => Some(InputEvent {
                source: InputSource::Keyboard(vk),
                is_down,
                time_secs: self.time_secs,
            }),
            RawInputKind::MouseButton { button, is_down } => Some(InputEvent {
                source: InputSource::Mouse(button),
                is_down,
                time_secs: self.time_secs,
            }),
            RawInputKind::MouseMove { .. } | RawInputKind::Wheel { .. } => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum InputBinding {
    Keyboard {
        vk: u16,
        label: String,
    },
    Mouse {
        button: u8,
        label: String,
    },
    Wheel {
        direction: WheelDirection,
        label: String,
    },
    Disabled {
        label: String,
    },
}

impl InputBinding {
    pub fn keyboard(vk: u16, label: impl Into<String>) -> Self {
        Self::Keyboard {
            vk,
            label: label.into(),
        }
    }

    pub fn mouse(button: u8, label: impl Into<String>) -> Self {
        Self::Mouse {
            button,
            label: label.into(),
        }
    }

    pub fn wheel(direction: WheelDirection, label: impl Into<String>) -> Self {
        Self::Wheel {
            direction,
            label: label.into(),
        }
    }

    pub fn label(&self) -> &str {
        match self {
            Self::Keyboard { label, .. }
            | Self::Mouse { label, .. }
            | Self::Wheel { label, .. }
            | Self::Disabled { label } => label,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CounterStrafingKeyMap {
    pub forward: InputBinding,
    pub back: InputBinding,
    pub right: InputBinding,
    pub left: InputBinding,
    pub crouch: InputBinding,
    pub fire: InputBinding,
    #[serde(default = "default_jump_primary_binding")]
    pub jump_primary: InputBinding,
    #[serde(default = "default_jump_secondary_binding")]
    pub jump_secondary: InputBinding,
}

fn default_jump_primary_binding() -> InputBinding {
    InputBinding::keyboard(0x20, "Space")
}

fn default_jump_secondary_binding() -> InputBinding {
    InputBinding::wheel(WheelDirection::Down, "滚轮下")
}

impl Default for CounterStrafingKeyMap {
    fn default() -> Self {
        Self {
            forward: InputBinding::keyboard(0x57, "W"),
            back: InputBinding::keyboard(0x53, "S"),
            left: InputBinding::keyboard(0x41, "A"),
            right: InputBinding::keyboard(0x44, "D"),
            crouch: InputBinding::keyboard(0x11, "Ctrl"),
            fire: InputBinding::mouse(0, "鼠标左键"),
            jump_primary: default_jump_primary_binding(),
            jump_secondary: default_jump_secondary_binding(),
        }
    }
}

impl CounterStrafingKeyMap {
    pub fn binding_for_role(&self, role: BindingRole) -> &InputBinding {
        match role {
            BindingRole::Forward => &self.forward,
            BindingRole::Back => &self.back,
            BindingRole::Left => &self.left,
            BindingRole::Right => &self.right,
            BindingRole::Crouch => &self.crouch,
            BindingRole::Fire => &self.fire,
            BindingRole::JumpPrimary => &self.jump_primary,
            BindingRole::JumpSecondary => &self.jump_secondary,
        }
    }

    pub fn set_binding(&mut self, role: BindingRole, binding: InputBinding) {
        match role {
            BindingRole::Forward => self.forward = binding,
            BindingRole::Back => self.back = binding,
            BindingRole::Left => self.left = binding,
            BindingRole::Right => self.right = binding,
            BindingRole::Crouch => self.crouch = binding,
            BindingRole::Fire => self.fire = binding,
            BindingRole::JumpPrimary => self.jump_primary = binding,
            BindingRole::JumpSecondary => self.jump_secondary = binding,
        }
    }

    pub fn role_for_binding(&self, binding: &InputBinding) -> Option<BindingRole> {
        let roles = [
            BindingRole::Forward,
            BindingRole::Back,
            BindingRole::Left,
            BindingRole::Right,
            BindingRole::Crouch,
            BindingRole::Fire,
            BindingRole::JumpPrimary,
            BindingRole::JumpSecondary,
        ];
        roles
            .into_iter()
            .find(|role| self.binding_for_role(*role) == binding)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ShootingErrorReason {
    Crouching,
    NoMovement,
    SingleDirectionHeld,
    MultipleDirectionsHeld,
    RecentStop,
    AxisConflict,
    CounterStrafeBraking,
    NaturalDeceleration,
    CrouchGrace,
    LowSpeedMovement,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FireSampleKind {
    FireDown,
    FireHeld,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SampleContextMode {
    Basic,
    Enhanced,
}

impl Default for SampleContextMode {
    fn default() -> Self {
        Self::Basic
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GsiConnectionState {
    Disabled,
    NotConfigured,
    WaitingForGame,
    Connected,
    Stale,
    PortConflict,
    Error,
}

impl Default for GsiConnectionState {
    fn default() -> Self {
        Self::Disabled
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GsiIgnoredCounts {
    pub non_firearm: u64,
    pub invalid_context: u64,
    pub not_foreground: u64,
    pub dead_or_spectating: u64,
    pub empty_magazine: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GsiStatus {
    pub enabled: bool,
    pub configured: bool,
    pub connection_state: GsiConnectionState,
    pub restart_required: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub config_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_update_age_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_weapon: Option<String>,
    #[serde(default)]
    pub ignored: GsiIgnoredCounts,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AssessmentAxis {
    Horizontal,
    Vertical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AssessmentTiming {
    Early,
    Late,
    Perfect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HudContentMode {
    All,
    ChartOnly,
    TextOnly,
}

impl Default for HudContentMode {
    fn default() -> Self {
        Self::All
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AssessmentChartType {
    Line,
    Scatter,
}

impl Default for AssessmentChartType {
    fn default() -> Self {
        Self::Line
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CounterStrafingAssessmentRecord {
    pub axis: AssessmentAxis,
    pub from_key: String,
    pub to_key: String,
    pub diff_ms: f64,
    pub timing: AssessmentTiming,
    pub timing_label: String,
    pub is_perfect: bool,
    pub is_success: bool,
    pub timestamp_ms: u64,
    /// 原方向键从按下到松开的时长；旧样本或漏掉按下事件时为空。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_key_hold_ms: Option<f64>,
    #[serde(default)]
    pub context_mode: SampleContextMode,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CounterStrafingAssessmentSnapshot {
    #[serde(default = "default_locale")]
    pub locale: String,
    pub active: bool,
    pub listening: bool,
    pub hud_visible: bool,
    #[serde(default)]
    pub hud_locked: bool,
    #[serde(default)]
    pub records: Vec<CounterStrafingAssessmentRecord>,
    #[serde(default)]
    pub avg_diff_ms: f64,
    #[serde(default)]
    pub success_rate: f64,
    #[serde(default)]
    pub std_dev_ms: f64,
    #[serde(default)]
    pub tendency: String,
    #[serde(default)]
    pub tendency_label: String,
    #[serde(default)]
    pub last_record: Option<CounterStrafingAssessmentRecord>,
    #[serde(default = "default_hud_stat_text_scale")]
    pub hud_stat_text_scale: f64,
    #[serde(default = "default_hud_line_stroke_width")]
    pub hud_line_stroke_width: f64,
    #[serde(default = "default_hud_chart_opacity")]
    pub hud_assessment_chart_opacity: f64,
    #[serde(default = "default_hud_chart_opacity")]
    pub hud_shooting_chart_opacity: f64,
    #[serde(default)]
    pub hud_content_mode: HudContentMode,
    #[serde(default)]
    pub assessment_chart_type: AssessmentChartType,
    #[serde(default = "default_hud_background_color")]
    pub hud_background_color: String,
}

impl Default for CounterStrafingAssessmentSnapshot {
    fn default() -> Self {
        Self {
            locale: default_locale(),
            active: false,
            listening: false,
            hud_visible: false,
            hud_locked: false,
            records: Vec::new(),
            avg_diff_ms: 0.0,
            success_rate: 0.0,
            std_dev_ms: 0.0,
            tendency: "normal".to_string(),
            tendency_label: "正常".to_string(),
            last_record: None,
            hud_stat_text_scale: default_hud_stat_text_scale(),
            hud_line_stroke_width: default_hud_line_stroke_width(),
            hud_assessment_chart_opacity: default_hud_chart_opacity(),
            hud_shooting_chart_opacity: default_hud_chart_opacity(),
            hud_content_mode: HudContentMode::default(),
            assessment_chart_type: AssessmentChartType::default(),
            hud_background_color: default_hud_background_color(),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TracePoint {
    /// Normalized time in the inclusive range 0..=1.
    pub t: f64,
    /// Cumulative raw mouse counts. These values are never amplitude-normalized.
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RecoilTrimReason {
    #[default]
    None,
    GsiTailBound,
    GsiChangePoint,
    BasicOutlier,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RecoilShotConfirmationMode {
    #[default]
    None,
    GsiAmmoDrop,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecoilTraceRecord {
    pub timestamp_ms: u64,
    pub duration_ms: f64,
    #[serde(default)]
    pub input_only: bool,
    #[serde(default)]
    pub points: Vec<TracePoint>,
    #[serde(default)]
    pub total_x: f64,
    #[serde(default)]
    pub total_y: f64,
    #[serde(default)]
    pub raw_duration_ms: f64,
    #[serde(default)]
    pub trimmed_tail_ms: f64,
    #[serde(default)]
    pub trim_reason: RecoilTrimReason,
    #[serde(default)]
    pub shot_confirmation_mode: RecoilShotConfirmationMode,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecoilTraceSnapshot {
    #[serde(default)]
    pub revision: u64,
    #[serde(default)]
    pub listening: bool,
    #[serde(default)]
    pub active: bool,
    #[serde(default)]
    pub context_allowed: bool,
    #[serde(default)]
    pub input_only: bool,
    #[serde(default)]
    pub sample_valid: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub invalid_reason: Option<String>,
    #[serde(default)]
    pub dropped_input_events: u64,
    #[serde(default)]
    pub input_diagnostics: RawInputDiagnostics,
    #[serde(default)]
    pub hud_visible: bool,
    #[serde(default)]
    pub hud_locked: bool,
    #[serde(default = "default_hud_chart_opacity")]
    pub hud_opacity: f64,
    #[serde(default = "default_hud_background_color")]
    pub hud_background_color: String,
    #[serde(default = "default_recoil_trace_counts_per_pixel")]
    pub counts_per_pixel: f64,
    #[serde(default = "default_recoil_trace_stroke_width")]
    pub stroke_width: f64,
    #[serde(default = "default_recoil_trace_stroke_color")]
    pub stroke_color: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub live_trace: Option<RecoilTraceRecord>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_trace: Option<RecoilTraceRecord>,
    #[serde(default)]
    pub session_sample_count: usize,
    #[serde(default)]
    pub vertical_compensation: f64,
    #[serde(default)]
    pub recent_traces: Vec<RecoilTraceRecord>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AirStrafeDirectionState {
    Idle,
    LeftMatched,
    RightMatched,
    LeftOpposed,
    RightOpposed,
    BothKeys,
    NoKey,
    BelowThreshold,
}

impl Default for AirStrafeDirectionState {
    fn default() -> Self {
        Self::Idle
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AirStrafeSyncRecord {
    #[serde(default)]
    pub model_version: u32,
    pub timestamp_ms: u64,
    pub duration_ms: f64,
    pub sync_rate: f64,
    #[serde(default)]
    pub coordination_rate: f64,
    pub coverage_rate: f64,
    #[serde(default)]
    pub opposed_rate: f64,
    #[serde(default)]
    pub overlap_rate: f64,
    #[serde(default)]
    pub dead_air_rate: f64,
    pub valid_turn_ms: f64,
    pub matched_ms: f64,
    #[serde(default)]
    pub accel_count: u32,
    pub switch_error_ms: f64,
    #[serde(default)]
    pub switch_offset_ms: f64,
    #[serde(default)]
    pub switch_sample_count: u32,
    #[serde(default)]
    pub missed_switch_count: u32,
    pub rated: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub invalid_reason: Option<String>,
    #[serde(default)]
    pub input_only: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AirStrafeSyncSnapshot {
    #[serde(default)]
    pub model_version: u32,
    #[serde(default)]
    pub revision: u64,
    #[serde(default)]
    pub listening: bool,
    #[serde(default)]
    pub active: bool,
    #[serde(default)]
    pub context_allowed: bool,
    #[serde(default)]
    pub input_only: bool,
    #[serde(default)]
    pub current_sync_rate: f64,
    #[serde(default)]
    pub current_coordination_rate: f64,
    #[serde(default)]
    pub current_coverage_rate: f64,
    #[serde(default)]
    pub current_accel_count: u32,
    #[serde(default)]
    pub elapsed_ms: f64,
    #[serde(default = "default_air_sync_window_ms")]
    pub inferred_window_ms: f64,
    #[serde(default)]
    pub direction_state: AirStrafeDirectionState,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_record: Option<AirStrafeSyncRecord>,
    #[serde(default)]
    pub session_sync_rate: f64,
    #[serde(default)]
    pub session_coordination_rate: f64,
    #[serde(default)]
    pub session_coverage_rate: f64,
    #[serde(default)]
    pub session_accel_count: u32,
    #[serde(default)]
    pub valid_jump_count: usize,
    #[serde(default)]
    pub dropped_input_events: u64,
    #[serde(default)]
    pub input_diagnostics: RawInputDiagnostics,
    #[serde(default)]
    pub hud_visible: bool,
    #[serde(default)]
    pub hud_locked: bool,
    #[serde(default = "default_hud_chart_opacity")]
    pub hud_opacity: f64,
    #[serde(default = "default_hud_background_color")]
    pub hud_background_color: String,
    #[serde(default = "default_left_key_label")]
    pub left_key_label: String,
    #[serde(default = "default_right_key_label")]
    pub right_key_label: String,
    #[serde(default)]
    pub recent_records: Vec<AirStrafeSyncRecord>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HudLayoutMode {
    Panel,
    Canvas,
}

impl Default for HudLayoutMode {
    fn default() -> Self {
        Self::Panel
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HudModulePlacement {
    pub id: String,
    #[serde(default = "default_true")]
    pub visible: bool,
    #[serde(default)]
    pub locked: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub monitor_id: Option<String>,
    #[serde(default)]
    pub u: f64,
    #[serde(default)]
    pub v: f64,
    #[serde(default = "default_module_width")]
    pub width: f64,
    #[serde(default = "default_module_height")]
    pub height: f64,
    #[serde(default = "default_hud_chart_opacity")]
    pub opacity: f64,
    #[serde(default)]
    pub z_index: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HudLayoutProfile {
    #[serde(default)]
    pub mode: HudLayoutMode,
    #[serde(default = "default_canvas_width")]
    pub canvas_width: f64,
    #[serde(default = "default_canvas_height")]
    pub canvas_height: f64,
    #[serde(default)]
    pub modules: Vec<HudModulePlacement>,
}

impl Default for HudLayoutProfile {
    fn default() -> Self {
        Self {
            mode: HudLayoutMode::Panel,
            canvas_width: default_canvas_width(),
            canvas_height: default_canvas_height(),
            modules: default_hud_modules(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HudLayoutDocument {
    #[serde(default = "default_layout_version")]
    pub version: u32,
    #[serde(default)]
    pub game_bar_mode: HudLayoutMode,
    #[serde(default)]
    pub desktop: HudLayoutProfile,
    #[serde(default)]
    pub game_bar_panel: HudLayoutProfile,
    #[serde(default = "default_gamebar_canvas_profile")]
    pub game_bar_canvas: HudLayoutProfile,
}

impl Default for HudLayoutDocument {
    fn default() -> Self {
        Self {
            version: default_layout_version(),
            game_bar_mode: HudLayoutMode::Panel,
            desktop: default_gamebar_canvas_profile(),
            game_bar_panel: default_gamebar_panel_profile(),
            game_bar_canvas: default_gamebar_canvas_profile(),
        }
    }
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LegacyGameBarSettings {
    #[serde(default = "default_true")]
    pub gamebar_show_assessment_chart: bool,
    #[serde(default = "default_true")]
    pub gamebar_show_shooting_chart: bool,
    #[serde(default = "default_gamebar_assessment_ratio")]
    pub gamebar_assessment_ratio: f64,
    #[serde(default = "default_true")]
    pub gamebar_assessment_on_top: bool,
    #[serde(default)]
    pub gamebar_layout_mode: HudLayoutMode,
}

impl Default for LegacyGameBarSettings {
    fn default() -> Self {
        Self {
            gamebar_show_assessment_chart: true,
            gamebar_show_shooting_chart: true,
            gamebar_assessment_ratio: default_gamebar_assessment_ratio(),
            gamebar_assessment_on_top: true,
            gamebar_layout_mode: HudLayoutMode::Panel,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CounterStrafingWidgetSettings {
    #[serde(default = "default_true")]
    pub show_assessment_chart: bool,
    #[serde(default = "default_true")]
    pub show_shooting_chart: bool,
    #[serde(default = "default_gamebar_assessment_ratio")]
    pub assessment_ratio: f64,
    #[serde(default = "default_true")]
    pub assessment_on_top: bool,
}

impl Default for CounterStrafingWidgetSettings {
    fn default() -> Self {
        Self {
            show_assessment_chart: true,
            show_shooting_chart: true,
            assessment_ratio: default_gamebar_assessment_ratio(),
            assessment_on_top: true,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WidgetRuntimeSnapshot {
    #[serde(default)]
    pub width: f64,
    #[serde(default)]
    pub height: f64,
    #[serde(default)]
    pub dpi_scale: f64,
    #[serde(default)]
    pub x: f64,
    #[serde(default)]
    pub y: f64,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub click_through: bool,
    #[serde(default)]
    pub mode: HudLayoutMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub platform_limit: Option<String>,
    #[serde(default)]
    pub layout_revision: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resize_request_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resize_result: Option<String>,
}

/// Game Bar Widget IPC：评估字段扁平化在根级，开枪稳定数据在 `shooting` 子对象。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShootingHudIpcSnapshot {
    #[serde(default)]
    pub listening: bool,
    #[serde(default)]
    pub shot_records: Vec<ShootingErrorRecord>,
    #[serde(default)]
    pub avg_error: f64,
    #[serde(default)]
    pub stable_rate: f64,
    #[serde(default = "default_true")]
    pub hud_show_stable_bars: bool,
    #[serde(default = "default_true")]
    pub hud_show_tap_markers: bool,
    #[serde(default)]
    pub last_shot: Option<ShootingErrorRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameBarWidgetFrame {
    pub id: String,
    #[serde(default = "default_true")]
    pub visible: bool,
    #[serde(default)]
    pub x: f64,
    #[serde(default)]
    pub y: f64,
    #[serde(default = "default_module_width")]
    pub width: f64,
    #[serde(default = "default_module_height")]
    pub height: f64,
    #[serde(default = "default_hud_chart_opacity")]
    pub opacity: f64,
    #[serde(default)]
    pub z_index: i32,
}

/// Game Bar Widget 布局：显示开关与上下占比。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameBarWidgetLayout {
    #[serde(default)]
    pub mode: HudLayoutMode,
    #[serde(default = "default_canvas_width")]
    pub canvas_width: f64,
    #[serde(default = "default_canvas_height")]
    pub canvas_height: f64,
    #[serde(default)]
    pub modules: Vec<HudModulePlacement>,
    #[serde(default)]
    pub frames: Vec<GameBarWidgetFrame>,
    #[serde(default = "default_true")]
    pub show_assessment_chart: bool,
    #[serde(default = "default_true")]
    pub show_shooting_chart: bool,
    #[serde(default = "default_gamebar_assessment_ratio")]
    pub assessment_ratio: f64,
    #[serde(default = "default_true")]
    pub assessment_on_top: bool,
    #[serde(default = "default_hud_stat_text_scale")]
    pub stat_text_scale: f64,
    #[serde(default = "default_hud_line_stroke_width")]
    pub line_stroke_width: f64,
    #[serde(default = "default_hud_chart_opacity")]
    pub assessment_chart_opacity: f64,
    #[serde(default = "default_hud_chart_opacity")]
    pub shooting_chart_opacity: f64,
    #[serde(default)]
    pub content_mode: HudContentMode,
    #[serde(default)]
    pub assessment_chart_type: AssessmentChartType,
    #[serde(default = "default_hud_background_color")]
    pub hud_assessment_background_color: String,
    #[serde(default = "default_hud_background_color")]
    pub hud_shooting_background_color: String,
    #[serde(default = "default_hud_background_color")]
    pub recoil_trace_hud_background_color: String,
    #[serde(default = "default_hud_background_color")]
    pub air_strafe_sync_hud_background_color: String,
    #[serde(default)]
    pub revision: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resize_request_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub requested_width: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub requested_height: Option<f64>,
}

impl Default for GameBarWidgetLayout {
    fn default() -> Self {
        Self {
            mode: HudLayoutMode::Panel,
            canvas_width: default_canvas_width(),
            canvas_height: default_canvas_height(),
            modules: default_hud_modules(),
            frames: Vec::new(),
            show_assessment_chart: true,
            show_shooting_chart: true,
            assessment_ratio: default_gamebar_assessment_ratio(),
            assessment_on_top: default_true(),
            stat_text_scale: default_hud_stat_text_scale(),
            line_stroke_width: default_hud_line_stroke_width(),
            assessment_chart_opacity: default_hud_chart_opacity(),
            shooting_chart_opacity: default_hud_chart_opacity(),
            content_mode: HudContentMode::default(),
            assessment_chart_type: AssessmentChartType::default(),
            hud_assessment_background_color: default_hud_background_color(),
            hud_shooting_background_color: default_hud_background_color(),
            recoil_trace_hud_background_color: default_hud_background_color(),
            air_strafe_sync_hud_background_color: default_hud_background_color(),
            revision: 0,
            resize_request_id: None,
            requested_width: None,
            requested_height: None,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameBarIpcSnapshot {
    #[serde(flatten)]
    pub assessment: CounterStrafingAssessmentSnapshot,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shooting: Option<ShootingHudIpcSnapshot>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recoil_trace: Option<RecoilTraceSnapshot>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub air_strafe_sync: Option<AirStrafeSyncSnapshot>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub moving_crosshair: Option<MovingCrosshairSnapshot>,
    #[serde(default)]
    pub layout: GameBarWidgetLayout,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MovingCrosshairSnapshot {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub listening: bool,
    #[serde(default)]
    pub speed_ratio: f64,
    #[serde(default)]
    pub estimated_speed_units: f64,
    #[serde(default)]
    pub weapon_max_speed_units: f64,
    #[serde(default)]
    pub accuracy_threshold_units: f64,
    #[serde(default)]
    pub accurate: bool,
    #[serde(default)]
    pub crouching: bool,
    #[serde(default)]
    pub walking: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weapon_name: Option<String>,
    #[serde(default = "default_true")]
    pub show_speed: bool,
    #[serde(default = "default_moving_crosshair_base_gap_px")]
    pub base_gap_px: f64,
    #[serde(default = "default_moving_crosshair_max_gap_px")]
    pub max_gap_px: f64,
    #[serde(default = "default_moving_crosshair_length_px")]
    pub length_px: f64,
    #[serde(default = "default_moving_crosshair_thickness_px")]
    pub thickness_px: f64,
    #[serde(default = "default_true")]
    pub dynamic: bool,
    #[serde(default = "default_moving_crosshair_accurate_color")]
    pub accurate_color: String,
    #[serde(default = "default_moving_crosshair_moving_color")]
    pub moving_color: String,
    #[serde(default)]
    pub offset_x_px: f64,
    #[serde(default)]
    pub offset_y_px: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ShootingErrorRecord {
    pub error: f64,
    pub score_label: String,
    pub reason: ShootingErrorReason,
    pub movement_keys_down: u8,
    pub crouching: bool,
    pub last_stop_age_ms: f64,
    pub timing_diff_ms: f64,
    pub fire_held: bool,
    pub sample_kind: FireSampleKind,
    pub is_stable: bool,
    pub timestamp_ms: u64,
    #[serde(default)]
    pub estimated_speed: f64,
    #[serde(default)]
    pub accuracy_threshold: f64,
    #[serde(default)]
    pub speed_ratio: f64,
    #[serde(default)]
    pub stop_success_age_ms: f64,
    #[serde(default)]
    pub counter_strafe_active: bool,
    #[serde(default)]
    pub axis_conflict: bool,
    #[serde(default)]
    pub fire_sample_delayed: bool,
    #[serde(default)]
    pub crouch_grace_active: bool,
    #[serde(default)]
    pub shot_sequence_index: u32,
    #[serde(default)]
    pub context_mode: SampleContextMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weapon_name: Option<String>,
    #[serde(default)]
    pub shot_confirmed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum HudAnchor {
    TopLeft,
    TopCenter,
    TopRight,
    BottomLeft,
    BottomCenter,
    BottomRight,
}

impl Default for HudAnchor {
    fn default() -> Self {
        Self::TopCenter
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CounterStrafingSnapshot {
    #[serde(default = "default_locale")]
    pub locale: String,
    pub active: bool,
    pub listening: bool,
    pub hud_visible: bool,
    #[serde(default)]
    pub hud_locked: bool,
    #[serde(default = "default_true")]
    pub hud_show_stable_bars: bool,
    #[serde(default = "default_true")]
    pub hud_show_tap_markers: bool,
    #[serde(default)]
    pub shot_records: Vec<ShootingErrorRecord>,
    #[serde(default)]
    pub avg_error: f64,
    #[serde(default)]
    pub stable_rate: f64,
    #[serde(default)]
    pub last_shot: Option<ShootingErrorRecord>,
    #[serde(default)]
    pub capturing_binding: Option<BindingRole>,
    #[serde(default)]
    pub key_map: CounterStrafingKeyMap,
    #[serde(default)]
    pub fire_active: bool,
    #[serde(default)]
    pub assessment_hud_visible: bool,
    #[serde(default)]
    pub assessment_hud_locked: bool,
    #[serde(default = "default_hud_stat_text_scale")]
    pub hud_stat_text_scale: f64,
    #[serde(default = "default_hud_line_stroke_width")]
    pub hud_line_stroke_width: f64,
    #[serde(default = "default_hud_chart_opacity")]
    pub hud_assessment_chart_opacity: f64,
    #[serde(default = "default_hud_chart_opacity")]
    pub hud_shooting_chart_opacity: f64,
    #[serde(default)]
    pub hud_content_mode: HudContentMode,
    #[serde(default = "default_hud_background_color")]
    pub hud_background_color: String,
    #[serde(default)]
    pub gsi_status: GsiStatus,
}

impl Default for CounterStrafingSnapshot {
    fn default() -> Self {
        Self {
            locale: default_locale(),
            active: false,
            listening: false,
            hud_visible: false,
            hud_locked: false,
            hud_show_stable_bars: true,
            hud_show_tap_markers: true,
            shot_records: Vec::new(),
            avg_error: 0.0,
            stable_rate: 0.0,
            last_shot: None,
            capturing_binding: None,
            key_map: CounterStrafingKeyMap::default(),
            fire_active: false,
            assessment_hud_visible: false,
            assessment_hud_locked: false,
            hud_stat_text_scale: default_hud_stat_text_scale(),
            hud_line_stroke_width: default_hud_line_stroke_width(),
            hud_assessment_chart_opacity: default_hud_chart_opacity(),
            hud_shooting_chart_opacity: default_hud_chart_opacity(),
            hud_content_mode: HudContentMode::default(),
            hud_background_color: default_hud_background_color(),
            gsi_status: GsiStatus::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CounterStrafingSessionDataSnapshot {
    pub shooting: CounterStrafingSnapshot,
    pub assessment: CounterStrafingAssessmentSnapshot,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CounterStrafingSettings {
    #[serde(default = "default_enabled")]
    pub enabled: bool,
    #[serde(default = "default_display_mode")]
    pub display_mode: String,
    #[serde(default = "default_gsi_enhancement_enabled")]
    pub gsi_enhancement_enabled: bool,
    #[serde(default)]
    pub key_map: CounterStrafingKeyMap,
    #[serde(default = "default_stop_settle_ms")]
    pub stop_settle_ms: f64,
    #[serde(default = "default_clean_shot_speed_ratio")]
    pub clean_shot_speed_ratio: f64,
    #[serde(default = "default_max_move_speed")]
    pub max_move_speed: f64,
    #[serde(default = "default_natural_decel_per_sec")]
    pub natural_decel_per_sec: f64,
    #[serde(default = "default_counter_strafe_accel_per_sec")]
    pub counter_strafe_accel_per_sec: f64,
    #[serde(default = "default_accel_per_sec")]
    pub accel_per_sec: f64,
    #[serde(default = "default_fire_sample_delay_ms")]
    pub fire_sample_delay_ms: f64,
    #[serde(default = "default_tap_max_hold_ms")]
    pub tap_max_hold_ms: f64,
    #[serde(default = "default_auto_fire_interval_ms")]
    pub auto_fire_interval_ms: f64,
    #[serde(default = "default_crouch_release_grace_ms")]
    pub crouch_release_grace_ms: f64,
    #[serde(default = "default_crouch_exit_ramp_ms")]
    pub crouch_exit_ramp_ms: f64,
    #[serde(default = "default_low_speed_movement_window_ms")]
    pub low_speed_movement_window_ms: f64,
    #[serde(default = "default_excellent_error_threshold")]
    pub excellent_error_threshold: f64,
    #[serde(default = "default_success_error_threshold")]
    pub success_error_threshold: f64,
    #[serde(default = "default_history_limit")]
    pub history_limit: usize,
    #[serde(default = "default_true")]
    pub hud_visible: bool,
    #[serde(default)]
    pub hud_locked: bool,
    #[serde(default = "default_true")]
    pub hud_show_stable_bars: bool,
    #[serde(default = "default_true")]
    pub hud_show_tap_markers: bool,
    #[serde(default)]
    pub hud_anchor: HudAnchor,
    #[serde(default)]
    pub hud_x: Option<i32>,
    #[serde(default)]
    pub hud_y: Option<i32>,
    #[serde(default)]
    pub hud_width: Option<f64>,
    #[serde(default)]
    pub hud_height: Option<f64>,
    #[serde(default = "default_true")]
    pub assessment_enabled: bool,
    #[serde(default = "default_true")]
    pub assessment_horizontal_enabled: bool,
    #[serde(default = "default_true")]
    pub assessment_vertical_enabled: bool,
    #[serde(default = "default_assessment_perfect_threshold_ms")]
    pub assessment_perfect_threshold_ms: f64,
    #[serde(default = "default_assessment_success_threshold_ms")]
    pub assessment_success_threshold_ms: f64,
    #[serde(default = "default_assessment_max_diff_ms")]
    pub assessment_max_diff_ms: f64,
    #[serde(default = "default_assessment_history_limit")]
    pub assessment_history_limit: usize,
    #[serde(default = "default_true")]
    pub assessment_hud_visible: bool,
    #[serde(default)]
    pub assessment_hud_locked: bool,
    #[serde(default)]
    pub assessment_hud_anchor: HudAnchor,
    #[serde(default)]
    pub assessment_hud_x: Option<i32>,
    #[serde(default)]
    pub assessment_hud_y: Option<i32>,
    #[serde(default)]
    pub assessment_hud_width: Option<f64>,
    #[serde(default)]
    pub assessment_hud_height: Option<f64>,
    #[serde(default = "default_hud_stat_text_scale")]
    pub hud_stat_text_scale: f64,
    #[serde(default = "default_hud_line_stroke_width")]
    pub hud_line_stroke_width: f64,
    #[serde(default = "default_hud_chart_opacity")]
    pub hud_assessment_chart_opacity: f64,
    #[serde(default = "default_hud_chart_opacity")]
    pub hud_shooting_chart_opacity: f64,
    #[serde(default)]
    pub hud_content_mode: HudContentMode,
    #[serde(default)]
    pub assessment_chart_type: AssessmentChartType,
    #[serde(default = "default_hud_background_color")]
    pub hud_assessment_background_color: String,
    #[serde(default = "default_hud_background_color")]
    pub hud_shooting_background_color: String,
    #[serde(default = "default_true")]
    pub recoil_trace_hud_visible: bool,
    #[serde(default = "default_true")]
    pub air_strafe_sync_hud_visible: bool,
    #[serde(default = "default_air_sync_window_ms")]
    pub air_sync_window_ms: f64,
    #[serde(default = "default_air_sync_noise_threshold")]
    pub air_sync_noise_threshold: i32,
    #[serde(default = "default_recoil_trace_counts_per_pixel")]
    pub recoil_trace_counts_per_pixel: f64,
    #[serde(default = "default_recoil_trace_stroke_width")]
    pub recoil_trace_stroke_width: f64,
    #[serde(default = "default_recoil_trace_stroke_color")]
    pub recoil_trace_stroke_color: String,
    #[serde(default = "default_hud_background_color")]
    pub recoil_trace_hud_background_color: String,
    #[serde(default = "default_hud_background_color")]
    pub air_strafe_sync_hud_background_color: String,
    #[serde(default)]
    pub moving_crosshair_enabled: bool,
    #[serde(default = "default_true")]
    pub moving_crosshair_show_speed: bool,
    #[serde(default = "default_moving_crosshair_base_gap_px")]
    pub moving_crosshair_base_gap_px: f64,
    #[serde(default = "default_moving_crosshair_max_gap_px")]
    pub moving_crosshair_max_gap_px: f64,
    #[serde(default = "default_moving_crosshair_length_px")]
    pub moving_crosshair_length_px: f64,
    #[serde(default = "default_moving_crosshair_thickness_px")]
    pub moving_crosshair_thickness_px: f64,
    #[serde(default = "default_true")]
    pub moving_crosshair_dynamic: bool,
    #[serde(default = "default_moving_crosshair_accurate_color")]
    pub moving_crosshair_accurate_color: String,
    #[serde(default = "default_moving_crosshair_moving_color")]
    pub moving_crosshair_moving_color: String,
    #[serde(default)]
    pub moving_crosshair_offset_x_px: f64,
    #[serde(default)]
    pub moving_crosshair_offset_y_px: f64,
    #[serde(default)]
    pub game_bar_widget: CounterStrafingWidgetSettings,
    #[serde(default, skip_serializing)]
    pub hud_layout: HudLayoutDocument,
}

fn default_locale() -> String {
    "zh-CN".to_string()
}

pub const GAMEBAR_ASSESSMENT_RATIO_MIN: f64 = 0.05;
pub const HUD_STAT_TEXT_SCALE_MIN: f64 = 0.6;
pub const HUD_STAT_TEXT_SCALE_MAX: f64 = 1.6;
pub const HUD_LINE_STROKE_WIDTH_MIN: f64 = 0.5;
pub const HUD_LINE_STROKE_WIDTH_MAX: f64 = 4.0;
pub const HUD_CHART_OPACITY_MIN: f64 = 0.15;
pub const HUD_CHART_OPACITY_MAX: f64 = 1.0;
pub const RECOIL_TRACE_COUNTS_PER_PIXEL_MIN: f64 = 2.0;
pub const RECOIL_TRACE_COUNTS_PER_PIXEL_MAX: f64 = 64.0;
pub const RECOIL_TRACE_STROKE_WIDTH_MIN: f64 = 0.5;
pub const RECOIL_TRACE_STROKE_WIDTH_MAX: f64 = 6.0;
pub const GAMEBAR_ASSESSMENT_RATIO_MAX: f64 = 0.95;

pub fn clamp_gamebar_assessment_ratio(ratio: f64) -> f64 {
    ratio.clamp(GAMEBAR_ASSESSMENT_RATIO_MIN, GAMEBAR_ASSESSMENT_RATIO_MAX)
}

pub fn clamp_hud_stat_text_scale(scale: f64) -> f64 {
    scale.clamp(HUD_STAT_TEXT_SCALE_MIN, HUD_STAT_TEXT_SCALE_MAX)
}

pub fn clamp_hud_line_stroke_width(width: f64) -> f64 {
    width.clamp(HUD_LINE_STROKE_WIDTH_MIN, HUD_LINE_STROKE_WIDTH_MAX)
}

pub fn clamp_hud_chart_opacity(opacity: f64) -> f64 {
    opacity.clamp(HUD_CHART_OPACITY_MIN, HUD_CHART_OPACITY_MAX)
}

pub fn clamp_recoil_trace_counts_per_pixel(value: f64) -> f64 {
    if value.is_finite() {
        value.clamp(
            RECOIL_TRACE_COUNTS_PER_PIXEL_MIN,
            RECOIL_TRACE_COUNTS_PER_PIXEL_MAX,
        )
    } else {
        default_recoil_trace_counts_per_pixel()
    }
}

pub fn clamp_recoil_trace_stroke_width(value: f64) -> f64 {
    if value.is_finite() {
        value.clamp(RECOIL_TRACE_STROKE_WIDTH_MIN, RECOIL_TRACE_STROKE_WIDTH_MAX)
    } else {
        default_recoil_trace_stroke_width()
    }
}

pub fn clamp_recoil_trace_stroke_color(value: &str) -> String {
    let hex = value.trim().trim_start_matches('#');
    let expanded = match hex.len() {
        3 if hex.bytes().all(|byte| byte.is_ascii_hexdigit()) => {
            let bytes: Vec<u8> = hex.bytes().collect();
            Some(format!(
                "#{0}{0}{1}{1}{2}{2}",
                bytes[0] as char, bytes[1] as char, bytes[2] as char
            ))
        }
        6 if hex.bytes().all(|byte| byte.is_ascii_hexdigit()) => {
            Some(format!("#{}", hex.to_ascii_uppercase()))
        }
        _ => None,
    };
    expanded
        .map(|color| color.to_ascii_uppercase())
        .unwrap_or_else(default_recoil_trace_stroke_color)
}

pub fn clamp_hud_background_color(value: &str) -> String {
    let hex = value.trim().trim_start_matches('#');
    let expanded = match hex.len() {
        3 if hex.bytes().all(|byte| byte.is_ascii_hexdigit()) => {
            let bytes: Vec<u8> = hex.bytes().collect();
            Some(format!(
                "#{0}{0}{1}{1}{2}{2}FF",
                bytes[0] as char, bytes[1] as char, bytes[2] as char
            ))
        }
        4 if hex.bytes().all(|byte| byte.is_ascii_hexdigit()) => {
            let bytes: Vec<u8> = hex.bytes().collect();
            Some(format!(
                "#{0}{0}{1}{1}{2}{2}{3}{3}",
                bytes[0] as char, bytes[1] as char, bytes[2] as char, bytes[3] as char
            ))
        }
        6 if hex.bytes().all(|byte| byte.is_ascii_hexdigit()) => Some(format!("#{}FF", hex)),
        8 if hex.bytes().all(|byte| byte.is_ascii_hexdigit()) => Some(format!("#{hex}")),
        _ => None,
    };
    expanded
        .map(|color| color.to_ascii_uppercase())
        .unwrap_or_else(default_hud_background_color)
}

pub fn normalize_hud_display_settings(settings: &mut CounterStrafingSettings) {
    settings.recoil_trace_counts_per_pixel =
        clamp_recoil_trace_counts_per_pixel(settings.recoil_trace_counts_per_pixel);
    settings.recoil_trace_stroke_width =
        clamp_recoil_trace_stroke_width(settings.recoil_trace_stroke_width);
    settings.recoil_trace_stroke_color =
        clamp_recoil_trace_stroke_color(&settings.recoil_trace_stroke_color);
    settings.hud_assessment_background_color =
        clamp_hud_background_color(&settings.hud_assessment_background_color);
    settings.hud_shooting_background_color =
        clamp_hud_background_color(&settings.hud_shooting_background_color);
    settings.recoil_trace_hud_background_color =
        clamp_hud_background_color(&settings.recoil_trace_hud_background_color);
    settings.air_strafe_sync_hud_background_color =
        clamp_hud_background_color(&settings.air_strafe_sync_hud_background_color);
    settings.hud_stat_text_scale = clamp_hud_stat_text_scale(settings.hud_stat_text_scale);
    settings.hud_line_stroke_width = clamp_hud_line_stroke_width(settings.hud_line_stroke_width);
    settings.hud_assessment_chart_opacity =
        clamp_hud_chart_opacity(settings.hud_assessment_chart_opacity);
    settings.hud_shooting_chart_opacity =
        clamp_hud_chart_opacity(settings.hud_shooting_chart_opacity);
    settings.hud_content_mode = normalize_hud_content_mode(settings.hud_content_mode);
    settings.game_bar_widget.assessment_ratio =
        clamp_gamebar_assessment_ratio(settings.game_bar_widget.assessment_ratio);
    if !settings.game_bar_widget.show_assessment_chart
        && !settings.game_bar_widget.show_shooting_chart
    {
        settings.game_bar_widget.show_assessment_chart = true;
    }
}

pub fn normalize_hud_content_mode(mode: HudContentMode) -> HudContentMode {
    match mode {
        HudContentMode::All | HudContentMode::ChartOnly | HudContentMode::TextOnly => mode,
    }
}

pub fn normalize_gamebar_layout(settings: &mut CounterStrafingSettings) {
    normalize_hud_display_settings(settings);
    normalize_layout_document(&mut settings.hud_layout);
}

pub fn migrate_legacy_gamebar_panel(
    settings: &mut CounterStrafingSettings,
    legacy: LegacyGameBarSettings,
) {
    settings.hud_layout.game_bar_mode = legacy.gamebar_layout_mode;
    let ratio = clamp_gamebar_assessment_ratio(legacy.gamebar_assessment_ratio);
    let show_assessment =
        legacy.gamebar_show_assessment_chart || !legacy.gamebar_show_shooting_chart;
    settings.game_bar_widget = CounterStrafingWidgetSettings {
        show_assessment_chart: show_assessment,
        show_shooting_chart: legacy.gamebar_show_shooting_chart,
        assessment_ratio: ratio,
        assessment_on_top: legacy.gamebar_assessment_on_top,
    };
    for module in &mut settings.hud_layout.game_bar_panel.modules {
        match module.id.as_str() {
            "counter-strafing-assessment" => {
                module.visible = show_assessment;
                module.height = (ratio * 1000.0).round().max(80.0);
                module.z_index = if legacy.gamebar_assessment_on_top {
                    0
                } else {
                    1
                };
            }
            "shooting-error" => {
                module.visible = legacy.gamebar_show_shooting_chart;
                module.height = ((1.0 - ratio) * 1000.0).round().max(80.0);
                module.z_index = if legacy.gamebar_assessment_on_top {
                    1
                } else {
                    0
                };
            }
            _ => {}
        }
    }
}

pub fn gamebar_widget_settings_from_legacy_layout(
    layout: &HudLayoutDocument,
) -> CounterStrafingWidgetSettings {
    let assessment = layout
        .game_bar_panel
        .modules
        .iter()
        .find(|module| module.id == "counter-strafing-assessment");
    let shooting = layout
        .game_bar_panel
        .modules
        .iter()
        .find(|module| module.id == "shooting-error");
    let assessment_height = assessment.map(|module| module.height).unwrap_or(0.0);
    let shooting_height = shooting.map(|module| module.height).unwrap_or(0.0);
    let combined_height = assessment_height + shooting_height;
    let mut result = CounterStrafingWidgetSettings {
        show_assessment_chart: assessment.map(|module| module.visible).unwrap_or(true),
        show_shooting_chart: shooting.map(|module| module.visible).unwrap_or(true),
        assessment_ratio: if combined_height > f64::EPSILON {
            clamp_gamebar_assessment_ratio(assessment_height / combined_height)
        } else {
            default_gamebar_assessment_ratio()
        },
        assessment_on_top: assessment
            .zip(shooting)
            .map(|(assessment, shooting)| assessment.z_index <= shooting.z_index)
            .unwrap_or(true),
    };
    if !result.show_assessment_chart && !result.show_shooting_chart {
        result.show_assessment_chart = true;
    }
    result
}

pub fn gamebar_layout_from_settings(settings: &CounterStrafingSettings) -> GameBarWidgetLayout {
    let profile = match settings.hud_layout.game_bar_mode {
        HudLayoutMode::Canvas => &settings.hud_layout.game_bar_canvas,
        HudLayoutMode::Panel => &settings.hud_layout.game_bar_panel,
    };
    GameBarWidgetLayout {
        mode: profile.mode,
        canvas_width: profile.canvas_width,
        canvas_height: profile.canvas_height,
        modules: profile.modules.clone(),
        frames: Vec::new(),
        show_assessment_chart: settings.game_bar_widget.show_assessment_chart,
        show_shooting_chart: settings.game_bar_widget.show_shooting_chart,
        assessment_ratio: clamp_gamebar_assessment_ratio(settings.game_bar_widget.assessment_ratio),
        assessment_on_top: settings.game_bar_widget.assessment_on_top,
        stat_text_scale: clamp_hud_stat_text_scale(settings.hud_stat_text_scale),
        line_stroke_width: clamp_hud_line_stroke_width(settings.hud_line_stroke_width),
        assessment_chart_opacity: clamp_hud_chart_opacity(settings.hud_assessment_chart_opacity),
        shooting_chart_opacity: clamp_hud_chart_opacity(settings.hud_shooting_chart_opacity),
        content_mode: normalize_hud_content_mode(settings.hud_content_mode),
        assessment_chart_type: settings.assessment_chart_type,
        hud_assessment_background_color: clamp_hud_background_color(
            &settings.hud_assessment_background_color,
        ),
        hud_shooting_background_color: clamp_hud_background_color(
            &settings.hud_shooting_background_color,
        ),
        recoil_trace_hud_background_color: clamp_hud_background_color(
            &settings.recoil_trace_hud_background_color,
        ),
        air_strafe_sync_hud_background_color: clamp_hud_background_color(
            &settings.air_strafe_sync_hud_background_color,
        ),
        revision: 0,
        resize_request_id: None,
        requested_width: None,
        requested_height: None,
    }
}

pub fn apply_hud_display_to_assessment_snapshot(
    snap: &mut CounterStrafingAssessmentSnapshot,
    settings: &CounterStrafingSettings,
) {
    snap.hud_stat_text_scale = clamp_hud_stat_text_scale(settings.hud_stat_text_scale);
    snap.hud_line_stroke_width = clamp_hud_line_stroke_width(settings.hud_line_stroke_width);
    snap.hud_assessment_chart_opacity =
        clamp_hud_chart_opacity(settings.hud_assessment_chart_opacity);
    snap.hud_shooting_chart_opacity = clamp_hud_chart_opacity(settings.hud_shooting_chart_opacity);
    snap.hud_content_mode = normalize_hud_content_mode(settings.hud_content_mode);
    snap.assessment_chart_type = settings.assessment_chart_type;
    snap.hud_background_color =
        clamp_hud_background_color(&settings.hud_assessment_background_color);
}

pub fn apply_hud_display_to_snapshot(
    snap: &mut CounterStrafingSnapshot,
    settings: &CounterStrafingSettings,
) {
    snap.hud_stat_text_scale = clamp_hud_stat_text_scale(settings.hud_stat_text_scale);
    snap.hud_line_stroke_width = clamp_hud_line_stroke_width(settings.hud_line_stroke_width);
    snap.hud_assessment_chart_opacity =
        clamp_hud_chart_opacity(settings.hud_assessment_chart_opacity);
    snap.hud_shooting_chart_opacity = clamp_hud_chart_opacity(settings.hud_shooting_chart_opacity);
    snap.hud_content_mode = normalize_hud_content_mode(settings.hud_content_mode);
    snap.hud_background_color = clamp_hud_background_color(&settings.hud_shooting_background_color);
}

fn default_gamebar_assessment_ratio() -> f64 {
    0.5
}

fn default_enabled() -> bool {
    false
}
fn default_display_mode() -> String {
    "transparentWindow".to_string()
}
fn default_true() -> bool {
    true
}
fn default_stop_settle_ms() -> f64 {
    110.0
}
fn default_clean_shot_speed_ratio() -> f64 {
    0.34
}
fn default_max_move_speed() -> f64 {
    1.0
}
fn default_natural_decel_per_sec() -> f64 {
    2.5
}
fn default_counter_strafe_accel_per_sec() -> f64 {
    14.0
}
fn default_accel_per_sec() -> f64 {
    5.5
}
fn default_fire_sample_delay_ms() -> f64 {
    18.0
}
fn default_tap_max_hold_ms() -> f64 {
    90.0
}
fn default_auto_fire_interval_ms() -> f64 {
    100.0
}
fn default_crouch_release_grace_ms() -> f64 {
    45.0
}
fn default_crouch_exit_ramp_ms() -> f64 {
    90.0
}
fn default_low_speed_movement_window_ms() -> f64 {
    180.0
}
fn default_excellent_error_threshold() -> f64 {
    0.15
}
fn default_success_error_threshold() -> f64 {
    0.35
}
fn default_history_limit() -> usize {
    300
}
fn default_assessment_perfect_threshold_ms() -> f64 {
    2.0
}
fn default_assessment_success_threshold_ms() -> f64 {
    10.0
}
fn default_assessment_max_diff_ms() -> f64 {
    120.0
}
fn default_assessment_history_limit() -> usize {
    300
}
fn default_hud_stat_text_scale() -> f64 {
    1.0
}
fn default_hud_line_stroke_width() -> f64 {
    1.5
}
fn default_hud_chart_opacity() -> f64 {
    1.0
}
fn default_gsi_enhancement_enabled() -> bool {
    true
}
fn default_moving_crosshair_base_gap_px() -> f64 {
    4.0
}
fn default_moving_crosshair_max_gap_px() -> f64 {
    28.0
}
fn default_moving_crosshair_length_px() -> f64 {
    10.0
}
fn default_moving_crosshair_accurate_color() -> String {
    "#4ADE80".to_string()
}
fn default_moving_crosshair_moving_color() -> String {
    "#FBBF24".to_string()
}
fn default_moving_crosshair_thickness_px() -> f64 {
    2.0
}

fn normalize_layout_document(document: &mut HudLayoutDocument) {
    document.version = default_layout_version();
    document.game_bar_panel.mode = HudLayoutMode::Panel;
    document.game_bar_canvas.mode = HudLayoutMode::Canvas;
    for profile in [
        &mut document.desktop,
        &mut document.game_bar_panel,
        &mut document.game_bar_canvas,
    ] {
        profile.canvas_width = profile.canvas_width.clamp(360.0, 5120.0);
        profile.canvas_height = profile.canvas_height.clamp(236.0, 2160.0);
        if profile.modules.is_empty() {
            profile.modules = default_hud_modules();
        } else {
            for fallback in default_hud_modules() {
                if !profile
                    .modules
                    .iter()
                    .any(|module| module.id == fallback.id)
                {
                    profile.modules.push(fallback);
                }
            }
        }
        for module in &mut profile.modules {
            module.u = module.u.clamp(0.0, 1.0);
            module.v = module.v.clamp(0.0, 1.0);
            module.width = module.width.clamp(120.0, 1920.0);
            module.height = module.height.clamp(80.0, 1080.0);
            module.opacity = module.opacity.clamp(0.15, 1.0);
        }
    }
}

fn default_air_sync_window_ms() -> f64 {
    755.0
}

fn default_left_key_label() -> String {
    "A".to_string()
}

fn default_right_key_label() -> String {
    "D".to_string()
}

fn default_air_sync_noise_threshold() -> i32 {
    2
}

fn default_recoil_trace_counts_per_pixel() -> f64 {
    10.0
}

pub(crate) fn default_recoil_trace_stroke_width() -> f64 {
    3.5
}

pub(crate) fn default_recoil_trace_stroke_color() -> String {
    "#4ADE80".to_string()
}

pub(crate) fn default_hud_background_color() -> String {
    "#00000000".to_string()
}

fn default_layout_version() -> u32 {
    2
}

fn default_canvas_width() -> f64 {
    1920.0
}

fn default_canvas_height() -> f64 {
    1080.0
}

fn default_module_width() -> f64 {
    360.0
}

fn default_module_height() -> f64 {
    140.0
}

fn default_hud_modules() -> Vec<HudModulePlacement> {
    [
        ("counter-strafing-assessment", 0.02, 0.02, 360.0, 116.0),
        ("shooting-error", 0.02, 0.16, 360.0, 116.0),
        ("recoil-trace", 0.79, 0.02, 380.0, 220.0),
        ("air-strafe-sync", 0.82, 0.82, 320.0, 96.0),
    ]
    .into_iter()
    .enumerate()
    .map(|(z_index, (id, u, v, width, height))| HudModulePlacement {
        id: id.to_string(),
        visible: true,
        locked: false,
        monitor_id: None,
        u,
        v,
        width,
        height,
        opacity: 1.0,
        z_index: z_index as i32,
    })
    .collect()
}

fn default_gamebar_canvas_profile() -> HudLayoutProfile {
    HudLayoutProfile {
        mode: HudLayoutMode::Canvas,
        ..HudLayoutProfile::default()
    }
}

fn default_gamebar_panel_profile() -> HudLayoutProfile {
    HudLayoutProfile {
        mode: HudLayoutMode::Panel,
        canvas_width: 360.0,
        canvas_height: 236.0,
        modules: default_hud_modules(),
    }
}

impl Default for CounterStrafingSettings {
    fn default() -> Self {
        Self {
            enabled: default_enabled(),
            display_mode: default_display_mode(),
            gsi_enhancement_enabled: default_gsi_enhancement_enabled(),
            key_map: CounterStrafingKeyMap::default(),
            stop_settle_ms: default_stop_settle_ms(),
            clean_shot_speed_ratio: default_clean_shot_speed_ratio(),
            max_move_speed: default_max_move_speed(),
            natural_decel_per_sec: default_natural_decel_per_sec(),
            counter_strafe_accel_per_sec: default_counter_strafe_accel_per_sec(),
            accel_per_sec: default_accel_per_sec(),
            fire_sample_delay_ms: default_fire_sample_delay_ms(),
            tap_max_hold_ms: default_tap_max_hold_ms(),
            auto_fire_interval_ms: default_auto_fire_interval_ms(),
            crouch_release_grace_ms: default_crouch_release_grace_ms(),
            crouch_exit_ramp_ms: default_crouch_exit_ramp_ms(),
            low_speed_movement_window_ms: default_low_speed_movement_window_ms(),
            excellent_error_threshold: default_excellent_error_threshold(),
            success_error_threshold: default_success_error_threshold(),
            history_limit: default_history_limit(),
            hud_visible: default_true(),
            hud_locked: false,
            hud_show_stable_bars: default_true(),
            hud_show_tap_markers: default_true(),
            hud_anchor: HudAnchor::default(),
            hud_x: None,
            hud_y: None,
            hud_width: None,
            hud_height: None,
            assessment_enabled: default_true(),
            assessment_horizontal_enabled: default_true(),
            assessment_vertical_enabled: default_true(),
            assessment_perfect_threshold_ms: default_assessment_perfect_threshold_ms(),
            assessment_success_threshold_ms: default_assessment_success_threshold_ms(),
            assessment_max_diff_ms: default_assessment_max_diff_ms(),
            assessment_history_limit: default_assessment_history_limit(),
            assessment_hud_visible: default_true(),
            assessment_hud_locked: false,
            assessment_hud_anchor: HudAnchor::default(),
            assessment_hud_x: None,
            assessment_hud_y: None,
            assessment_hud_width: None,
            assessment_hud_height: None,
            hud_stat_text_scale: default_hud_stat_text_scale(),
            hud_line_stroke_width: default_hud_line_stroke_width(),
            hud_assessment_chart_opacity: default_hud_chart_opacity(),
            hud_shooting_chart_opacity: default_hud_chart_opacity(),
            hud_content_mode: HudContentMode::default(),
            assessment_chart_type: AssessmentChartType::default(),
            hud_assessment_background_color: default_hud_background_color(),
            hud_shooting_background_color: default_hud_background_color(),
            recoil_trace_hud_visible: default_true(),
            air_strafe_sync_hud_visible: default_true(),
            air_sync_window_ms: default_air_sync_window_ms(),
            air_sync_noise_threshold: default_air_sync_noise_threshold(),
            recoil_trace_counts_per_pixel: default_recoil_trace_counts_per_pixel(),
            recoil_trace_stroke_width: default_recoil_trace_stroke_width(),
            recoil_trace_stroke_color: default_recoil_trace_stroke_color(),
            recoil_trace_hud_background_color: default_hud_background_color(),
            air_strafe_sync_hud_background_color: default_hud_background_color(),
            moving_crosshair_enabled: false,
            moving_crosshair_show_speed: default_true(),
            moving_crosshair_base_gap_px: default_moving_crosshair_base_gap_px(),
            moving_crosshair_max_gap_px: default_moving_crosshair_max_gap_px(),
            moving_crosshair_length_px: default_moving_crosshair_length_px(),
            moving_crosshair_thickness_px: default_moving_crosshair_thickness_px(),
            moving_crosshair_dynamic: true,
            moving_crosshair_accurate_color: default_moving_crosshair_accurate_color(),
            moving_crosshair_moving_color: default_moving_crosshair_moving_color(),
            moving_crosshair_offset_x_px: 0.0,
            moving_crosshair_offset_y_px: 0.0,
            game_bar_widget: CounterStrafingWidgetSettings::default(),
            hud_layout: HudLayoutDocument::default(),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum InputSource {
    Keyboard(u16),
    Mouse(u8),
}

#[derive(Debug, Clone, Copy)]
pub struct InputEvent {
    pub source: InputSource,
    pub is_down: bool,
    pub time_secs: f64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_jump_secondary_defaults_to_wheel_down_but_explicit_disabled_is_preserved() {
        let legacy_key_map = serde_json::json!({
            "forward": { "kind": "keyboard", "vk": 87, "label": "W" },
            "back": { "kind": "keyboard", "vk": 83, "label": "S" },
            "left": { "kind": "keyboard", "vk": 65, "label": "A" },
            "right": { "kind": "keyboard", "vk": 68, "label": "D" },
            "crouch": { "kind": "keyboard", "vk": 17, "label": "Ctrl" },
            "fire": { "kind": "mouse", "button": 0, "label": "鼠标左键" }
        });
        let defaulted: CounterStrafingKeyMap =
            serde_json::from_value(legacy_key_map.clone()).unwrap();
        assert_eq!(
            defaulted.jump_secondary,
            InputBinding::wheel(WheelDirection::Down, "滚轮下")
        );

        let mut disabled_key_map = legacy_key_map;
        disabled_key_map["jumpSecondary"] =
            serde_json::json!({ "kind": "disabled", "label": "未设置" });
        let disabled: CounterStrafingKeyMap = serde_json::from_value(disabled_key_map).unwrap();
        assert_eq!(
            disabled.jump_secondary,
            InputBinding::Disabled {
                label: "未设置".to_string()
            }
        );
    }

    #[test]
    fn legacy_settings_default_to_line_chart() {
        let settings: CounterStrafingSettings =
            serde_json::from_str(r#"{"assessmentChartSmooth":false}"#).unwrap();
        assert_eq!(settings.assessment_chart_type, AssessmentChartType::Line);
    }

    #[test]
    fn legacy_settings_enable_gsi_but_explicit_false_is_preserved() {
        let legacy: CounterStrafingSettings = serde_json::from_str("{}").unwrap();
        assert!(legacy.gsi_enhancement_enabled);

        let disabled: CounterStrafingSettings =
            serde_json::from_str(r#"{"gsiEnhancementEnabled":false}"#).unwrap();
        assert!(!disabled.gsi_enhancement_enabled);
    }

    #[test]
    fn chart_settings_propagate_to_hud_and_gamebar() {
        let mut settings = CounterStrafingSettings::default();
        settings.assessment_chart_type = AssessmentChartType::Scatter;

        let mut assessment = CounterStrafingAssessmentSnapshot::default();
        apply_hud_display_to_assessment_snapshot(&mut assessment, &settings);
        let layout = gamebar_layout_from_settings(&settings);

        assert_eq!(
            assessment.assessment_chart_type,
            AssessmentChartType::Scatter
        );
        assert_eq!(layout.assessment_chart_type, AssessmentChartType::Scatter);
    }

    #[test]
    fn legacy_gamebar_fields_migrate_into_panel_profile() {
        let mut settings = CounterStrafingSettings::default();
        migrate_legacy_gamebar_panel(
            &mut settings,
            LegacyGameBarSettings {
                gamebar_show_assessment_chart: false,
                gamebar_show_shooting_chart: true,
                gamebar_assessment_ratio: 0.3,
                gamebar_assessment_on_top: false,
                gamebar_layout_mode: HudLayoutMode::Canvas,
            },
        );

        let assessment = settings
            .hud_layout
            .game_bar_panel
            .modules
            .iter()
            .find(|module| module.id == "counter-strafing-assessment")
            .unwrap();
        let shooting = settings
            .hud_layout
            .game_bar_panel
            .modules
            .iter()
            .find(|module| module.id == "shooting-error")
            .unwrap();
        assert!(!assessment.visible);
        assert_eq!(assessment.height, 300.0);
        assert_eq!(assessment.z_index, 1);
        assert!(shooting.visible);
        assert_eq!(shooting.height, 700.0);
        assert_eq!(shooting.z_index, 0);
        assert_eq!(settings.hud_layout.game_bar_mode, HudLayoutMode::Canvas);
        assert_eq!(
            settings.game_bar_widget,
            CounterStrafingWidgetSettings {
                show_assessment_chart: false,
                show_shooting_chart: true,
                assessment_ratio: 0.3,
                assessment_on_top: false,
            }
        );
    }

    #[test]
    fn counter_strafing_widget_settings_persist_without_legacy_layout() {
        let mut settings = CounterStrafingSettings::default();
        settings.game_bar_widget = CounterStrafingWidgetSettings {
            show_assessment_chart: true,
            show_shooting_chart: false,
            assessment_ratio: 0.35,
            assessment_on_top: false,
        };

        let value = serde_json::to_value(&settings).unwrap();
        assert!(value.get("hudLayout").is_none());
        assert_eq!(
            value.pointer("/gameBarWidget/assessmentRatio"),
            Some(&serde_json::json!(0.35))
        );
        let restored: CounterStrafingSettings = serde_json::from_value(value).unwrap();
        assert_eq!(restored.game_bar_widget, settings.game_bar_widget);
    }

    #[test]
    fn layout_normalization_restores_missing_required_modules() {
        let mut settings = CounterStrafingSettings::default();
        settings.hud_layout.game_bar_canvas.modules.truncate(1);
        normalize_gamebar_layout(&mut settings);
        let ids: Vec<&str> = settings
            .hud_layout
            .game_bar_canvas
            .modules
            .iter()
            .map(|module| module.id.as_str())
            .collect();

        assert_eq!(ids.len(), 4);
        assert!(ids.contains(&"recoil-trace"));
        assert!(ids.contains(&"air-strafe-sync"));
    }

    #[test]
    fn recoil_trace_stroke_color_normalizes_hex() {
        assert_eq!(clamp_recoil_trace_stroke_color("#7dd3fc"), "#7DD3FC");
        assert_eq!(clamp_recoil_trace_stroke_color("abc"), "#AABBCC");
        assert_eq!(clamp_recoil_trace_stroke_color("not-a-color"), "#4ADE80");
    }

    #[test]
    fn hud_background_color_normalizes_hex_and_defaults_transparent() {
        assert_eq!(clamp_hud_background_color("#00000000"), "#00000000");
        assert_eq!(clamp_hud_background_color("#7dd3fc"), "#7DD3FCFF");
        assert_eq!(clamp_hud_background_color("abc"), "#AABBCCFF");
        assert_eq!(clamp_hud_background_color("#80f8"), "#8800FF88");
        assert_eq!(clamp_hud_background_color("not-a-color"), "#00000000");
    }
}
