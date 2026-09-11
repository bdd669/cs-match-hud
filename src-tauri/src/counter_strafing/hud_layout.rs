use crate::counter_strafing::settings::{
    load_hud_layout_v3_json, save_hud_layout_v3_json, settings_directory,
};
use crate::counter_strafing::types::{
    clamp_gamebar_assessment_ratio, CounterStrafingWidgetSettings, HudAnchor, HudLayoutDocument,
    HudLayoutMode, HudModulePlacement,
};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::sync::RwLock;

const LEGACY_LAYOUT_FILENAME: &str = "hud-layout.json";
const LAYOUT_VERSION: u32 = 3;
const DEFAULT_DESIGN_WIDTH: f64 = 1920.0;
const DEFAULT_DESIGN_HEIGHT: f64 = 1080.0;
const GAMEBAR_DESIGN_WIDTH: f64 = 360.0;
const GAMEBAR_DESIGN_HEIGHT: f64 = 236.0;
const GAMEBAR_SIZE_EPSILON: f64 = 0.5;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DesktopHudPlacement {
    pub id: String,
    #[serde(default = "default_true")]
    pub visible: bool,
    #[serde(default)]
    pub locked: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub monitor_id: Option<String>,
    #[serde(default)]
    pub anchor: HudAnchor,
    #[serde(default)]
    pub offset_x: f64,
    #[serde(default)]
    pub offset_y: f64,
    #[serde(default = "default_module_width")]
    pub width: f64,
    #[serde(default = "default_module_height")]
    pub height: f64,
    #[serde(default = "default_opacity")]
    pub opacity: f64,
    #[serde(default)]
    pub z_index: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameBarModulePlacementV3 {
    pub id: String,
    #[serde(default = "default_true")]
    pub visible: bool,
    #[serde(default)]
    pub u: f64,
    #[serde(default)]
    pub v: f64,
    #[serde(default = "default_module_width")]
    pub width: f64,
    #[serde(default = "default_module_height")]
    pub height: f64,
    #[serde(default = "default_opacity")]
    pub opacity: f64,
    #[serde(default)]
    pub z_index: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DesktopHudLayoutV3 {
    #[serde(default = "default_design_width")]
    pub design_width: f64,
    #[serde(default = "default_design_height")]
    pub design_height: f64,
    #[serde(default)]
    pub modules: Vec<DesktopHudPlacement>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameBarHudLayoutV3 {
    #[serde(default)]
    pub mode: HudLayoutMode,
    #[serde(default = "default_safe_width")]
    pub design_width: f64,
    #[serde(default = "default_safe_height")]
    pub design_height: f64,
    #[serde(default)]
    pub modules: Vec<GameBarModulePlacementV3>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HudLayoutDocumentV3 {
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default)]
    pub revision: u64,
    #[serde(default)]
    pub desktop: DesktopHudLayoutV3,
    #[serde(default)]
    pub game_bar: GameBarHudLayoutV3,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameBarLayoutSizeRequest {
    pub request_id: String,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HudDesktopGeometryEvent {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub monitor_id: Option<String>,
    pub offset_x: f64,
    pub offset_y: f64,
    pub width: f64,
    pub height: f64,
}

impl Default for DesktopHudLayoutV3 {
    fn default() -> Self {
        Self {
            design_width: default_design_width(),
            design_height: default_design_height(),
            modules: default_desktop_modules(),
        }
    }
}

impl Default for GameBarHudLayoutV3 {
    fn default() -> Self {
        Self {
            mode: HudLayoutMode::Panel,
            design_width: default_safe_width(),
            design_height: default_safe_height(),
            modules: default_gamebar_modules(),
        }
    }
}

impl Default for HudLayoutDocumentV3 {
    fn default() -> Self {
        Self {
            version: LAYOUT_VERSION,
            revision: 0,
            desktop: DesktopHudLayoutV3::default(),
            game_bar: GameBarHudLayoutV3::default(),
        }
    }
}

pub struct HudLayoutService {
    document: RwLock<HudLayoutDocumentV3>,
}

impl Default for HudLayoutService {
    fn default() -> Self {
        Self {
            document: RwLock::new(HudLayoutDocumentV3::default()),
        }
    }
}

impl HudLayoutService {
    pub fn initialize(&self, legacy: &HudLayoutDocument) -> HudLayoutDocumentV3 {
        let document = load_document()
            .or_else(|_| migrate_v2_document(legacy))
            .unwrap_or_default();
        let document = normalize_document(document);
        let _ = save_document(&document);
        remove_legacy_layout_sidecar_files();
        if let Ok(mut current) = self.document.write() {
            *current = document.clone();
        }
        document
    }

    pub fn get(&self) -> HudLayoutDocumentV3 {
        self.document
            .read()
            .map(|document| document.clone())
            .unwrap_or_default()
    }

    pub fn apply(&self, draft: HudLayoutDocumentV3) -> Result<HudLayoutDocumentV3, String> {
        let current_revision = self.get().revision;
        let mut next = normalize_document(draft);
        next.version = LAYOUT_VERSION;
        next.revision = current_revision.wrapping_add(1).max(1);
        save_document(&next)?;
        let mut current = self
            .document
            .write()
            .map_err(|_| "HUD layout lock is unavailable".to_string())?;
        *current = next.clone();
        Ok(next)
    }

    pub fn reset(&self) -> Result<HudLayoutDocumentV3, String> {
        self.apply(HudLayoutDocumentV3::default())
    }
}

pub fn gamebar_modules_for_legacy_widget(
    document: &HudLayoutDocumentV3,
    widget: CounterStrafingWidgetSettings,
) -> Vec<HudModulePlacement> {
    let mut modules = Vec::new();
    let top_level = &document.game_bar.modules;
    let urgent = top_level
        .iter()
        .find(|module| module.id == "counter-strafing")
        .cloned()
        .unwrap_or_else(|| gamebar_module("counter-strafing", 0.0, 0.0, 360.0, 160.0, 0));
    let ratio = clamp_gamebar_assessment_ratio(widget.assessment_ratio);
    let mut assessment = legacy_module("counter-strafing-assessment");
    assessment.visible = widget.show_assessment_chart || !widget.show_shooting_chart;
    assessment.height = (ratio * 1000.0).max(80.0);
    assessment.z_index = if widget.assessment_on_top { 0 } else { 1 };
    let mut shooting = legacy_module("shooting-error");
    shooting.visible = widget.show_shooting_chart;
    shooting.height = ((1.0 - ratio) * 1000.0).max(80.0);
    shooting.z_index = if widget.assessment_on_top { 1 } else { 0 };
    let mut urgent_children = vec![assessment, shooting];
    urgent_children.sort_by_key(|module| module.z_index);
    let total_weight = urgent_children
        .iter()
        .map(|module| module.height.max(1.0))
        .sum::<f64>()
        .max(2.0);
    let canvas_width = document.game_bar.design_width.max(1.0);
    let canvas_height = document.game_bar.design_height.max(1.0);
    let parent_width = urgent.width.min(canvas_width).max(1.0);
    let parent_height = urgent.height.min(canvas_height).max(1.0);
    let urgent_x = urgent.u.clamp(0.0, 1.0) * (canvas_width - parent_width).max(0.0);
    let urgent_y = urgent.v.clamp(0.0, 1.0) * (canvas_height - parent_height).max(0.0);
    let mut child_y = urgent_y;
    for (index, mut placement) in urgent_children.into_iter().enumerate() {
        placement.visible &= urgent.visible;
        placement.opacity = (placement.opacity * urgent.opacity).clamp(0.15, 1.0);
        placement.width = parent_width;
        placement.height = (parent_height * placement.height.max(1.0) / total_weight).max(1.0);
        placement.u = if canvas_width > placement.width {
            urgent_x / (canvas_width - placement.width)
        } else {
            0.0
        }
        .clamp(0.0, 1.0);
        placement.v = if canvas_height > placement.height {
            child_y / (canvas_height - placement.height)
        } else {
            0.0
        }
        .clamp(0.0, 1.0);
        placement.z_index = urgent
            .z_index
            .saturating_mul(10)
            .saturating_add(index as i32);
        child_y += placement.height;
        modules.push(placement);
    }
    for module in top_level
        .iter()
        .filter(|module| module.id != "counter-strafing")
    {
        modules.push(HudModulePlacement {
            id: module.id.clone(),
            visible: module.visible,
            locked: false,
            monitor_id: None,
            u: module.u,
            v: module.v,
            width: module.width,
            height: module.height,
            opacity: module.opacity,
            z_index: module.z_index,
        });
    }
    modules
}

pub fn gamebar_module_rect(
    module: &GameBarModulePlacementV3,
    canvas_width: f64,
    canvas_height: f64,
) -> (f64, f64, f64, f64) {
    let width = module.width.min(canvas_width).max(1.0);
    let height = module.height.min(canvas_height).max(1.0);
    let max_x = (canvas_width - width).max(0.0);
    let max_y = (canvas_height - height).max(0.0);
    (
        module.u.clamp(0.0, 1.0) * max_x,
        module.v.clamp(0.0, 1.0) * max_y,
        width,
        height,
    )
}

pub fn gamebar_frames(
    document: &HudLayoutDocumentV3,
) -> Vec<crate::counter_strafing::types::GameBarWidgetFrame> {
    let canvas_width = GAMEBAR_DESIGN_WIDTH;
    let canvas_height = GAMEBAR_DESIGN_HEIGHT;
    document
        .game_bar
        .modules
        .iter()
        .map(|module| {
            let (x, y, width, height) = gamebar_module_rect(module, canvas_width, canvas_height);
            crate::counter_strafing::types::GameBarWidgetFrame {
                id: module.id.clone(),
                visible: module.visible,
                x,
                y,
                width,
                height,
                opacity: module.opacity,
                z_index: module.z_index,
            }
        })
        .collect()
}

pub fn sync_legacy_layout_cache(
    document: &HudLayoutDocumentV3,
    legacy: &mut HudLayoutDocument,
    widget: CounterStrafingWidgetSettings,
) {
    legacy.version = 2;
    legacy.game_bar_mode = document.game_bar.mode;
    legacy.desktop.canvas_width = document.desktop.design_width;
    legacy.desktop.canvas_height = document.desktop.design_height;
    legacy.desktop.mode = HudLayoutMode::Canvas;
    legacy.desktop.modules = document
        .desktop
        .modules
        .iter()
        .map(|module| {
            let max_x = (document.desktop.design_width - module.width).max(0.0);
            let max_y = (document.desktop.design_height - module.height).max(0.0);
            let (anchor_x, anchor_y) = anchor_origin(module.anchor, max_x, max_y);
            HudModulePlacement {
                id: module.id.clone(),
                visible: module.visible,
                locked: module.locked,
                monitor_id: module.monitor_id.clone(),
                u: if max_x > 0.0 {
                    (anchor_x + module.offset_x) / max_x
                } else {
                    0.0
                }
                .clamp(0.0, 1.0),
                v: if max_y > 0.0 {
                    (anchor_y + module.offset_y) / max_y
                } else {
                    0.0
                }
                .clamp(0.0, 1.0),
                width: module.width,
                height: module.height,
                opacity: module.opacity,
                z_index: module.z_index,
            }
        })
        .collect();
    let modules = gamebar_modules_for_legacy_widget(document, widget);
    for profile in [&mut legacy.game_bar_panel, &mut legacy.game_bar_canvas] {
        profile.mode = document.game_bar.mode;
        profile.canvas_width = document.game_bar.design_width;
        profile.canvas_height = document.game_bar.design_height;
        profile.modules = modules.clone();
    }
}

fn load_document() -> Result<HudLayoutDocumentV3, String> {
    match load_hud_layout_v3_json()? {
        Some(value) => parse_layout_v3(value).or_else(|_| load_legacy_sidecar_document()),
        None => load_legacy_sidecar_document(),
    }
}

fn parse_layout_v3(value: serde_json::Value) -> Result<HudLayoutDocumentV3, String> {
    let document: HudLayoutDocumentV3 = serde_json::from_value(value)
        .map_err(|error| format!("Failed to parse HUD layout: {error}"))?;
    if document.version == LAYOUT_VERSION {
        Ok(document)
    } else {
        Err("Unsupported HUD layout version".to_string())
    }
}

fn load_legacy_sidecar_document() -> Result<HudLayoutDocumentV3, String> {
    let path = legacy_layout_path()?;
    if !path.exists() {
        return Err("HUD layout has not been created".to_string());
    }
    let content = fs::read_to_string(&path)
        .map_err(|error| format!("Failed to read HUD layout ({path:?}): {error}"))?;
    match serde_json::from_str::<HudLayoutDocumentV3>(&content) {
        Ok(document) if document.version == LAYOUT_VERSION => Ok(document),
        Ok(_) => Err("Unsupported HUD layout version".to_string()),
        Err(error) => Err(format!("Failed to parse HUD layout: {error}")),
    }
}

fn migrate_v2_document(legacy: &HudLayoutDocument) -> Result<HudLayoutDocumentV3, String> {
    let mut document = HudLayoutDocumentV3::default();
    document.desktop.modules = default_desktop_modules()
        .into_iter()
        .map(|mut target| {
            if let Some(source) = legacy
                .desktop
                .modules
                .iter()
                .find(|item| item.id == target.id)
            {
                target.visible = source.visible;
                target.locked = source.locked;
                target.monitor_id = source.monitor_id.clone();
                target.offset_x = source.u.clamp(0.0, 1.0)
                    * (document.desktop.design_width - source.width).max(0.0);
                target.offset_y = source.v.clamp(0.0, 1.0)
                    * (document.desktop.design_height - source.height).max(0.0);
                target.width = source.width;
                target.height = source.height;
                target.opacity = source.opacity;
                target.z_index = source.z_index;
            }
            target
        })
        .collect();
    document.game_bar.mode = legacy.game_bar_mode;
    let source = match legacy.game_bar_mode {
        HudLayoutMode::Panel => &legacy.game_bar_panel,
        HudLayoutMode::Canvas => &legacy.game_bar_canvas,
    };
    document.game_bar.design_width = source.canvas_width;
    document.game_bar.design_height = source.canvas_height;
    for target in &mut document.game_bar.modules {
        if target.id == "counter-strafing" {
            let children: Vec<_> = source
                .modules
                .iter()
                .filter(|item| {
                    item.id == "counter-strafing-assessment" || item.id == "shooting-error"
                })
                .collect();
            target.visible = children.iter().any(|item| item.visible);
            target.height = children
                .iter()
                .map(|item| item.height)
                .sum::<f64>()
                .max(80.0);
            continue;
        }
        if let Some(item) = source.modules.iter().find(|item| item.id == target.id) {
            target.visible = item.visible;
            target.u = item.u;
            target.v = item.v;
            target.width = item.width;
            target.height = item.height;
            target.opacity = item.opacity;
            target.z_index = item.z_index;
        }
    }
    let document = normalize_document(document);
    Ok(document)
}

pub fn normalize_document(mut document: HudLayoutDocumentV3) -> HudLayoutDocumentV3 {
    document.game_bar.mode = HudLayoutMode::Panel;
    document.version = LAYOUT_VERSION;
    document.desktop.design_width = finite_clamp(
        document.desktop.design_width,
        640.0,
        7680.0,
        default_design_width(),
    );
    document.desktop.design_height = finite_clamp(
        document.desktop.design_height,
        480.0,
        4320.0,
        default_design_height(),
    );
    document.desktop.modules = merge_desktop_modules(document.desktop.modules);
    document.game_bar.modules = merge_gamebar_modules(document.game_bar.modules);
    migrate_gamebar_to_fixed_canvas(&mut document.game_bar);
    for module in &mut document.game_bar.modules {
        let (x, y, _, _) = gamebar_module_rect(module, GAMEBAR_DESIGN_WIDTH, GAMEBAR_DESIGN_HEIGHT);
        module.width = finite_clamp(
            module.width,
            120.0,
            GAMEBAR_DESIGN_WIDTH,
            default_module_width(),
        );
        module.height = finite_clamp(module.height, 64.0, GAMEBAR_DESIGN_HEIGHT, 64.0);
        let max_x = (GAMEBAR_DESIGN_WIDTH - module.width).max(0.0);
        let max_y = (GAMEBAR_DESIGN_HEIGHT - module.height).max(0.0);
        module.u = if max_x > 0.0 {
            (x.clamp(0.0, max_x) / max_x).clamp(0.0, 1.0)
        } else {
            0.0
        };
        module.v = if max_y > 0.0 {
            (y.clamp(0.0, max_y) / max_y).clamp(0.0, 1.0)
        } else {
            0.0
        };
    }
    document.game_bar.design_width = GAMEBAR_DESIGN_WIDTH;
    document.game_bar.design_height = GAMEBAR_DESIGN_HEIGHT;
    document
}

fn merge_desktop_modules(loaded: Vec<DesktopHudPlacement>) -> Vec<DesktopHudPlacement> {
    default_desktop_modules()
        .into_iter()
        .map(|default| {
            loaded
                .iter()
                .find(|item| item.id == default.id)
                .cloned()
                .unwrap_or(default)
        })
        .map(|mut item| {
            item.offset_x = finite_clamp(item.offset_x, -7680.0, 7680.0, 0.0);
            item.offset_y = finite_clamp(item.offset_y, -4320.0, 4320.0, 0.0);
            item.width = finite_clamp(item.width, 120.0, 1920.0, default_module_width());
            item.height = finite_clamp(item.height, 80.0, 1080.0, default_module_height());
            item.opacity = finite_clamp(item.opacity, 0.15, 1.0, default_opacity());
            item
        })
        .collect()
}

fn merge_gamebar_modules(loaded: Vec<GameBarModulePlacementV3>) -> Vec<GameBarModulePlacementV3> {
    default_gamebar_modules()
        .into_iter()
        .map(|default| {
            loaded
                .iter()
                .find(|item| item.id == default.id)
                .cloned()
                .unwrap_or(default)
        })
        .map(|mut item| {
            item.u = finite_clamp(item.u, 0.0, 1.0, 0.0);
            item.v = finite_clamp(item.v, 0.0, 1.0, 0.0);
            item.width = finite_clamp(item.width, 1.0, 7680.0, default_module_width());
            item.height = finite_clamp(item.height, 1.0, 4320.0, default_module_height());
            item.opacity = finite_clamp(item.opacity, 0.15, 1.0, default_opacity());
            item
        })
        .collect()
}

fn migrate_gamebar_to_fixed_canvas(layout: &mut GameBarHudLayoutV3) {
    let old_width = if layout.design_width.is_finite() && layout.design_width > 0.0 {
        layout.design_width
    } else {
        GAMEBAR_DESIGN_WIDTH
    };
    let old_height = if layout.design_height.is_finite() && layout.design_height > 0.0 {
        layout.design_height
    } else {
        GAMEBAR_DESIGN_HEIGHT
    };
    if (old_width - GAMEBAR_DESIGN_WIDTH).abs() <= GAMEBAR_SIZE_EPSILON
        && (old_height - GAMEBAR_DESIGN_HEIGHT).abs() <= GAMEBAR_SIZE_EPSILON
    {
        layout.design_width = GAMEBAR_DESIGN_WIDTH;
        layout.design_height = GAMEBAR_DESIGN_HEIGHT;
        return;
    }

    let scale = (GAMEBAR_DESIGN_WIDTH / old_width).min(GAMEBAR_DESIGN_HEIGHT / old_height);
    let origin_x = (GAMEBAR_DESIGN_WIDTH - old_width * scale) / 2.0;
    let origin_y = (GAMEBAR_DESIGN_HEIGHT - old_height * scale) / 2.0;
    for module in &mut layout.modules {
        let (x, y, width, height) = gamebar_module_rect(module, old_width, old_height);
        let next_width = (width * scale).clamp(120.0, GAMEBAR_DESIGN_WIDTH);
        let next_height = (height * scale).clamp(64.0, GAMEBAR_DESIGN_HEIGHT);
        let next_x =
            (origin_x + x * scale).clamp(0.0, (GAMEBAR_DESIGN_WIDTH - next_width).max(0.0));
        let next_y =
            (origin_y + y * scale).clamp(0.0, (GAMEBAR_DESIGN_HEIGHT - next_height).max(0.0));
        let max_x = (GAMEBAR_DESIGN_WIDTH - next_width).max(0.0);
        let max_y = (GAMEBAR_DESIGN_HEIGHT - next_height).max(0.0);
        module.width = next_width;
        module.height = next_height;
        module.u = if max_x > 0.0 {
            (next_x / max_x).clamp(0.0, 1.0)
        } else {
            0.0
        };
        module.v = if max_y > 0.0 {
            (next_y / max_y).clamp(0.0, 1.0)
        } else {
            0.0
        };
    }
    layout.design_width = GAMEBAR_DESIGN_WIDTH;
    layout.design_height = GAMEBAR_DESIGN_HEIGHT;
}

#[cfg(test)]
fn gamebar_modules_overlap(layout: &GameBarHudLayoutV3) -> bool {
    let rects: Vec<(f64, f64, f64, f64)> = layout
        .modules
        .iter()
        .filter(|module| module.visible)
        .map(|module| {
            let x = module.u * (layout.design_width - module.width).max(0.0);
            let y = module.v * (layout.design_height - module.height).max(0.0);
            (x, y, x + module.width, y + module.height)
        })
        .collect();
    rects.iter().enumerate().any(|(index, left)| {
        rects.iter().skip(index + 1).any(|right| {
            left.0 < right.2 && left.2 > right.0 && left.1 < right.3 && left.3 > right.1
        })
    })
}

fn save_document(document: &HudLayoutDocumentV3) -> Result<(), String> {
    let value = serde_json::to_value(document)
        .map_err(|error| format!("Failed to serialize HUD layout: {error}"))?;
    save_hud_layout_v3_json(&value)
}

fn legacy_layout_path() -> Result<PathBuf, String> {
    Ok(settings_directory()?.join(LEGACY_LAYOUT_FILENAME))
}

fn remove_legacy_layout_sidecar_files() {
    let Ok(directory) = settings_directory() else {
        return;
    };
    for name in [
        LEGACY_LAYOUT_FILENAME,
        "hud-layout.tmp",
        "hud-layout.previous.json",
        "hud-layout.invalid.json",
        "hud-layout-v2-backup.json",
    ] {
        let _ = fs::remove_file(directory.join(name));
    }
}

fn default_desktop_modules() -> Vec<DesktopHudPlacement> {
    vec![
        desktop_module("counter-strafing-assessment", 56.0, 48.0, 360.0, 180.0, 0),
        desktop_module("shooting-error", 56.0, 244.0, 360.0, 116.0, 1),
        desktop_module("recoil-trace", 1504.0, 48.0, 360.0, 240.0, 2),
        desktop_module("air-strafe-sync", 1504.0, 304.0, 320.0, 96.0, 3),
    ]
}

fn default_gamebar_modules() -> Vec<GameBarModulePlacementV3> {
    let mut layout = GameBarHudLayoutV3 {
        mode: HudLayoutMode::Panel,
        design_width: default_safe_width(),
        design_height: default_safe_height(),
        modules: vec![
            gamebar_module("counter-strafing", 0.0, 0.0, default_safe_width(), 108.0, 0),
            gamebar_module("recoil-trace", 0.0, 0.0, default_safe_width(), 64.0, 1),
            gamebar_module("air-strafe-sync", 0.0, 0.0, default_safe_width(), 64.0, 2),
        ],
    };
    restack_gamebar_panel(&mut layout);
    layout.modules
}

fn restack_gamebar_panel(layout: &mut GameBarHudLayoutV3) {
    layout.design_width = default_safe_width();
    layout.design_height = default_safe_height();
    let min_height = 64.0;
    let count = layout.modules.len();
    if count == 0 {
        return;
    }
    let extra = (layout.design_height - min_height * count as f64).max(0.0);
    let mut order: Vec<usize> = (0..count).collect();
    order.sort_by_key(|&index| layout.modules[index].z_index);
    let mut y = 0.0;
    for (rank, &index) in order.iter().enumerate() {
        let height = if rank + 1 == count {
            (layout.design_height - y).max(min_height)
        } else if rank == 0 {
            min_height + extra
        } else {
            min_height
        };
        let module = &mut layout.modules[index];
        module.u = 0.0;
        module.width = layout.design_width;
        module.height = height;
        let max_y = (layout.design_height - height).max(0.0);
        module.v = if max_y <= 0.0 {
            0.0
        } else {
            (y / max_y).clamp(0.0, 1.0)
        };
        y += height;
    }
}

fn desktop_module(
    id: &str,
    offset_x: f64,
    offset_y: f64,
    width: f64,
    height: f64,
    z_index: i32,
) -> DesktopHudPlacement {
    DesktopHudPlacement {
        id: id.to_string(),
        visible: true,
        locked: false,
        monitor_id: None,
        anchor: HudAnchor::TopLeft,
        offset_x,
        offset_y,
        width,
        height,
        opacity: 1.0,
        z_index,
    }
}

fn gamebar_module(
    id: &str,
    u: f64,
    v: f64,
    width: f64,
    height: f64,
    z_index: i32,
) -> GameBarModulePlacementV3 {
    GameBarModulePlacementV3 {
        id: id.to_string(),
        visible: true,
        u,
        v,
        width,
        height,
        opacity: 1.0,
        z_index,
    }
}

fn legacy_module(id: &str) -> HudModulePlacement {
    HudModulePlacement {
        id: id.to_string(),
        visible: true,
        locked: false,
        monitor_id: None,
        u: 0.0,
        v: 0.0,
        width: default_module_width(),
        height: default_module_height(),
        opacity: default_opacity(),
        z_index: 0,
    }
}

fn finite_clamp(value: f64, min: f64, max: f64, fallback: f64) -> f64 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        fallback
    }
}

pub(crate) fn anchor_origin(anchor: HudAnchor, max_x: f64, max_y: f64) -> (f64, f64) {
    let x = match anchor {
        HudAnchor::TopLeft | HudAnchor::BottomLeft => 0.0,
        HudAnchor::TopCenter | HudAnchor::BottomCenter => max_x / 2.0,
        HudAnchor::TopRight | HudAnchor::BottomRight => max_x,
    };
    let y = match anchor {
        HudAnchor::TopLeft | HudAnchor::TopCenter | HudAnchor::TopRight => 0.0,
        HudAnchor::BottomLeft | HudAnchor::BottomCenter | HudAnchor::BottomRight => max_y,
    };
    (x, y)
}

fn default_true() -> bool {
    true
}
fn default_version() -> u32 {
    LAYOUT_VERSION
}
fn default_design_width() -> f64 {
    DEFAULT_DESIGN_WIDTH
}
fn default_design_height() -> f64 {
    DEFAULT_DESIGN_HEIGHT
}
fn default_safe_width() -> f64 {
    GAMEBAR_DESIGN_WIDTH
}
fn default_safe_height() -> f64 {
    GAMEBAR_DESIGN_HEIGHT
}
fn default_module_width() -> f64 {
    360.0
}
fn default_module_height() -> f64 {
    116.0
}
fn default_opacity() -> f64 {
    1.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_values_are_clamped_and_unknown_modules_are_removed() {
        let mut document = HudLayoutDocumentV3::default();
        document.game_bar.design_width = f64::NAN;
        document.game_bar.modules[0].u = 5.0;
        document
            .game_bar
            .modules
            .push(gamebar_module("unknown", 0.0, 0.0, 100.0, 100.0, 99));
        let normalized = normalize_document(document);
        assert_eq!(normalized.game_bar.design_width, 360.0);
        assert!(normalized.game_bar.modules.iter().all(|module| {
            module.u.is_finite() && module.u >= 0.0 && module.u <= 1.0 && module.id != "unknown"
        }));
        assert_eq!(normalized.game_bar.modules.len(), 3);
    }

    #[test]
    fn legacy_widget_adapter_exposes_three_features_with_urgent_children() {
        let mut document = HudLayoutDocumentV3::default();
        document.game_bar.design_width = 1920.0;
        document.game_bar.design_height = 1080.0;
        let urgent = document
            .game_bar
            .modules
            .iter_mut()
            .find(|module| module.id == "counter-strafing")
            .unwrap();
        urgent.u = 1.0;
        urgent.v = 1.0;
        urgent.width = 400.0;
        urgent.height = 240.0;
        let modules = gamebar_modules_for_legacy_widget(
            &document,
            CounterStrafingWidgetSettings {
                show_assessment_chart: false,
                show_shooting_chart: true,
                assessment_ratio: 0.3,
                assessment_on_top: false,
            },
        );
        assert_eq!(modules.len(), 4);
        assert!(modules.iter().any(|module| module.id == "recoil-trace"));
        assert!(modules.iter().any(|module| module.id == "air-strafe-sync"));
        let urgent_children: Vec<_> = modules
            .iter()
            .filter(|module| {
                module.id == "counter-strafing-assessment" || module.id == "shooting-error"
            })
            .collect();
        assert!(urgent_children.iter().all(|module| module.width == 400.0));
        assert!(urgent_children.iter().all(|module| module.u > 0.99));
        assert!(
            !urgent_children
                .iter()
                .find(|module| module.id == "counter-strafing-assessment")
                .unwrap()
                .visible
        );
        assert_eq!(urgent_children[0].id, "shooting-error");
        assert!((urgent_children[0].height - 168.0).abs() < 0.001);
        assert!((urgent_children[1].height - 72.0).abs() < 0.001);
        assert!(
            (urgent_children
                .iter()
                .map(|module| module.height)
                .sum::<f64>()
                - 240.0)
                .abs()
                < 0.001
        );
    }

    #[test]
    fn desktop_anchor_offsets_are_converted_to_absolute_legacy_coordinates() {
        let mut document = HudLayoutDocumentV3::default();
        let module = document
            .desktop
            .modules
            .iter_mut()
            .find(|module| module.id == "recoil-trace")
            .unwrap();
        module.anchor = HudAnchor::BottomRight;
        module.offset_x = -32.0;
        module.offset_y = -24.0;
        let mut legacy = HudLayoutDocument::default();
        sync_legacy_layout_cache(
            &document,
            &mut legacy,
            CounterStrafingWidgetSettings::default(),
        );
        let converted = legacy
            .desktop
            .modules
            .iter()
            .find(|module| module.id == "recoil-trace")
            .unwrap();
        assert!((converted.u - (1.0 - 32.0 / (1920.0 - 360.0))).abs() < 0.000_001);
        assert!((converted.v - (1.0 - 24.0 / (1080.0 - 240.0))).abs() < 0.000_001);
    }

    #[test]
    fn default_panel_modules_fill_the_compact_card_without_overlap() {
        let layout = GameBarHudLayoutV3::default();
        assert_eq!(layout.mode, HudLayoutMode::Panel);
        assert!(!gamebar_modules_overlap(&layout));
        let height_sum: f64 = layout.modules.iter().map(|module| module.height).sum();
        assert!((height_sum - layout.design_height).abs() < 0.001);
    }

    #[test]
    fn default_top_level_modules_do_not_overlap() {
        let document = HudLayoutDocumentV3::default();
        assert_eq!(document.game_bar.design_width, 360.0);
        assert_eq!(document.game_bar.design_height, 236.0);
        assert!(!gamebar_modules_overlap(&document.game_bar));
        let frames = gamebar_frames(&document);
        assert_eq!(frames.len(), 3);
        let height: f64 = frames.iter().map(|frame| frame.height).sum();
        assert!((height - 236.0).abs() < 0.001);
    }

    #[test]
    fn overlapping_panel_layout_is_preserved_on_normalize() {
        let mut document = HudLayoutDocumentV3::default();
        document.game_bar.mode = HudLayoutMode::Panel;
        document.game_bar.modules = vec![
            gamebar_module("counter-strafing", 0.0, 0.0, 200.0, 80.0, 0),
            gamebar_module("recoil-trace", 0.2, 0.1, 200.0, 80.0, 1),
            gamebar_module("air-strafe-sync", 0.4, 0.2, 160.0, 72.0, 2),
        ];
        assert!(gamebar_modules_overlap(&document.game_bar));
        document = normalize_document(document);
        assert_eq!(document.game_bar.mode, HudLayoutMode::Panel);
        assert!(gamebar_modules_overlap(&document.game_bar));
        assert!((document.game_bar.modules[0].width - 200.0).abs() < 0.001);
        assert!((document.game_bar.modules[0].u).abs() < 0.001);
    }

    #[test]
    fn variable_canvas_is_mapped_into_the_fixed_panel() {
        let mut document = HudLayoutDocumentV3::default();
        document.game_bar.mode = HudLayoutMode::Canvas;
        document.game_bar.design_width = 1920.0;
        document.game_bar.design_height = 1080.0;
        document.game_bar.modules[0].width = 480.0;
        document.game_bar.modules[0].height = 240.0;
        document.game_bar.modules[0].u = 0.8;
        document = normalize_document(document);
        assert_eq!(document.game_bar.mode, HudLayoutMode::Panel);
        assert_eq!(document.game_bar.design_width, 360.0);
        assert_eq!(document.game_bar.design_height, 236.0);
        assert!(document.game_bar.modules[0].width <= 360.0);
        assert!(document.game_bar.modules[0].height <= 236.0);
        let frames = gamebar_frames(&document);
        assert_eq!(frames.len(), 3);
        assert!(frames
            .iter()
            .all(|frame| frame.id != "counter-strafing-assessment"));
        assert!(frames.iter().any(|frame| frame.id == "counter-strafing"));
        let urgent = frames
            .iter()
            .find(|frame| frame.id == "counter-strafing")
            .unwrap();
        assert!((urgent.width - 120.0).abs() < 0.001);
        assert!((urgent.height - 64.0).abs() < 0.001);
        assert!(urgent.x > 0.0);
    }

    #[test]
    fn top_level_frames_keep_urgent_children_inside_the_parent() {
        let document = HudLayoutDocumentV3::default();
        let frames = gamebar_frames(&document);
        let modules =
            gamebar_modules_for_legacy_widget(&document, CounterStrafingWidgetSettings::default());
        assert_eq!(frames.len(), 3);
        assert_eq!(modules.len(), 4);
        let parent = frames
            .iter()
            .find(|frame| frame.id == "counter-strafing")
            .unwrap();
        let children: Vec<_> = modules
            .iter()
            .filter(|module| {
                module.id == "counter-strafing-assessment" || module.id == "shooting-error"
            })
            .collect();
        let child_height: f64 = children.iter().map(|module| module.height).sum();
        assert!((child_height - parent.height).abs() < 0.001);
        assert!(children
            .iter()
            .all(|module| (module.width - parent.width).abs() < 0.001));
    }

    #[test]
    fn overlap_detection_only_applies_to_visible_canvas_modules() {
        let mut layout = GameBarHudLayoutV3 {
            mode: HudLayoutMode::Canvas,
            design_width: 1920.0,
            design_height: 1080.0,
            modules: default_gamebar_modules(),
        };
        layout.modules[0].u = 0.0;
        layout.modules[1].u = 0.0;
        layout.modules[0].v = 0.0;
        layout.modules[1].v = 0.0;
        assert!(gamebar_modules_overlap(&layout));
        layout.modules[1].visible = false;
        assert!(!gamebar_modules_overlap(&layout));
    }
}
