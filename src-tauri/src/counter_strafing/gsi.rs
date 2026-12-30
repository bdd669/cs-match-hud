use crate::counter_strafing::input_analysis::{AmmoDropObservation, InputAnalysisContext};
use crate::counter_strafing::settings::{load_gsi_metadata, save_gsi_metadata, GsiMetadata};
use crate::counter_strafing::thread_join::join_with_timeout;
use crate::counter_strafing::types::{
    GsiConnectionState, GsiIgnoredCounts, GsiStatus, SampleContextMode,
};
use crate::counter_strafing::win_input;
use serde_json::Value;
use std::fs;
use std::io::{ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};
use uuid::Uuid;

const CONFIG_FILENAME: &str = "gamestate_integration_cs_match_hud.cfg";
const ENDPOINT_PATH: &str = "/cs-match-hud-gsi";
const PORT_START: u16 = 31990;
const PORT_END: u16 = 31999;
const MAX_BODY_SIZE: usize = 64 * 1024;
const STALE_AFTER: Duration = Duration::from_secs(3);
const AMMO_CONFIRM_WINDOW: Duration = Duration::from_millis(300);
const FOREGROUND_CHECK_INTERVAL: Duration = Duration::from_millis(50);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GsiIgnoreReason {
    NonFirearm,
    InvalidContext,
    NotForeground,
    DeadOrSpectating,
    EmptyMagazine,
}

#[derive(Debug, Clone)]
pub struct GsiDecision {
    pub mode: SampleContextMode,
    pub allowed: bool,
    pub reason: Option<GsiIgnoreReason>,
    pub weapon_name: Option<String>,
    pub shot_confirmed: bool,
}

impl GsiDecision {
    fn basic() -> Self {
        Self {
            mode: SampleContextMode::Basic,
            allowed: true,
            reason: None,
            weapon_name: None,
            shot_confirmed: false,
        }
    }
}

#[derive(Debug, Clone, Default)]
struct ActiveWeapon {
    name: Option<String>,
    kind: Option<String>,
    ammo_clip: Option<i64>,
}

#[derive(Debug, Clone, Default)]
struct GameContext {
    provider_steam_id: Option<String>,
    player_steam_id: Option<String>,
    activity: Option<String>,
    health: Option<i64>,
    map_phase: Option<String>,
    round_phase: Option<String>,
    countdown_phase: Option<String>,
    weapon: Option<ActiveWeapon>,
}

#[derive(Default)]
struct SharedState {
    enabled: bool,
    configured: bool,
    restart_required: bool,
    port_conflict: bool,
    config_path: Option<PathBuf>,
    error: Option<String>,
    last_received: Option<Instant>,
    context: Option<GameContext>,
    last_ammo_drop: Option<(Instant, String, bool)>,
    last_gsi_qpc: Option<f64>,
    ammo_drop_seq: u64,
    pending_ammo_drops: Vec<AmmoDropObservation>,
    foreground_cache: Option<(Instant, Option<bool>)>,
    ignored: GsiIgnoredCounts,
}

struct GsiServer {
    stop: Arc<AtomicBool>,
    listener: Arc<Mutex<Option<TcpListener>>>,
    handle: Option<JoinHandle<()>>,
}

impl GsiServer {
    fn stop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Ok(mut listener) = self.listener.lock() {
            *listener = None;
        }
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for GsiServer {
    fn drop(&mut self) {
        self.stop();
    }
}

pub struct GsiService {
    shared: Arc<Mutex<SharedState>>,
    filter_enabled: Arc<AtomicBool>,
    server: Option<GsiServer>,
}

#[derive(Clone)]
pub struct GsiInputReader {
    shared: Arc<Mutex<SharedState>>,
    filter_enabled: Arc<AtomicBool>,
}

impl Default for GsiInputReader {
    fn default() -> Self {
        Self {
            shared: Arc::new(Mutex::new(SharedState::default())),
            filter_enabled: Arc::new(AtomicBool::new(false)),
        }
    }
}

impl GsiInputReader {
    pub fn set_filter_enabled(&self, enabled: bool) {
        self.filter_enabled.store(enabled, Ordering::Release);
    }

    pub fn status(&self) -> GsiStatus {
        let enabled = self.filter_enabled.load(Ordering::Acquire);
        let mut status = self
            .shared
            .lock()
            .map(|shared| status_from_shared(&shared))
            .unwrap_or_else(|_| GsiStatus {
                enabled: true,
                connection_state: GsiConnectionState::Error,
                message: Some("GSI 状态不可用".to_string()),
                ..Default::default()
            });
        if !enabled {
            status.enabled = false;
            status.connection_state = GsiConnectionState::Disabled;
        }
        status
    }

    pub fn active_weapon_name(&self) -> Option<String> {
        self.shared.lock().ok().and_then(|shared| {
            if !is_fresh(shared.last_received) {
                return None;
            }
            shared
                .context
                .as_ref()
                .and_then(|context| context.weapon.as_ref())
                .and_then(|weapon| weapon.name.clone())
        })
    }

    pub fn decision(&self, shooting: bool) -> GsiDecision {
        if !self.filter_enabled.load(Ordering::Acquire) {
            return GsiDecision::basic();
        }
        let Ok(mut shared) = self.shared.lock() else {
            return GsiDecision::basic();
        };
        if !self.filter_enabled.load(Ordering::Acquire) {
            return GsiDecision::basic();
        }
        let foreground = cached_cs2_foreground(&mut shared);
        decision_from_shared(&shared, shooting, foreground)
    }

    pub fn record_ignored(&self, reason: GsiIgnoreReason) {
        if let Ok(mut shared) = self.shared.lock() {
            match reason {
                GsiIgnoreReason::NonFirearm => shared.ignored.non_firearm += 1,
                GsiIgnoreReason::InvalidContext => shared.ignored.invalid_context += 1,
                GsiIgnoreReason::NotForeground => shared.ignored.not_foreground += 1,
                GsiIgnoreReason::DeadOrSpectating => shared.ignored.dead_or_spectating += 1,
                GsiIgnoreReason::EmptyMagazine => shared.ignored.empty_magazine += 1,
            }
        }
    }

    pub fn drain_ammo_drops(&self) -> Vec<AmmoDropObservation> {
        let Ok(mut shared) = self.shared.lock() else {
            return Vec::new();
        };
        std::mem::take(&mut shared.pending_ammo_drops)
    }

    pub fn claim_shot_confirmation(&self, weapon_name: &str) {
        let Ok(mut shared) = self.shared.lock() else {
            return;
        };
        if let Some((when, name, claimed)) = shared.last_ammo_drop.as_mut() {
            if !*claimed && when.elapsed() <= AMMO_CONFIRM_WINDOW && name == weapon_name {
                *claimed = true;
            }
        }
    }

    pub fn clear_ignored(&self) {
        if let Ok(mut shared) = self.shared.lock() {
            shared.ignored = GsiIgnoredCounts::default();
        }
    }

    pub fn input_analysis_context(&self) -> InputAnalysisContext {
        if !self.filter_enabled.load(Ordering::Acquire) {
            return InputAnalysisContext {
                allowed: true,
                recoil_allowed: true,
                input_only: true,
            };
        }
        let Ok(mut shared) = self.shared.lock() else {
            return InputAnalysisContext {
                allowed: true,
                recoil_allowed: true,
                input_only: true,
            };
        };
        if !self.filter_enabled.load(Ordering::Acquire) {
            return InputAnalysisContext {
                allowed: true,
                recoil_allowed: true,
                input_only: true,
            };
        }
        let foreground = cached_cs2_foreground(&mut shared);
        let decision = decision_from_shared(&shared, false, foreground);
        let recoil_decision = decision_from_shared(&shared, true, foreground);
        InputAnalysisContext {
            allowed: decision.allowed,
            recoil_allowed: recoil_decision.allowed,
            input_only: decision.mode == SampleContextMode::Basic,
        }
    }
}

enum GsiSupervisorCommand {
    SetEnabled {
        app: AppHandle,
        enabled: bool,
    },
    Install {
        app: AppHandle,
        cs2_path: Option<String>,
        reply: mpsc::SyncSender<Result<GsiStatus, String>>,
    },
    InstallAsync {
        app: AppHandle,
        cs2_path: Option<String>,
    },
    Remove {
        app: AppHandle,
        reply: mpsc::SyncSender<Result<GsiStatus, String>>,
    },
    Shutdown {
        reply: mpsc::SyncSender<()>,
    },
}

pub struct GsiSupervisor {
    sender: crossbeam_channel::Sender<GsiSupervisorCommand>,
    reader: GsiInputReader,
    worker: Mutex<Option<JoinHandle<()>>>,
}

impl Default for GsiSupervisor {
    fn default() -> Self {
        let service = GsiService::default();
        let reader = service.input_reader();
        let (sender, receiver) = crossbeam_channel::unbounded();
        let worker = thread::Builder::new()
            .name("gsi-supervisor".to_string())
            .spawn(move || run_gsi_supervisor(service, receiver))
            .expect("failed to start GSI supervisor");
        Self {
            sender,
            reader,
            worker: Mutex::new(Some(worker)),
        }
    }
}

impl GsiSupervisor {
    pub fn reader(&self) -> GsiInputReader {
        self.reader.clone()
    }

    pub fn set_enabled(&self, app: &AppHandle, enabled: bool) {
        self.reader.set_filter_enabled(enabled);
        let _ = self.sender.send(GsiSupervisorCommand::SetEnabled {
            app: app.clone(),
            enabled,
        });
    }

    pub fn install_async(&self, app: &AppHandle, cs2_path: Option<String>) {
        let _ = self.sender.send(GsiSupervisorCommand::InstallAsync {
            app: app.clone(),
            cs2_path,
        });
    }

    pub fn install_or_repair(
        &self,
        app: &AppHandle,
        cs2_path: Option<String>,
    ) -> Result<GsiStatus, String> {
        let (reply, result) = mpsc::sync_channel(1);
        self.sender
            .send(GsiSupervisorCommand::Install {
                app: app.clone(),
                cs2_path,
                reply,
            })
            .map_err(|_| "GSI supervisor is unavailable".to_string())?;
        result
            .recv()
            .map_err(|_| "GSI supervisor stopped before installation completed".to_string())?
    }

    pub fn remove_config(&self, app: &AppHandle) -> Result<GsiStatus, String> {
        let (reply, result) = mpsc::sync_channel(1);
        self.sender
            .send(GsiSupervisorCommand::Remove {
                app: app.clone(),
                reply,
            })
            .map_err(|_| "GSI supervisor is unavailable".to_string())?;
        result
            .recv()
            .map_err(|_| "GSI supervisor stopped before removal completed".to_string())?
    }

    pub fn shutdown(&self) {
        let (reply, result) = mpsc::sync_channel(1);
        if self
            .sender
            .send(GsiSupervisorCommand::Shutdown { reply })
            .is_ok()
        {
            let _ = result.recv_timeout(Duration::from_secs(2));
        }
        if let Ok(mut worker) = self.worker.lock() {
            if let Some(worker) = worker.take() {
                let _ = join_with_timeout(worker, Duration::from_millis(400));
            }
        }
    }
}

fn run_gsi_supervisor(
    mut service: GsiService,
    receiver: crossbeam_channel::Receiver<GsiSupervisorCommand>,
) {
    while let Ok(command) = receiver.recv() {
        match command {
            GsiSupervisorCommand::SetEnabled { app, enabled } => {
                let _ = service.set_enabled(&app, enabled);
                if enabled && !service.status().configured {
                    let _ = service.install_or_repair(&app, None);
                }
            }
            GsiSupervisorCommand::Install {
                app,
                cs2_path,
                reply,
            } => {
                let _ = reply.send(service.install_or_repair(&app, cs2_path.as_deref()));
            }
            GsiSupervisorCommand::InstallAsync { app, cs2_path } => {
                let _ = service.install_or_repair(&app, cs2_path.as_deref());
            }
            GsiSupervisorCommand::Remove { app, reply } => {
                let _ = reply.send(service.remove_config(&app));
            }
            GsiSupervisorCommand::Shutdown { reply } => {
                service.shutdown();
                let _ = reply.send(());
                break;
            }
        }
    }
}

impl Default for GsiService {
    fn default() -> Self {
        Self {
            shared: Arc::new(Mutex::new(SharedState::default())),
            filter_enabled: Arc::new(AtomicBool::new(false)),
            server: None,
        }
    }
}

impl GsiService {
    pub fn set_enabled(&mut self, app: &AppHandle, enabled: bool) -> Result<(), String> {
        self.filter_enabled.store(enabled, Ordering::Release);
        if enabled {
            self.enable_existing(app)
        } else {
            self.stop_server();
            let remove_result = self.remove_owned_config();
            if let Ok(mut shared) = self.shared.lock() {
                *shared = SharedState::default();
            }
            emit_status(app, &self.shared);
            remove_result
        }
    }

    pub fn install_or_repair(
        &mut self,
        app: &AppHandle,
        cs2_path: Option<&str>,
    ) -> Result<GsiStatus, String> {
        self.filter_enabled.store(true, Ordering::Release);
        let result = self.try_install_or_repair(app, cs2_path);
        if let Err(error) = &result {
            if let Ok(mut shared) = self.shared.lock() {
                shared.enabled = true;
                shared.configured = shared
                    .config_path
                    .as_ref()
                    .is_some_and(|path| path.exists());
                shared.error = Some(error.clone());
                shared.last_received = None;
                shared.context = None;
            }
            emit_status(app, &self.shared);
        }
        result
    }

    fn try_install_or_repair(
        &mut self,
        app: &AppHandle,
        cs2_path: Option<&str>,
    ) -> Result<GsiStatus, String> {
        let install_root = match cs2_path {
            Some(path) => normalize_cs2_root(Path::new(path))
                .ok_or_else(|| "所选目录不是有效的 CS2 安装目录".to_string())?,
            None => {
                discover_cs2_root().ok_or_else(|| "未找到 CS2 安装目录，请手动选择".to_string())?
            }
        };
        let cfg_dir = install_root.join("game").join("csgo").join("cfg");
        let config_path = cfg_dir.join(CONFIG_FILENAME);
        if let Ok(mut shared) = self.shared.lock() {
            shared.enabled = true;
            shared.config_path = Some(config_path.clone());
        }
        fs::create_dir_all(&cfg_dir).map_err(|e| format!("创建 CS2 GSI 配置目录失败: {e}"))?;

        self.stop_server();
        let (listener, port) = bind_first_available()?;
        let mut metadata = load_gsi_metadata().unwrap_or_else(|_| GsiMetadata {
            port,
            token: Uuid::new_v4().to_string(),
            config_path: None,
        });
        metadata.port = port;
        if metadata.token.trim().is_empty() {
            metadata.token = Uuid::new_v4().to_string();
        }
        write_gsi_config(&config_path, port, &metadata.token)?;
        metadata.config_path = Some(config_path.clone());
        save_gsi_metadata(&metadata)?;

        {
            let mut shared = self
                .shared
                .lock()
                .map_err(|_| "GSI 状态锁异常".to_string())?;
            shared.enabled = true;
            shared.configured = true;
            shared.restart_required = true;
            shared.port_conflict = false;
            shared.config_path = Some(config_path);
            shared.error = None;
            shared.last_received = None;
            shared.context = None;
        }
        self.server = Some(start_server(
            listener,
            metadata.token,
            Arc::clone(&self.shared),
            app.clone(),
        )?);
        emit_status(app, &self.shared);
        Ok(self.status())
    }

    pub fn remove_config(&mut self, app: &AppHandle) -> Result<GsiStatus, String> {
        self.remove_owned_config()?;
        if let Ok(mut shared) = self.shared.lock() {
            shared.configured = false;
            shared.restart_required = false;
        }
        emit_status(app, &self.shared);
        Ok(self.status())
    }

    pub fn shutdown(&mut self) {
        self.stop_server();
    }

    pub fn status(&self) -> GsiStatus {
        self.shared
            .lock()
            .map(|shared| status_from_shared(&shared))
            .unwrap_or_else(|_| GsiStatus {
                enabled: true,
                connection_state: GsiConnectionState::Error,
                message: Some("GSI 状态不可用".to_string()),
                ..Default::default()
            })
    }

    pub fn input_reader(&self) -> GsiInputReader {
        GsiInputReader {
            shared: self.shared.clone(),
            filter_enabled: self.filter_enabled.clone(),
        }
    }

    fn enable_existing(&mut self, app: &AppHandle) -> Result<(), String> {
        self.stop_server();
        let metadata = match load_gsi_metadata() {
            Ok(metadata) => metadata,
            Err(_) => {
                let mut shared = self
                    .shared
                    .lock()
                    .map_err(|_| "GSI 状态锁异常".to_string())?;
                shared.enabled = true;
                shared.configured = false;
                shared.error = None;
                drop(shared);
                emit_status(app, &self.shared);
                return Ok(());
            }
        };
        let configured = metadata
            .config_path
            .as_ref()
            .is_some_and(|path| path.exists());
        let config_path = metadata.config_path.clone();
        match TcpListener::bind(("127.0.0.1", metadata.port)) {
            Ok(listener) => {
                {
                    let mut shared = self
                        .shared
                        .lock()
                        .map_err(|_| "GSI 状态锁异常".to_string())?;
                    shared.enabled = true;
                    shared.configured = configured;
                    shared.port_conflict = false;
                    shared.config_path = config_path.clone();
                    shared.error = None;
                }
                self.server = Some(start_server(
                    listener,
                    metadata.token,
                    Arc::clone(&self.shared),
                    app.clone(),
                )?);
            }
            Err(error) => {
                let mut shared = self
                    .shared
                    .lock()
                    .map_err(|_| "GSI 状态锁异常".to_string())?;
                shared.enabled = true;
                shared.configured = configured;
                shared.port_conflict = true;
                shared.config_path = config_path;
                shared.error = Some(format!("GSI 端口 {} 被占用: {error}", metadata.port));
            }
        }
        emit_status(app, &self.shared);
        Ok(())
    }

    fn stop_server(&mut self) {
        if let Some(mut server) = self.server.take() {
            server.stop();
        }
    }

    fn remove_owned_config(&self) -> Result<(), String> {
        let Ok(metadata) = load_gsi_metadata() else {
            return Ok(());
        };
        let Some(path) = metadata.config_path else {
            return Ok(());
        };
        if path.file_name().and_then(|name| name.to_str()) != Some(CONFIG_FILENAME) {
            return Err("拒绝删除非本软件 GSI 配置".to_string());
        }
        if path.exists() {
            fs::remove_file(&path).map_err(|e| format!("移除 GSI 配置失败: {e}"))?;
        }
        Ok(())
    }
}

fn cached_cs2_foreground(shared: &mut SharedState) -> Option<bool> {
    if let Some((checked_at, result)) = shared.foreground_cache {
        if checked_at.elapsed() < FOREGROUND_CHECK_INTERVAL {
            return result;
        }
    }
    let result = is_cs2_foreground();
    shared.foreground_cache = Some((Instant::now(), result));
    result
}

fn decision_from_shared(
    shared: &SharedState,
    shooting: bool,
    foreground: Option<bool>,
) -> GsiDecision {
    // Disabling invalid-data filtering is an explicit opt-in to input-only capture outside CS2.
    if !shared.enabled {
        return GsiDecision::basic();
    }

    // Foreground process detection remains available when GSI has not connected yet or
    // has gone stale. It prevents desktop input from becoming training data while still
    // allowing the normal basic-mode fallback when CS2 itself is in the foreground.
    if foreground != Some(true) {
        return GsiDecision {
            mode: if is_fresh(shared.last_received) && shared.context.is_some() {
                SampleContextMode::Enhanced
            } else {
                SampleContextMode::Basic
            },
            allowed: false,
            reason: Some(GsiIgnoreReason::NotForeground),
            weapon_name: shared
                .context
                .as_ref()
                .and_then(|context| context.weapon.as_ref())
                .and_then(|weapon| weapon.name.clone()),
            shot_confirmed: false,
        };
    }

    // CS2 cannot send GSI data until it reloads the newly written CFG. Keep the
    // input-based recorder usable during that restart window.
    if shared.restart_required && !is_fresh(shared.last_received) {
        return GsiDecision::basic();
    }

    if !is_fresh(shared.last_received) {
        // Missing or stale GSI must not disable the input-only training mode.
        return GsiDecision::basic();
    }
    let Some(context) = shared.context.as_ref() else {
        return GsiDecision::basic();
    };

    let weapon_name = context
        .weapon
        .as_ref()
        .and_then(|weapon| weapon.name.clone());
    let reject = |reason| GsiDecision {
        mode: SampleContextMode::Enhanced,
        allowed: false,
        reason: Some(reason),
        weapon_name: weapon_name.clone(),
        shot_confirmed: false,
    };

    if is_dead_or_spectating(context) {
        return reject(GsiIgnoreReason::DeadOrSpectating);
    }
    if is_invalid_context(context) {
        return reject(GsiIgnoreReason::InvalidContext);
    }
    let shot_confirmed = shooting
        && shared
            .last_ammo_drop
            .as_ref()
            .is_some_and(|(when, name, claimed)| {
                !*claimed
                    && when.elapsed() <= AMMO_CONFIRM_WINDOW
                    && weapon_name.as_deref().is_some_and(|weapon| weapon == name)
            });
    if shooting {
        if context.weapon.as_ref().is_some_and(is_non_firearm) {
            return reject(GsiIgnoreReason::NonFirearm);
        }
        if context.weapon.as_ref().and_then(|weapon| weapon.ammo_clip) == Some(0) && !shot_confirmed
        {
            return reject(GsiIgnoreReason::EmptyMagazine);
        }
    }
    GsiDecision {
        mode: SampleContextMode::Enhanced,
        allowed: true,
        reason: None,
        weapon_name,
        shot_confirmed,
    }
}

fn start_server(
    listener: TcpListener,
    token: String,
    shared: Arc<Mutex<SharedState>>,
    app: AppHandle,
) -> Result<GsiServer, String> {
    listener
        .set_nonblocking(true)
        .map_err(|e| format!("配置 GSI 监听失败: {e}"))?;
    let listener = Arc::new(Mutex::new(Some(listener)));
    let listener_for_thread = Arc::clone(&listener);
    let stop = Arc::new(AtomicBool::new(false));
    let stop_for_thread = Arc::clone(&stop);
    let handle = thread::Builder::new()
        .name("counter-strafing-gsi".to_string())
        .spawn(move || {
            let mut last_state = GsiConnectionState::WaitingForGame;
            while !stop_for_thread.load(Ordering::SeqCst) {
                let accepted = listener_for_thread
                    .lock()
                    .ok()
                    .and_then(|guard| guard.as_ref().map(TcpListener::accept));
                match accepted {
                    Some(Ok((mut stream, _))) => {
                        let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                        let response = match read_request_body(&mut stream) {
                            Ok(body) => match parse_payload(&body, &token) {
                                Ok(context) => {
                                    update_context(&shared, context);
                                    "HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                                }
                                Err(_) => "HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                            },
                            Err(_) => "HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                        };
                        let _ = stream.write_all(response.as_bytes());
                    }
                    Some(Err(error)) if error.kind() == ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(20));
                    }
                    Some(Err(_)) => thread::sleep(Duration::from_millis(50)),
                    None => break,
                }

                let state = shared
                    .lock()
                    .map(|guard| status_from_shared(&guard).connection_state)
                    .unwrap_or(GsiConnectionState::Error);
                if state != last_state {
                    last_state = state;
                    emit_status(&app, &shared);
                }
            }
        })
        .map_err(|e| format!("启动 GSI 监听线程失败: {e}"))?;
    Ok(GsiServer {
        stop,
        listener,
        handle: Some(handle),
    })
}

fn read_request_body(stream: &mut TcpStream) -> Result<Vec<u8>, String> {
    let mut buffer = Vec::with_capacity(4096);
    let mut chunk = [0u8; 4096];
    let header_end = loop {
        let read = stream.read(&mut chunk).map_err(|e| e.to_string())?;
        if read == 0 {
            return Err("请求不完整".to_string());
        }
        buffer.extend_from_slice(&chunk[..read]);
        if buffer.len() > MAX_BODY_SIZE + 8192 {
            return Err("请求过大".to_string());
        }
        if let Some(index) = find_bytes(&buffer, b"\r\n\r\n") {
            break index + 4;
        }
    };
    let headers = String::from_utf8_lossy(&buffer[..header_end]);
    let first = headers.lines().next().unwrap_or_default();
    if !first.starts_with(&format!("POST {ENDPOINT_PATH} ")) {
        return Err("无效请求路径".to_string());
    }
    let content_length = headers
        .lines()
        .find_map(|line| {
            let (name, value) = line.split_once(':')?;
            name.eq_ignore_ascii_case("content-length")
                .then(|| value.trim().parse::<usize>().ok())
                .flatten()
        })
        .ok_or_else(|| "缺少 Content-Length".to_string())?;
    if content_length > MAX_BODY_SIZE {
        return Err("请求体过大".to_string());
    }
    while buffer.len() < header_end + content_length {
        let read = stream.read(&mut chunk).map_err(|e| e.to_string())?;
        if read == 0 {
            return Err("请求体不完整".to_string());
        }
        buffer.extend_from_slice(&chunk[..read]);
    }
    Ok(buffer[header_end..header_end + content_length].to_vec())
}

fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

fn parse_payload(body: &[u8], token: &str) -> Result<GameContext, String> {
    let value: Value = serde_json::from_slice(body).map_err(|e| e.to_string())?;
    if value.pointer("/auth/token").and_then(Value::as_str) != Some(token) {
        return Err("GSI 鉴权失败".to_string());
    }
    let weapon = value
        .pointer("/player/weapons")
        .and_then(Value::as_object)
        .and_then(|weapons| {
            weapons.values().find_map(|weapon| {
                (weapon.get("state").and_then(Value::as_str) == Some("active")).then(|| {
                    ActiveWeapon {
                        name: weapon
                            .get("name")
                            .and_then(Value::as_str)
                            .map(str::to_string),
                        kind: weapon
                            .get("type")
                            .and_then(Value::as_str)
                            .map(str::to_string),
                        ammo_clip: weapon.get("ammo_clip").and_then(Value::as_i64),
                    }
                })
            })
        });
    Ok(GameContext {
        provider_steam_id: json_string(&value, "/provider/steamid"),
        player_steam_id: json_string(&value, "/player/steamid"),
        activity: json_string(&value, "/player/activity"),
        health: value
            .pointer("/player/state/health")
            .and_then(Value::as_i64),
        map_phase: json_string(&value, "/map/phase"),
        round_phase: json_string(&value, "/round/phase"),
        countdown_phase: json_string(&value, "/phase_countdowns/phase"),
        weapon,
    })
}

fn json_string(value: &Value, pointer: &str) -> Option<String> {
    value
        .pointer(pointer)
        .and_then(Value::as_str)
        .map(str::to_string)
}

fn update_context(shared: &Arc<Mutex<SharedState>>, context: GameContext) {
    let Ok(mut shared) = shared.lock() else {
        return;
    };
    let now_qpc = win_input::qpc_secs();
    let interval_start = shared.last_gsi_qpc.unwrap_or(now_qpc);
    if let (Some(previous), Some(current)) = (
        shared.context.as_ref().and_then(|ctx| ctx.weapon.as_ref()),
        context.weapon.as_ref(),
    ) {
        if previous.name == current.name
            && previous
                .ammo_clip
                .zip(current.ammo_clip)
                .is_some_and(|(old, new)| new < old)
        {
            if let Some(name) = current.name.clone() {
                let previous_ammo = previous.ammo_clip.unwrap_or(0);
                let ammo = current.ammo_clip.unwrap_or(0);
                shared.ammo_drop_seq = shared.ammo_drop_seq.saturating_add(1);
                let seq = shared.ammo_drop_seq;
                shared.pending_ammo_drops.push(AmmoDropObservation {
                    seq,
                    weapon_name: name.clone(),
                    previous_ammo,
                    ammo,
                    interval_start_secs: interval_start,
                    interval_end_secs: now_qpc,
                });
                shared.last_ammo_drop = Some((Instant::now(), name, false));
            }
        }
    }
    shared.last_gsi_qpc = Some(now_qpc);
    shared.context = Some(context);
    shared.last_received = Some(Instant::now());
    shared.restart_required = false;
    shared.error = None;
}

fn status_from_shared(shared: &SharedState) -> GsiStatus {
    let age = shared.last_received.map(|time| time.elapsed());
    let connection_state = if !shared.enabled {
        GsiConnectionState::Disabled
    } else if shared.port_conflict {
        GsiConnectionState::PortConflict
    } else if shared.error.is_some() {
        GsiConnectionState::Error
    } else if !shared.configured {
        GsiConnectionState::NotConfigured
    } else if age.is_none() {
        GsiConnectionState::WaitingForGame
    } else if age.is_some_and(|age| age > STALE_AFTER) {
        GsiConnectionState::Stale
    } else {
        GsiConnectionState::Connected
    };
    GsiStatus {
        enabled: shared.enabled,
        configured: shared.configured,
        connection_state,
        restart_required: shared.restart_required,
        config_path: shared
            .config_path
            .as_ref()
            .map(|path| path.to_string_lossy().into_owned()),
        last_update_age_ms: age.map(|age| age.as_millis().min(u64::MAX as u128) as u64),
        active_weapon: shared
            .context
            .as_ref()
            .and_then(|context| context.weapon.as_ref())
            .and_then(|weapon| weapon.name.clone()),
        ignored: shared.ignored.clone(),
        message: shared.error.clone(),
    }
}

fn emit_status(app: &AppHandle, shared: &Arc<Mutex<SharedState>>) {
    let status = shared.lock().ok().map(|shared| status_from_shared(&shared));
    if let Some(status) = status {
        let _ = app.emit("counter-strafing-gsi-status", status);
    }
}

fn is_fresh(last_received: Option<Instant>) -> bool {
    last_received.is_some_and(|time| time.elapsed() <= STALE_AFTER)
}

fn is_dead_or_spectating(context: &GameContext) -> bool {
    if context.health.is_some_and(|health| health <= 0) {
        return true;
    }
    matches!(
        (&context.provider_steam_id, &context.player_steam_id),
        (Some(provider), Some(player)) if provider != player
    )
}

fn is_invalid_context(context: &GameContext) -> bool {
    if context.activity.as_deref() != Some("playing") {
        return true;
    }
    context
        .round_phase
        .as_deref()
        .is_some_and(|value| matches!(value, "freezetime" | "over"))
        || context
            .map_phase
            .as_deref()
            .is_some_and(|value| matches!(value, "intermission" | "gameover"))
        || context.countdown_phase.as_deref().is_some_and(|value| {
            matches!(
                value,
                "freezetime" | "paused" | "timeout" | "timeout_t" | "timeout_ct" | "over"
            )
        })
}

fn is_non_firearm(weapon: &ActiveWeapon) -> bool {
    let name = weapon
        .name
        .as_deref()
        .unwrap_or_default()
        .to_ascii_lowercase();
    let kind = weapon
        .kind
        .as_deref()
        .unwrap_or_default()
        .to_ascii_lowercase();
    kind.contains("knife")
        || kind.contains("grenade")
        || matches!(kind.as_str(), "c4" | "equipment" | "stackableitem")
        || name.contains("knife")
        || matches!(
            name.as_str(),
            "weapon_c4"
                | "weapon_flashbang"
                | "weapon_hegrenade"
                | "weapon_smokegrenade"
                | "weapon_molotov"
                | "weapon_incgrenade"
                | "weapon_decoy"
                | "weapon_healthshot"
                | "weapon_bumpmine"
        )
}

fn bind_first_available() -> Result<(TcpListener, u16), String> {
    for port in PORT_START..=PORT_END {
        if let Ok(listener) = TcpListener::bind(("127.0.0.1", port)) {
            return Ok((listener, port));
        }
    }
    Err(format!("GSI 端口 {PORT_START}-{PORT_END} 均被占用"))
}

fn write_gsi_config(path: &Path, port: u16, token: &str) -> Result<(), String> {
    let content = format!(
        "\"CS Match HUD\"\n{{\n  \"uri\" \"http://127.0.0.1:{port}{ENDPOINT_PATH}\"\n  \"timeout\" \"5.0\"\n  \"buffer\" \"0.0\"\n  \"throttle\" \"0.05\"\n  \"heartbeat\" \"1.0\"\n  \"auth\" {{ \"token\" \"{token}\" }}\n  \"data\"\n  {{\n    \"provider\" \"1\"\n    \"map\" \"1\"\n    \"round\" \"1\"\n    \"player_id\" \"1\"\n    \"player_state\" \"1\"\n    \"player_weapons\" \"1\"\n    \"phase_countdowns\" \"1\"\n  }}\n}}\n"
    );
    fs::write(path, content).map_err(|e| format!("写入 CS2 GSI 配置失败: {e}"))
}

fn normalize_cs2_root(path: &Path) -> Option<PathBuf> {
    let mut candidates = vec![path.to_path_buf()];
    if let Some(root) = path.parent().and_then(Path::parent).and_then(Path::parent) {
        candidates.push(root.to_path_buf());
    }
    candidates
        .into_iter()
        .find(|candidate| candidate.join("game").join("csgo").join("cfg").is_dir())
}

fn discover_cs2_root() -> Option<PathBuf> {
    discover_cs2_root_from(steam_install_roots())
}

fn discover_cs2_root_from(mut steam_roots: Vec<PathBuf>) -> Option<PathBuf> {
    steam_roots.sort();
    steam_roots.dedup();
    let mut libraries = steam_roots.clone();
    for root in &steam_roots {
        let file = root.join("steamapps").join("libraryfolders.vdf");
        let Ok(content) = fs::read_to_string(file) else {
            continue;
        };
        for line in content.lines() {
            let parts: Vec<&str> = line.split('"').collect();
            if parts.len() >= 4 && parts[1].trim() == "path" {
                libraries.push(PathBuf::from(parts[3].replace("\\\\", "\\")));
            }
        }
    }
    libraries.sort();
    libraries.dedup();
    for library in libraries {
        let manifest = library.join("steamapps").join("appmanifest_730.acf");
        let Ok(content) = fs::read_to_string(manifest) else {
            continue;
        };
        let install_dir = content.lines().find_map(|line| {
            let parts: Vec<&str> = line.split('"').collect();
            (parts.len() >= 4 && parts[1].trim() == "installdir").then(|| parts[3])
        })?;
        let root = library.join("steamapps").join("common").join(install_dir);
        if normalize_cs2_root(&root).is_some() {
            return Some(root);
        }
    }
    None
}

#[cfg(windows)]
fn steam_install_roots() -> Vec<PathBuf> {
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    use winreg::RegKey;
    let mut roots = Vec::new();
    for hive in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        if let Ok(key) = RegKey::predef(hive).open_subkey("Software\\Valve\\Steam") {
            for value_name in ["SteamPath", "InstallPath"] {
                if let Ok(path) = key.get_value::<String, _>(value_name) {
                    roots.push(PathBuf::from(path));
                }
            }
        }
    }
    roots.push(PathBuf::from(r"C:\Program Files (x86)\Steam"));
    roots
}

#[cfg(not(windows))]
fn steam_install_roots() -> Vec<PathBuf> {
    Vec::new()
}

#[cfg(windows)]
fn is_cs2_foreground() -> Option<bool> {
    use windows::core::PWSTR;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetWindowTextW, GetWindowThreadProcessId,
    };

    unsafe {
        let window = GetForegroundWindow();
        if window.0.is_null() {
            return None;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(window, Some(&mut pid));
        if pid == 0 {
            return None;
        }
        // GetWindowTextW sends WM_GETTEXT to same-process windows. Doing that from the
        // input thread while a Tauri command is blocked on the UI thread deadlocks the app.
        if pid == std::process::id() {
            return Some(false);
        }

        let process_path = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid)
            .ok()
            .and_then(|process| {
                let mut buffer = [0u16; 32768];
                let mut size = buffer.len() as u32;
                let result = QueryFullProcessImageNameW(
                    process,
                    PROCESS_NAME_WIN32,
                    PWSTR(buffer.as_mut_ptr()),
                    &mut size,
                );
                let _ = CloseHandle(process);
                result
                    .is_ok()
                    .then(|| String::from_utf16_lossy(&buffer[..size as usize]))
            });
        if let Some(process_path) = process_path.as_deref() {
            return Some(is_cs2_window_identity(Some(process_path), ""));
        }

        // Some protected or elevated game processes reject even limited process queries.
        // Cross-process GetWindowTextW reads a title cache and does not need our UI thread.
        let mut title_buffer = [0u16; 256];
        let title_len = GetWindowTextW(window, &mut title_buffer).max(0) as usize;
        let title = String::from_utf16_lossy(&title_buffer[..title_len]);
        if title.trim().is_empty() {
            return None;
        }
        Some(is_cs2_window_identity(None, &title))
    }
}

fn is_cs2_window_identity(process_path: Option<&str>, window_title: &str) -> bool {
    let executable_matches = process_path
        .and_then(|path| Path::new(path).file_name())
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.eq_ignore_ascii_case("cs2.exe"));
    if executable_matches {
        return true;
    }
    let title = window_title.trim();
    title.eq_ignore_ascii_case("Counter-Strike 2")
        || title
            .to_ascii_lowercase()
            .starts_with("counter-strike 2 - ")
}

#[cfg(not(windows))]
fn is_cs2_foreground() -> Option<bool> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn payload(token: &str, weapon_type: &str, weapon_name: &str, ammo: i64) -> Vec<u8> {
        serde_json::to_vec(&serde_json::json!({
            "auth": { "token": token },
            "provider": { "steamid": "1" },
            "player": {
                "steamid": "1",
                "activity": "playing",
                "state": { "health": 100 },
                "weapons": {
                    "weapon_0": {
                        "name": weapon_name,
                        "type": weapon_type,
                        "state": "active",
                        "ammo_clip": ammo
                    }
                }
            },
            "round": { "phase": "live" }
        }))
        .unwrap()
    }

    #[test]
    fn recognizes_cs2_foreground_by_executable_or_window_title() {
        assert!(is_cs2_window_identity(
            Some(
                r"C:\Program Files\Steam\steamapps\common\Counter-Strike Global Offensive\game\bin\win64\cs2.exe"
            ),
            ""
        ));
        assert!(is_cs2_window_identity(None, "Counter-Strike 2"));
        assert!(is_cs2_window_identity(
            None,
            "Counter-Strike 2 - Direct3D 11"
        ));
        assert!(!is_cs2_window_identity(None, "CS Match HUD"));
        assert!(!is_cs2_window_identity(
            Some(r"E:\Code\csgo\cs-match-hud\src-tauri\target\debug\cs-match-hud.exe"),
            "CS Match HUD"
        ));
    }

    fn shared_with(context: GameContext) -> SharedState {
        SharedState {
            enabled: true,
            configured: true,
            last_received: Some(Instant::now()),
            context: Some(context),
            ..Default::default()
        }
    }

    #[test]
    fn parses_active_weapon_and_auth() {
        let context =
            parse_payload(&payload("secret", "Rifle", "weapon_ak47", 29), "secret").unwrap();
        let weapon = context.weapon.unwrap();
        assert_eq!(weapon.name.as_deref(), Some("weapon_ak47"));
        assert_eq!(weapon.ammo_clip, Some(29));
    }

    #[test]
    fn rejects_wrong_auth() {
        assert!(parse_payload(&payload("wrong", "Rifle", "weapon_ak47", 29), "secret").is_err());
    }

    #[test]
    fn accepts_missing_and_unknown_fields() {
        let missing = serde_json::to_vec(&serde_json::json!({ "auth": { "token": "x" } })).unwrap();
        let context = parse_payload(&missing, "x").unwrap();
        assert!(context.weapon.is_none());

        let context =
            parse_payload(&payload("x", "FutureWeapon", "weapon_future", 7), "x").unwrap();
        let decision = decision_from_shared(&shared_with(context), true, Some(true));
        assert!(decision.allowed);
        assert_eq!(decision.mode, SampleContextMode::Enhanced);
    }

    #[test]
    fn classifies_non_firearms() {
        for (name, kind) in [
            ("weapon_knife", "Knife"),
            ("weapon_flashbang", "Grenade"),
            ("weapon_c4", "C4"),
        ] {
            assert!(is_non_firearm(&ActiveWeapon {
                name: Some(name.to_string()),
                kind: Some(kind.to_string()),
                ammo_clip: None,
            }));
        }
        assert!(!is_non_firearm(&ActiveWeapon {
            name: Some("weapon_awp".to_string()),
            kind: Some("SniperRifle".to_string()),
            ammo_clip: Some(10),
        }));
    }

    #[test]
    fn warmup_is_allowed_but_freezetime_is_not() {
        let mut context = parse_payload(&payload("x", "Rifle", "weapon_ak47", 30), "x").unwrap();
        context.map_phase = Some("warmup".to_string());
        assert!(!is_invalid_context(&context));
        context.round_phase = Some("freezetime".to_string());
        assert!(is_invalid_context(&context));
        context.round_phase = Some("live".to_string());
        context.activity = Some("menu".to_string());
        assert!(is_invalid_context(&context));
        context.activity = Some("playing".to_string());
        context.countdown_phase = Some("timeout_ct".to_string());
        assert!(is_invalid_context(&context));
    }

    #[test]
    fn filters_non_firearm_dead_spectator_and_invalid_phase() {
        let knife = parse_payload(&payload("x", "Knife", "weapon_knife", 0), "x").unwrap();
        assert_eq!(
            decision_from_shared(&shared_with(knife), true, Some(true)).reason,
            Some(GsiIgnoreReason::NonFirearm)
        );

        let mut dead = parse_payload(&payload("x", "Rifle", "weapon_ak47", 30), "x").unwrap();
        dead.health = Some(0);
        assert_eq!(
            decision_from_shared(&shared_with(dead), true, Some(true)).reason,
            Some(GsiIgnoreReason::DeadOrSpectating)
        );

        let mut spectating = parse_payload(&payload("x", "Rifle", "weapon_ak47", 30), "x").unwrap();
        spectating.player_steam_id = Some("2".to_string());
        assert_eq!(
            decision_from_shared(&shared_with(spectating), true, Some(true)).reason,
            Some(GsiIgnoreReason::DeadOrSpectating)
        );

        let mut frozen = parse_payload(&payload("x", "Rifle", "weapon_ak47", 30), "x").unwrap();
        frozen.round_phase = Some("freezetime".to_string());
        assert_eq!(
            decision_from_shared(&shared_with(frozen), true, Some(true)).reason,
            Some(GsiIgnoreReason::InvalidContext)
        );
    }

    #[test]
    fn empty_magazine_is_filtered_but_confirmed_last_shot_is_kept() {
        let context = parse_payload(&payload("x", "Rifle", "weapon_ak47", 0), "x").unwrap();
        let mut shared = shared_with(context);
        assert_eq!(
            decision_from_shared(&shared, true, Some(true)).reason,
            Some(GsiIgnoreReason::EmptyMagazine)
        );

        shared.last_ammo_drop = Some((Instant::now(), "weapon_ak47".to_string(), false));
        let decision = decision_from_shared(&shared, true, Some(true));
        assert!(decision.allowed);
        assert!(decision.shot_confirmed);

        if let Some((_, _, claimed)) = shared.last_ammo_drop.as_mut() {
            *claimed = true;
        }
        assert_eq!(
            decision_from_shared(&shared, true, Some(true)).reason,
            Some(GsiIgnoreReason::EmptyMagazine)
        );
    }

    #[test]
    fn stale_valid_state_falls_back_without_weapon_filtering() {
        let context = parse_payload(&payload("x", "Knife", "weapon_knife", 0), "x").unwrap();
        let mut shared = shared_with(context);
        shared.last_received = Instant::now().checked_sub(Duration::from_secs(4));
        let decision = decision_from_shared(&shared, true, Some(true));
        assert!(decision.allowed);
        assert_eq!(decision.mode, SampleContextMode::Basic);
    }

    #[test]
    fn configured_listener_without_payload_uses_input_only_fallback() {
        let shared = SharedState {
            enabled: true,
            configured: true,
            ..Default::default()
        };
        let decision = decision_from_shared(&shared, true, Some(true));
        assert!(decision.allowed);
        assert_eq!(decision.mode, SampleContextMode::Basic);
        assert_eq!(decision.reason, None);
    }

    #[test]
    fn pending_cs2_restart_uses_basic_fallback() {
        let shared = SharedState {
            enabled: true,
            configured: true,
            restart_required: true,
            ..Default::default()
        };
        let decision = decision_from_shared(&shared, true, Some(true));
        assert!(decision.allowed);
        assert_eq!(decision.mode, SampleContextMode::Basic);
    }

    #[test]
    fn stale_or_missing_state_still_filters_when_cs2_is_not_foreground() {
        let context = parse_payload(&payload("x", "Rifle", "weapon_ak47", 30), "x").unwrap();
        let mut stale = shared_with(context);
        stale.last_received = Instant::now().checked_sub(Duration::from_secs(4));

        for shared in [
            stale,
            SharedState {
                enabled: true,
                ..Default::default()
            },
        ] {
            let decision = decision_from_shared(&shared, true, Some(false));
            assert!(!decision.allowed);
            assert_eq!(decision.mode, SampleContextMode::Basic);
            assert_eq!(decision.reason, Some(GsiIgnoreReason::NotForeground));
        }
    }

    #[test]
    fn disabled_filter_accepts_non_cs2_foreground_as_input_only() {
        let shared = SharedState {
            enabled: false,
            configured: true,
            ..Default::default()
        };
        let decision = decision_from_shared(&shared, true, Some(false));
        assert!(decision.allowed);
        assert_eq!(decision.mode, SampleContextMode::Basic);
        assert_eq!(decision.reason, None);
    }

    #[test]
    fn disabling_filter_never_waits_for_the_gsi_state_lock() {
        let reader = GsiInputReader::default();
        reader.set_filter_enabled(true);
        let _guard = reader.shared.lock().unwrap();
        reader.set_filter_enabled(false);
        let context = reader.input_analysis_context();
        assert!(context.allowed);
        assert!(context.recoil_allowed);
        assert!(context.input_only);
    }

    #[test]
    fn failed_setup_exposes_target_path_and_uses_basic_fallback() {
        let config_path = PathBuf::from(
            r"D:\Steam\steamapps\common\Counter-Strike Global Offensive\game\csgo\cfg",
        )
        .join(CONFIG_FILENAME);
        let shared = SharedState {
            enabled: true,
            config_path: Some(config_path.clone()),
            error: Some("写入配置失败".to_string()),
            ..Default::default()
        };

        let status = status_from_shared(&shared);
        assert_eq!(status.connection_state, GsiConnectionState::Error);
        assert_eq!(
            status.config_path.as_deref(),
            Some(config_path.to_string_lossy().as_ref())
        );
        let decision = decision_from_shared(&shared, true, Some(true));
        assert!(decision.allowed);
        assert_eq!(decision.mode, SampleContextMode::Basic);
    }

    #[test]
    fn fresh_payload_restores_filtering_after_stale_fallback() {
        let context = parse_payload(&payload("x", "Knife", "weapon_knife", 0), "x").unwrap();
        let shared = Arc::new(Mutex::new(shared_with(context.clone())));
        shared.lock().unwrap().last_received = Instant::now().checked_sub(Duration::from_secs(4));
        assert_eq!(
            decision_from_shared(&shared.lock().unwrap(), true, Some(true)).mode,
            SampleContextMode::Basic
        );

        update_context(&shared, context);
        let decision = decision_from_shared(&shared.lock().unwrap(), true, Some(true));
        assert_eq!(decision.mode, SampleContextMode::Enhanced);
        assert_eq!(decision.reason, Some(GsiIgnoreReason::NonFirearm));
    }

    #[test]
    fn rejects_oversized_http_body_before_reading_payload() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let address = listener.local_addr().unwrap();
        let mut client = TcpStream::connect(address).unwrap();
        let (mut server, _) = listener.accept().unwrap();
        let request = format!(
            "POST {ENDPOINT_PATH} HTTP/1.1\r\nContent-Length: {}\r\n\r\n",
            MAX_BODY_SIZE + 1
        );
        client.write_all(request.as_bytes()).unwrap();
        assert!(read_request_body(&mut server).is_err());
    }

    #[test]
    fn reports_when_all_reserved_ports_are_occupied() {
        let listeners: Vec<_> = (PORT_START..=PORT_END)
            .filter_map(|port| TcpListener::bind(("127.0.0.1", port)).ok())
            .collect();
        assert!(bind_first_available().is_err());
        drop(listeners);
    }

    #[test]
    fn generated_config_has_only_required_subscriptions() {
        let path = std::env::temp_dir().join(format!("gsi-config-{}.cfg", Uuid::new_v4()));
        write_gsi_config(&path, PORT_START, "secret").unwrap();
        write_gsi_config(&path, PORT_START, "secret").unwrap();
        let content = fs::read_to_string(&path).unwrap();
        for key in [
            "provider",
            "map",
            "round",
            "player_id",
            "player_state",
            "player_weapons",
            "phase_countdowns",
        ] {
            assert!(content.contains(&format!("\"{key}\" \"1\"")));
        }
        assert!(content.contains("\"buffer\" \"0.0\""));
        assert!(content.contains("\"throttle\" \"0.05\""));
        assert!(content.contains("\"heartbeat\" \"1.0\""));
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn discovers_cs2_in_a_secondary_steam_library() {
        let temp = std::env::temp_dir().join(format!("gsi-steam-{}", Uuid::new_v4()));
        let steam_root = temp.join("steam");
        let library = temp.join("library");
        let cs2_root = library
            .join("steamapps")
            .join("common")
            .join("Counter-Strike Global Offensive");
        fs::create_dir_all(steam_root.join("steamapps")).unwrap();
        fs::create_dir_all(cs2_root.join("game").join("csgo").join("cfg")).unwrap();
        let vdf_path = library.to_string_lossy().replace('\\', "\\\\");
        fs::write(
            steam_root.join("steamapps").join("libraryfolders.vdf"),
            format!("\"libraryfolders\"\n{{\n  \"1\"\n  {{\n    \"path\" \"{vdf_path}\"\n  }}\n}}"),
        )
        .unwrap();
        fs::create_dir_all(library.join("steamapps")).unwrap();
        fs::write(
            library.join("steamapps").join("appmanifest_730.acf"),
            "\"AppState\"\n{\n  \"installdir\" \"Counter-Strike Global Offensive\"\n}",
        )
        .unwrap();

        assert_eq!(discover_cs2_root_from(vec![steam_root]), Some(cs2_root));
        fs::remove_dir_all(temp).unwrap();
    }

    #[test]
    fn normalizes_a_manually_selected_cfg_directory() {
        let temp = std::env::temp_dir().join(format!("gsi-manual-{}", Uuid::new_v4()));
        let cfg = temp.join("game").join("csgo").join("cfg");
        fs::create_dir_all(&cfg).unwrap();
        assert_eq!(normalize_cs2_root(&cfg), Some(temp.clone()));
        fs::remove_dir_all(temp).unwrap();
    }

    #[test]
    fn ammo_drop_records_qpc_interval_and_can_be_drained() {
        let reader = GsiInputReader::default();
        update_context(
            &reader.shared,
            GameContext {
                weapon: Some(ActiveWeapon {
                    name: Some("weapon_ak47".into()),
                    ammo_clip: Some(30),
                    ..Default::default()
                }),
                ..Default::default()
            },
        );
        update_context(
            &reader.shared,
            GameContext {
                weapon: Some(ActiveWeapon {
                    name: Some("weapon_ak47".into()),
                    ammo_clip: Some(29),
                    ..Default::default()
                }),
                ..Default::default()
            },
        );
        let drops = reader.drain_ammo_drops();
        assert_eq!(drops.len(), 1);
        assert_eq!(drops[0].seq, 1);
        assert_eq!(drops[0].weapon_name, "weapon_ak47");
        assert_eq!(drops[0].previous_ammo, 30);
        assert_eq!(drops[0].ammo, 29);
        assert!(drops[0].interval_end_secs >= drops[0].interval_start_secs);
        assert!(reader.drain_ammo_drops().is_empty());

        update_context(
            &reader.shared,
            GameContext {
                weapon: Some(ActiveWeapon {
                    name: Some("weapon_m4a1".into()),
                    ammo_clip: Some(30),
                    ..Default::default()
                }),
                ..Default::default()
            },
        );
        assert!(reader.drain_ammo_drops().is_empty());
    }

    #[test]
    fn reload_and_weapon_switch_do_not_record_ammo_drops() {
        let reader = GsiInputReader::default();
        update_context(
            &reader.shared,
            GameContext {
                weapon: Some(ActiveWeapon {
                    name: Some("weapon_ak47".into()),
                    ammo_clip: Some(1),
                    ..Default::default()
                }),
                ..Default::default()
            },
        );
        update_context(
            &reader.shared,
            GameContext {
                weapon: Some(ActiveWeapon {
                    name: Some("weapon_ak47".into()),
                    ammo_clip: Some(30),
                    ..Default::default()
                }),
                ..Default::default()
            },
        );
        assert!(reader.drain_ammo_drops().is_empty());

        update_context(
            &reader.shared,
            GameContext {
                weapon: Some(ActiveWeapon {
                    name: Some("weapon_m4a1".into()),
                    ammo_clip: Some(20),
                    ..Default::default()
                }),
                ..Default::default()
            },
        );
        assert!(reader.drain_ammo_drops().is_empty());
    }
}
