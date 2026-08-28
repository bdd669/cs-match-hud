use crate::counter_strafing::types::{
    gamebar_widget_settings_from_legacy_layout, migrate_legacy_gamebar_panel,
    normalize_gamebar_layout, CounterStrafingSettings, LegacyGameBarSettings,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

const SETTINGS_FILENAME: &str = "cs-match-hud-settings.json";
const HUD_LAYOUT_V3_KEY: &str = "hudLayoutV3";

fn settings_file_guard() -> Result<std::sync::MutexGuard<'static, ()>, String> {
    static SETTINGS_FILE_LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    SETTINGS_FILE_LOCK
        .get_or_init(|| Mutex::new(()))
        .lock()
        .map_err(|_| "Settings file lock is unavailable".to_string())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GsiMetadata {
    pub port: u16,
    pub token: String,
    #[serde(default)]
    pub config_path: Option<PathBuf>,
}

pub fn settings_directory() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| format!("无法获取程序路径: {e}"))?;
    exe.parent()
        .map(PathBuf::from)
        .ok_or_else(|| "无法获取程序所在目录".to_string())
}

fn settings_path() -> Result<PathBuf, String> {
    Ok(settings_directory()?.join(SETTINGS_FILENAME))
}

fn read_settings_json() -> Result<Value, String> {
    let path = settings_path()?;
    if !path.exists() {
        return Ok(json!({}));
    }
    let content = fs::read_to_string(&path).map_err(|e| format!("读取设置失败 ({path:?}): {e}"))?;
    serde_json::from_str(&content).map_err(|e| format!("解析设置失败: {e}"))
}

fn write_settings_json(root: &Value) -> Result<(), String> {
    let path = settings_path()?;
    let content = serde_json::to_string_pretty(root).map_err(|e| format!("序列化设置失败: {e}"))?;
    fs::write(&path, content).map_err(|e| format!("保存设置失败 ({path:?}): {e}"))
}

pub fn load_counter_strafing_settings() -> Result<CounterStrafingSettings, String> {
    let _guard = settings_file_guard()?;
    let root = read_settings_json()?;
    match root.get("counterStrafing") {
        Some(v) => {
            let mut value = v.clone();
            let layout_version = value
                .pointer("/hudLayout/version")
                .and_then(Value::as_u64)
                .unwrap_or(0);
            let has_game_bar_widget = value.get("gameBarWidget").is_some();
            if let Some(obj) = value.as_object_mut() {
                obj.entry("hudShowStableBars")
                    .or_insert(serde_json::Value::Bool(true));
                obj.entry("hudShowTapMarkers")
                    .or_insert(serde_json::Value::Bool(true));
            }
            let mut settings: CounterStrafingSettings = serde_json::from_value(value.clone())
                .map_err(|e| format!("解析急停设置失败: {e}"))?;
            if !has_game_bar_widget && layout_version < 2 {
                let legacy: LegacyGameBarSettings = serde_json::from_value(value)
                    .map_err(|e| format!("解析旧版 Game Bar 布局失败: {e}"))?;
                migrate_legacy_gamebar_panel(&mut settings, legacy);
            } else if !has_game_bar_widget {
                settings.game_bar_widget =
                    gamebar_widget_settings_from_legacy_layout(&settings.hud_layout);
            }
            normalize_gamebar_layout(&mut settings);
            Ok(settings)
        }
        None => Ok(CounterStrafingSettings::default()),
    }
}

pub fn save_counter_strafing_settings(settings: &CounterStrafingSettings) -> Result<(), String> {
    let _guard = settings_file_guard()?;
    let mut root = read_settings_json()?;
    root["counterStrafing"] =
        serde_json::to_value(settings).map_err(|e| format!("序列化急停设置失败: {e}"))?;
    write_settings_json(&root)
}

pub fn save_counter_strafing_settings_if_current(
    settings: &CounterStrafingSettings,
    generation: u64,
    current_generation: &AtomicU64,
) -> Result<bool, String> {
    let _guard = settings_file_guard()?;
    if current_generation.load(Ordering::Acquire) != generation {
        return Ok(false);
    }
    let mut root = read_settings_json()?;
    root["counterStrafing"] =
        serde_json::to_value(settings).map_err(|e| format!("搴忓垪鍖栨€ュ仠璁剧疆澶辫触: {e}"))?;
    write_settings_json(&root)?;
    Ok(true)
}

pub fn load_gsi_metadata() -> Result<GsiMetadata, String> {
    let _guard = settings_file_guard()?;
    let root = read_settings_json()?;
    let Some(value) = root.get("gsi") else {
        return Err("GSI 配置元数据不存在".to_string());
    };
    serde_json::from_value(value.clone()).map_err(|e| format!("解析 GSI 配置元数据失败: {e}"))
}

pub fn save_gsi_metadata(metadata: &GsiMetadata) -> Result<(), String> {
    let _guard = settings_file_guard()?;
    let mut root = read_settings_json()?;
    root["gsi"] =
        serde_json::to_value(metadata).map_err(|e| format!("序列化 GSI 配置元数据失败: {e}"))?;
    write_settings_json(&root)
}

pub fn load_hud_layout_v3_json() -> Result<Option<Value>, String> {
    let _guard = settings_file_guard()?;
    let root = read_settings_json()?;
    Ok(root.get(HUD_LAYOUT_V3_KEY).cloned())
}

pub fn save_hud_layout_v3_json(value: &Value) -> Result<(), String> {
    let _guard = settings_file_guard()?;
    let mut root = read_settings_json()?;
    root[HUD_LAYOUT_V3_KEY] = value.clone();
    write_settings_json(&root)
}
