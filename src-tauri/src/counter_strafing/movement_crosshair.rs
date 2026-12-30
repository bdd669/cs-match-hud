use crate::counter_strafing::types::{
    BindingRole, CounterStrafingSettings, MovingCrosshairSnapshot,
};

const WALK_SPEED_RATIO: f64 = 0.52;
const CROUCH_SPEED_RATIO: f64 = 0.34;
// Source 地面移动参数（CS2 默认）：sv_friction / sv_stopspeed。
const GROUND_FRICTION: f64 = 5.2;
const STOP_SPEED_UNITS: f64 = 80.0;
const DEFAULT_MAX_SPEED_UNITS: f64 = 240.0;
const MAX_ADVANCE_SECS: f64 = 0.25;
const MAX_SUBSTEP_SECS: f64 = 1.0 / 240.0;

/// 按键模型估算地速。速度用绝对 u/s 表示，按 Source 地面物理积分：
/// 先摩擦（sv_friction=5.2、sv_stopspeed=80），再加速
/// （sv_accelerate=settings.accel_per_sec，默认 5.5）。
#[derive(Debug, Clone)]
pub struct MovementCrosshairEstimator {
    velocity_x: f64,
    velocity_y: f64,
    pressed: [bool; 4], // left, right, forward, back
    crouching: bool,
    walking: bool,
    max_speed_units: f64,
    last_time: Option<f64>,
}

impl Default for MovementCrosshairEstimator {
    fn default() -> Self {
        Self {
            velocity_x: 0.0,
            velocity_y: 0.0,
            pressed: [false; 4],
            crouching: false,
            walking: false,
            max_speed_units: DEFAULT_MAX_SPEED_UNITS,
            last_time: None,
        }
    }
}

impl MovementCrosshairEstimator {
    pub fn reset(&mut self, time: f64) {
        *self = Self {
            last_time: Some(time),
            ..Self::default()
        };
    }

    pub fn handle_role(
        &mut self,
        role: BindingRole,
        is_down: bool,
        time: f64,
        settings: &CounterStrafingSettings,
    ) {
        self.advance(time, settings);
        match role {
            BindingRole::Left => self.pressed[0] = is_down,
            BindingRole::Right => self.pressed[1] = is_down,
            BindingRole::Forward => self.pressed[2] = is_down,
            BindingRole::Back => self.pressed[3] = is_down,
            BindingRole::Crouch => self.crouching = is_down,
            _ => {}
        }
    }

    pub fn set_walking(
        &mut self,
        walking: bool,
        time: f64,
        settings: &CounterStrafingSettings,
    ) {
        self.advance(time, settings);
        self.walking = walking;
    }

    pub fn advance(&mut self, time: f64, settings: &CounterStrafingSettings) {
        let Some(last_time) = self.last_time else {
            self.last_time = Some(time);
            return;
        };
        if !time.is_finite() || time <= last_time {
            return;
        }
        let elapsed = time - last_time;
        self.last_time = Some(time);
        if elapsed > MAX_ADVANCE_SECS {
            // 长时间没有输入事件通常意味着切出游戏、暂停或监听中断；
            // 继续积分会把旧按键状态误当成持续移动。
            self.velocity_x = 0.0;
            self.velocity_y = 0.0;
            return;
        }

        let mut remaining = elapsed;
        while remaining > 0.0 {
            let dt = remaining.min(MAX_SUBSTEP_SECS);
            self.advance_substep(dt, settings);
            remaining -= dt;
        }
    }

    fn advance_substep(&mut self, dt: f64, settings: &CounterStrafingSettings) {
        // 1) 地面摩擦：drop = max(speed, stopspeed) * friction * dt
        let speed = self.speed_units();
        if speed > 0.0 {
            let control = speed.max(STOP_SPEED_UNITS);
            let drop = control * GROUND_FRICTION * dt;
            let new_speed = (speed - drop).max(0.0);
            let scale = new_speed / speed;
            self.velocity_x *= scale;
            self.velocity_y *= scale;
        }

        // 2) 加速：accelspeed = min(sv_accelerate * wishspeed * dt, addspeed)
        let wish_x = f64::from(self.pressed[1]) - f64::from(self.pressed[0]);
        let wish_y = f64::from(self.pressed[2]) - f64::from(self.pressed[3]);
        let wish_len = wish_x.hypot(wish_y);
        if wish_len == 0.0 {
            return;
        }
        let ratio = if self.crouching {
            CROUCH_SPEED_RATIO
        } else if self.walking {
            WALK_SPEED_RATIO
        } else {
            1.0
        };
        let wish_speed = self.max_speed_units * ratio;
        let dir_x = wish_x / wish_len;
        let dir_y = wish_y / wish_len;
        let current_speed = self.velocity_x * dir_x + self.velocity_y * dir_y;
        let add_speed = wish_speed - current_speed;
        if add_speed <= 0.0 {
            return;
        }
        let accel = settings.accel_per_sec.clamp(0.0, 20.0);
        // 加速上限按满速算，否则蹲走/静步的低 wishspeed 会被摩擦停速项压得几乎加不起来。
        let accel_speed = (accel * self.max_speed_units * dt).min(add_speed);
        self.velocity_x += dir_x * accel_speed;
        self.velocity_y += dir_y * accel_speed;
    }

    pub fn speed_units(&self) -> f64 {
        self.velocity_x.hypot(self.velocity_y)
    }

    pub fn speed_ratio(&self) -> f64 {
        if self.max_speed_units > 0.0 {
            (self.speed_units() / self.max_speed_units).min(1.0)
        } else {
            0.0
        }
    }

    pub fn set_max_speed_units(&mut self, units: f64) {
        if units.is_finite() && units > 0.0 {
            self.max_speed_units = units;
        }
    }

    pub fn snapshot(
        &self,
        settings: &CounterStrafingSettings,
        listening: bool,
        weapon_name: Option<String>,
    ) -> MovingCrosshairSnapshot {
        let weapon_max_speed_units = weapon_max_speed_units(weapon_name.as_deref());
        let speed_ratio = if weapon_max_speed_units > 0.0 {
            (self.speed_units() / weapon_max_speed_units).min(1.0)
        } else {
            0.0
        };
        let clean_ratio = settings.clean_shot_speed_ratio.clamp(0.0, 1.0);
        MovingCrosshairSnapshot {
            enabled: settings.moving_crosshair_enabled,
            listening,
            speed_ratio: round3(speed_ratio),
            estimated_speed_units: round1(self.speed_units()),
            weapon_max_speed_units,
            accuracy_threshold_units: round1(clean_ratio * weapon_max_speed_units),
            accurate: speed_ratio <= clean_ratio,
            crouching: self.crouching,
            walking: self.walking,
            weapon_name,
            show_speed: settings.moving_crosshair_show_speed,
            base_gap_px: clamp_finite(settings.moving_crosshair_base_gap_px, 0.0, 40.0, 4.0),
            max_gap_px: clamp_finite(settings.moving_crosshair_max_gap_px, 4.0, 80.0, 28.0),
            length_px: clamp_finite(settings.moving_crosshair_length_px, 2.0, 40.0, 10.0),
            thickness_px: clamp_finite(settings.moving_crosshair_thickness_px, 1.0, 8.0, 2.0),
            dynamic: settings.moving_crosshair_dynamic,
            accurate_color: sanitize_color(&settings.moving_crosshair_accurate_color, "#4ADE80"),
            moving_color: sanitize_color(&settings.moving_crosshair_moving_color, "#FBBF24"),
            offset_x_px: clamp_finite(settings.moving_crosshair_offset_x_px, -2000.0, 2000.0, 0.0),
            offset_y_px: clamp_finite(settings.moving_crosshair_offset_y_px, -2000.0, 2000.0, 0.0),
        }
    }
}

pub fn weapon_max_speed_units(weapon_name: Option<&str>) -> f64 {
    let Some(name) = weapon_name else {
        return 240.0;
    };
    let name = name.to_ascii_lowercase();
    if name.contains("knife") || name.contains("bayonet") || name == "weapon_c4" || name.contains("healthshot") {
        return 250.0;
    }
    match name.as_str() {
        "weapon_flashbang" | "weapon_hegrenade" | "weapon_smokegrenade" | "weapon_molotov"
        | "weapon_incgrenade" | "weapon_decoy" => 245.0,
        "weapon_glock" | "weapon_hkp2000" | "weapon_usp_silencer" | "weapon_elite"
        | "weapon_p250" | "weapon_cz75a" | "weapon_fiveseven" | "weapon_tec9"
        | "weapon_mac10" | "weapon_mp9" | "weapon_bizon" => 240.0,
        "weapon_mp5sd" => 235.0,
        "weapon_deagle" | "weapon_ump45" | "weapon_p90" | "weapon_ssg08" | "weapon_taser" => 230.0,
        "weapon_m4a1" | "weapon_m4a1_silencer" | "weapon_mag7" => 225.0,
        "weapon_famas" | "weapon_aug" | "weapon_mp7" | "weapon_nova" => 220.0,
        "weapon_ak47" | "weapon_galilar" | "weapon_g3sg1" | "weapon_scar20"
        | "weapon_xm1014" => 215.0,
        "weapon_sg556" | "weapon_sawedoff" => 210.0,
        "weapon_awp" => 200.0,
        "weapon_m249" => 195.0,
        "weapon_revolver" => 180.0,
        "weapon_negev" => 150.0,
        _ => 240.0,
    }
}

fn sanitize_color(value: &str, fallback: &str) -> String {
    let hex = value.trim().trim_start_matches('#');
    if (hex.len() == 6 || hex.len() == 8) && hex.chars().all(|c| c.is_ascii_hexdigit()) {
        format!("#{}", hex.to_ascii_uppercase())
    } else {
        fallback.to_string()
    }
}

fn clamp_finite(value: f64, min: f64, max: f64, fallback: f64) -> f64 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        fallback
    }
}

fn round1(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

fn round3(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings() -> CounterStrafingSettings {
        CounterStrafingSettings::default()
    }

    #[test]
    fn accelerates_and_caps_diagonal_speed() {
        let settings = settings();
        let mut estimator = MovementCrosshairEstimator::default();
        estimator.handle_role(BindingRole::Forward, true, 0.0, &settings);
        estimator.handle_role(BindingRole::Right, true, 0.0, &settings);
        estimator.advance(0.2, &settings);
        assert!(estimator.speed_ratio() > 0.6);
        assert!(estimator.speed_ratio() <= 1.0);
    }

    #[test]
    fn counter_strafe_brakes_faster_than_natural_decel() {
        let settings = settings();
        let mut natural = MovementCrosshairEstimator::default();
        natural.handle_role(BindingRole::Left, true, 0.0, &settings);
        natural.advance(0.2, &settings);
        natural.handle_role(BindingRole::Left, false, 0.2, &settings);
        natural.advance(0.25, &settings);

        let mut counter = MovementCrosshairEstimator::default();
        counter.handle_role(BindingRole::Left, true, 0.0, &settings);
        counter.advance(0.2, &settings);
        counter.handle_role(BindingRole::Left, false, 0.2, &settings);
        counter.handle_role(BindingRole::Right, true, 0.2, &settings);
        counter.advance(0.25, &settings);

        assert!(counter.speed_ratio() < natural.speed_ratio());
    }

    #[test]
    fn opposite_keys_cancel_and_decelerate() {
        let settings = settings();
        let mut estimator = MovementCrosshairEstimator::default();
        estimator.handle_role(BindingRole::Left, true, 0.0, &settings);
        estimator.advance(0.2, &settings);
        let before = estimator.speed_ratio();
        estimator.handle_role(BindingRole::Right, true, 0.2, &settings);
        estimator.advance(0.3, &settings);
        assert!(estimator.speed_ratio() < before);
    }

    #[test]
    fn walk_and_crouch_cap_target_speed() {
        let settings = settings();
        let mut walking = MovementCrosshairEstimator::default();
        walking.set_walking(true, 0.0, &settings);
        walking.handle_role(BindingRole::Forward, true, 0.0, &settings);
        walking.advance(0.2, &settings);
        walking.advance(0.4, &settings);
        assert!((walking.speed_ratio() - WALK_SPEED_RATIO).abs() < 0.01);

        let mut crouching = MovementCrosshairEstimator::default();
        crouching.handle_role(BindingRole::Crouch, true, 0.0, &settings);
        crouching.handle_role(BindingRole::Forward, true, 0.0, &settings);
        crouching.advance(0.2, &settings);
        crouching.advance(0.4, &settings);
        assert!((crouching.speed_ratio() - CROUCH_SPEED_RATIO).abs() < 0.01);
    }

    #[test]
    fn weapon_speed_table_and_accuracy_threshold() {
        assert_eq!(weapon_max_speed_units(Some("weapon_ak47")), 215.0);
        assert_eq!(weapon_max_speed_units(Some("weapon_m4a1_silencer")), 225.0);
        assert_eq!(weapon_max_speed_units(Some("weapon_knife_karambit")), 250.0);
        assert_eq!(weapon_max_speed_units(None), 240.0);

        let snapshot = MovementCrosshairEstimator::default().snapshot(
            &settings(),
            true,
            Some("weapon_ak47".to_string()),
        );
        assert_eq!(snapshot.accuracy_threshold_units, 73.1);
        assert!(snapshot.accurate);
    }
}
