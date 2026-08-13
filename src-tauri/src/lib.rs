mod admin_relaunch;
mod counter_strafing;
mod gamebar_shortcut;
mod gamebar_widget;
mod shutdown;
mod update;

use admin_relaunch::relaunch_current_exe_as_admin;
use counter_strafing::{CounterStrafingRuntime, ASSESSMENT_HUD_WINDOW_LABEL, HUD_WINDOW_LABEL};
use tauri::{Emitter, Manager, RunEvent, WebviewWindowBuilder, WindowEvent};

const WEBVIEW_DATA_DIRNAME: &str = "cs-match-hud-webview-data";

pub(crate) fn portable_webview_data_dir() -> std::io::Result<std::path::PathBuf> {
    let exe = std::env::current_exe()?;
    let parent = exe.parent().ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "application executable has no parent directory",
        )
    })?;
    Ok(parent.join(WEBVIEW_DATA_DIRNAME))
}

#[tauri::command]
fn close_app(app: tauri::AppHandle) {
    shutdown_app(&app);
    app.exit(0);
}

#[tauri::command]
fn set_app_locale(
    app: tauri::AppHandle,
    state: tauri::State<'_, CounterStrafingRuntime>,
    locale: String,
) {
    let normalized = if locale.eq_ignore_ascii_case("en-US") {
        "en-US"
    } else {
        "zh-CN"
    };
    state.set_locale(&app, normalized);
    if let Some(window) = app.get_webview_window("main") {
        let title = if normalized == "en-US" {
            format!("CS Match HUD - By 小淳 v{}", env!("CARGO_PKG_VERSION"))
        } else {
            format!("CS 对局 HUD - By 小淳 v{}", env!("CARGO_PKG_VERSION"))
        };
        let _ = window.set_title(&title);
    }
}

#[tauri::command]
async fn relaunch_as_admin(app: tauri::AppHandle) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(relaunch_current_exe_as_admin)
        .await
        .map_err(|e| format!("重启任务失败: {e}"))??;
    app.exit(0);
    Ok(())
}

pub(crate) fn shutdown_app(app: &tauri::AppHandle) {
    if !shutdown::begin_app_shutdown() {
        return;
    }

    app.state::<CounterStrafingRuntime>().request_shutdown(app);
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(CounterStrafingRuntime::default())
        .setup(|app| {
            let main_config = app
                .config()
                .app
                .windows
                .iter()
                .find(|config| config.label == "main")
                .ok_or_else(|| {
                    std::io::Error::new(
                        std::io::ErrorKind::NotFound,
                        "main window configuration is missing",
                    )
                })?;
            let webview_data_dir = portable_webview_data_dir()?;
            std::fs::create_dir_all(&webview_data_dir)?;
            WebviewWindowBuilder::from_config(app, main_config)?
                .data_directory(webview_data_dir)
                .build()?;

            let version = env!("CARGO_PKG_VERSION");
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_title(&format!("CS 对局 HUD - By 小淳 v{version}"));
            }

            update::startup_update_maintenance(app.handle());
            app.state::<CounterStrafingRuntime>()
                .initialize(app.handle());

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            update::get_app_version,
            update::check_for_update,
            update::list_changelog_releases,
            update::get_changelog_release,
            update::download_update,
            update::apply_update_and_restart,
            counter_strafing::runtime::load_counter_strafing_settings_cmd,
            counter_strafing::runtime::save_counter_strafing_settings_cmd,
            counter_strafing::runtime::reset_counter_strafing_settings_cmd,
            counter_strafing::runtime::get_counter_strafing_snapshot,
            counter_strafing::runtime::get_gamebar_widget_connection_status,
            counter_strafing::runtime::get_counter_strafing_gsi_status,
            counter_strafing::runtime::install_or_repair_counter_strafing_gsi,
            counter_strafing::runtime::remove_counter_strafing_gsi_config,
            counter_strafing::runtime::clear_counter_strafing_records,
            counter_strafing::runtime::clear_counter_strafing_session_data,
            counter_strafing::runtime::start_counter_strafing,
            counter_strafing::runtime::stop_counter_strafing,
            counter_strafing::runtime::show_counter_strafing_hud,
            counter_strafing::runtime::hide_counter_strafing_hud,
            counter_strafing::runtime::hide_counter_strafing_desktop_overlays,
            counter_strafing::runtime::save_hud_bounds,
            counter_strafing::runtime::get_counter_strafing_assessment_snapshot,
            counter_strafing::runtime::clear_counter_strafing_assessment_records,
            counter_strafing::runtime::show_counter_strafing_assessment_hud,
            counter_strafing::runtime::hide_counter_strafing_assessment_hud,
            counter_strafing::runtime::save_counter_strafing_assessment_hud_bounds,
            counter_strafing::runtime::start_binding_capture,
            counter_strafing::runtime::cancel_binding_capture,
            counter_strafing::runtime::reset_key_map,
            gamebar_widget::get_gamebar_widget_status,
            gamebar_widget::check_gamebar_widget_update,
            gamebar_widget::install_or_update_gamebar_widget,
            gamebar_widget::install_gamebar_widget_from_local,
            gamebar_widget::find_gamebar_widget_dev_dist,
            gamebar_widget::uninstall_gamebar_widget,
            gamebar_widget::repair_gamebar_widget_connection,
            gamebar_widget::open_smart_app_control_settings,
            gamebar_widget::verify_gamebar_widget_runtime,
            relaunch_as_admin,
            close_app,
            set_app_locale,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app_handle, event| match event {
            RunEvent::ExitRequested { .. } => {
                shutdown_app(app_handle);
            }
            RunEvent::WindowEvent { label, event, .. } if label == HUD_WINDOW_LABEL => {
                match event {
                    WindowEvent::CloseRequested { api, .. } => {
                        if !shutdown::is_app_shutting_down() {
                            api.prevent_close();
                        }
                    }
                    WindowEvent::Moved(_) | WindowEvent::Resized(_) => {
                        let _ = app_handle
                            .state::<CounterStrafingRuntime>()
                            .save_hud_bounds_from_window(app_handle);
                    }
                    _ => {}
                }
            }
            RunEvent::WindowEvent { label, event, .. } if label == ASSESSMENT_HUD_WINDOW_LABEL => {
                match event {
                    WindowEvent::CloseRequested { api, .. } => {
                        if !shutdown::is_app_shutting_down() {
                            api.prevent_close();
                        }
                    }
                    WindowEvent::Moved(_) | WindowEvent::Resized(_) => {
                        let _ = app_handle
                            .state::<CounterStrafingRuntime>()
                            .save_assessment_hud_bounds_from_window(app_handle);
                    }
                    _ => {}
                }
            }
            RunEvent::WindowEvent { label, event, .. } if label == "main" => {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    if shutdown::is_app_shutting_down() {
                        shutdown_app(app_handle);
                    } else {
                        api.prevent_close();
                        let _ = app_handle.emit("app-close-requested", ());
                    }
                }
            }
            _ => {}
        });
}
