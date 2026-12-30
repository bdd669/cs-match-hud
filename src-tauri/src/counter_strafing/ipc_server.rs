use crate::counter_strafing::ipc_port_discovery;
use crate::counter_strafing::thread_join::join_with_timeout;
use crate::counter_strafing::types::{
    CounterStrafingAssessmentRecord, GameBarIpcSnapshot, GameBarWidgetLayout, HudLayoutMode,
    HudModulePlacement, MovingCrosshairSnapshot, ShootingErrorRecord, WidgetRuntimeSnapshot,
};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::io::{ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;
use tauri::{AppHandle, Emitter};

const READ_BUF_SIZE: usize = 64 * 1024;
const ACCEPT_POLL: Duration = Duration::from_millis(5);
const SHUTDOWN_IO_TIMEOUT: Duration = Duration::from_millis(200);
const STREAM_WRITE_TIMEOUT: Duration = Duration::from_secs(2);
const STREAM_KEEPALIVE: Duration = Duration::from_millis(1000);
#[cfg(test)]
const STREAM_PING: &[u8] = b"{\"type\":\"ping\"}\n";
const SUPERVISOR_POLL: Duration = Duration::from_millis(50);
const IPC_STOP_JOIN_TIMEOUT: Duration = Duration::from_millis(400);
const IPC_STREAM_QUEUE_LIMIT: usize = 512;
const IPC_RETRY_DELAYS: [Duration; 6] = [
    Duration::from_millis(250),
    Duration::from_millis(500),
    Duration::from_secs(1),
    Duration::from_secs(2),
    Duration::from_secs(4),
    Duration::from_secs(8),
];
const IPC_BACKGROUND_RETRY_DELAY: Duration = Duration::from_secs(10);
pub const CONNECTION_STATUS_EVENT: &str = "gamebar-widget-connection-status";

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WidgetLayoutPatch {
    pub gamebar_assessment_ratio: Option<f64>,
    pub mode: Option<HudLayoutMode>,
    pub canvas_width: Option<f64>,
    pub canvas_height: Option<f64>,
    pub modules: Option<Vec<HudModulePlacement>>,
}

#[derive(Debug, Clone)]
pub enum WidgetIpcCommand {
    Layout(WidgetLayoutPatch),
    Runtime(WidgetRuntimeSnapshot),
}

type WidgetIpcHandler = Arc<dyn Fn(WidgetIpcCommand) -> Result<(), String> + Send + Sync>;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GameBarWidgetConnectionStatus {
    pub state: String,
    pub port: Option<u16>,
    pub retry_attempt: u32,
    pub issue_code: Option<String>,
    pub last_error: Option<String>,
    pub last_connected_at: Option<u64>,
    pub occupied_ports: Vec<u16>,
    pub blocking_processes: Vec<String>,
    pub discovery_warning: Option<String>,
}

impl Default for GameBarWidgetConnectionStatus {
    fn default() -> Self {
        Self {
            state: "stopped".to_string(),
            port: None,
            retry_attempt: 0,
            issue_code: None,
            last_error: None,
            last_connected_at: None,
            occupied_ports: Vec::new(),
            blocking_processes: Vec::new(),
            discovery_warning: None,
        }
    }
}

#[derive(Clone, Default)]
pub struct IpcConnectionTracker {
    inner: Arc<Mutex<GameBarWidgetConnectionStatus>>,
}

impl IpcConnectionTracker {
    pub fn snapshot(&self) -> GameBarWidgetConnectionStatus {
        self.inner
            .lock()
            .map(|value| value.clone())
            .unwrap_or_default()
    }

    fn update(&self, app: &AppHandle, apply: impl FnOnce(&mut GameBarWidgetConnectionStatus)) {
        let next = {
            let Ok(mut status) = self.inner.lock() else {
                return;
            };
            apply(&mut status);
            status.clone()
        };
        let _ = app.emit(CONNECTION_STATUS_EVENT, next);
    }

    fn set_starting(&self, app: &AppHandle) {
        self.update(app, |status| {
            status.state = "starting".to_string();
            status.port = None;
            status.retry_attempt = 0;
            status.issue_code = None;
            status.last_error = None;
            status.last_connected_at = None;
            status.occupied_ports.clear();
            status.blocking_processes.clear();
            status.discovery_warning = None;
        });
    }

    fn set_retrying(&self, app: &AppHandle, attempt: u32, error: &str, failed: bool) {
        let issue_code = if error.starts_with("ipcPortsUnavailable:") {
            "ipcPortsUnavailable"
        } else {
            "ipcServerStartFailed"
        };
        self.update(app, |status| {
            status.state = if failed { "failed" } else { "recovering" }.to_string();
            status.port = None;
            status.retry_attempt = attempt;
            status.issue_code = Some(issue_code.to_string());
            status.last_error = Some(error.to_string());
            status.occupied_ports = if issue_code == "ipcPortsUnavailable" {
                ipc_port_discovery::IPC_PORT_RANGE.collect()
            } else {
                Vec::new()
            };
            status.blocking_processes = if failed && issue_code == "ipcPortsUnavailable" {
                query_port_owners()
            } else {
                Vec::new()
            };
        });
    }

    fn set_listening(&self, app: &AppHandle, port: u16, discovery_warning: Option<String>) {
        self.update(app, |status| {
            status.state = "listening".to_string();
            status.port = Some(port);
            status.retry_attempt = 0;
            status.issue_code = None;
            status.last_error = None;
            status.occupied_ports.clear();
            status.blocking_processes.clear();
            status.discovery_warning = discovery_warning;
        });
    }

    fn set_connected(&self, app: &AppHandle, port: u16) {
        self.update(app, |status| {
            status.state = "connected".to_string();
            status.port = Some(port);
            status.retry_attempt = 0;
            status.issue_code = None;
            status.last_error = None;
            status.occupied_ports.clear();
            status.blocking_processes.clear();
            status.last_connected_at = Some(unix_ms());
        });
    }

    fn set_disconnected(&self, app: &AppHandle, port: u16) {
        self.update(app, |status| {
            if status.state == "connected" && status.port == Some(port) {
                status.state = "listening".to_string();
            }
        });
    }

    fn set_stopped(&self, app: &AppHandle) {
        self.update(app, |status| {
            status.state = "stopped".to_string();
            status.port = None;
            status.retry_attempt = 0;
            status.issue_code = None;
            status.last_error = None;
            status.occupied_ports.clear();
            status.blocking_processes.clear();
            status.discovery_warning = None;
        });
    }
}

fn unix_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
}

#[cfg(windows)]
fn query_port_owners() -> Vec<String> {
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let script = r#"$ports = 39291..39300
Get-NetTCPConnection -State Listen -ErrorAction SilentlyContinue |
  Where-Object { $ports -contains $_.LocalPort } |
  Sort-Object LocalPort, OwningProcess -Unique |
  ForEach-Object {
    $owner = Get-Process -Id $_.OwningProcess -ErrorAction SilentlyContinue
    $name = if ($owner) { $owner.ProcessName } else { 'unknown' }
    Write-Output ("{0}: PID {1} ({2})" -f $_.LocalPort, $_.OwningProcess, $name)
  }"#;
    Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()
        .filter(|output| output.status.success())
        .map(|output| {
            String::from_utf8_lossy(&output.stdout)
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(not(windows))]
fn query_port_owners() -> Vec<String> {
    Vec::new()
}

/// Wakes `/stream` IPC clients when the Game Bar snapshot may have changed.
#[derive(Clone)]
pub struct SnapshotSignal {
    inner: Arc<(Mutex<u64>, Condvar)>,
}

impl SnapshotSignal {
    pub fn new() -> Self {
        Self {
            inner: Arc::new((Mutex::new(0), Condvar::new())),
        }
    }

    pub fn bump(&self) {
        if let Ok(mut seq) = self.inner.0.lock() {
            *seq = seq.wrapping_add(1);
            self.inner.1.notify_all();
        }
    }

    pub fn wait_timeout(&self, timeout: Duration) -> bool {
        let (lock, cvar) = &*self.inner;
        let guard = lock.lock().unwrap();
        let (seq_guard, result) = cvar.wait_timeout(guard, timeout).unwrap();
        drop(seq_guard);
        result.timed_out()
    }
}

impl Default for SnapshotSignal {
    fn default() -> Self {
        Self::new()
    }
}

/// NDJSON delta lines queued for `/stream` clients (Widget incremental chart updates).
#[derive(Clone, Default)]
pub struct IpcStreamQueue {
    inner: Arc<Mutex<VecDeque<String>>>,
}

impl IpcStreamQueue {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push_shooting_record(&self, record: &ShootingErrorRecord) {
        if let Ok(json) = serde_json::to_string(&IpcStreamLine::ShootingRecord {
            record: record.clone(),
        }) {
            self.push_line(format!("{json}\n"));
        }
    }

    pub fn push_assessment_record(&self, record: &CounterStrafingAssessmentRecord) {
        if let Ok(json) = serde_json::to_string(&IpcStreamLine::AssessmentRecord {
            record: record.clone(),
        }) {
            self.push_line(format!("{json}\n"));
        }
    }

    pub fn push_moving_crosshair(&self, state: &MovingCrosshairSnapshot) {
        if let Ok(json) = serde_json::to_string(&IpcStreamLine::MovingCrosshair {
            state: state.clone(),
        }) {
            self.push_coalesced_line(format!("{json}\n"), "\"type\":\"movingCrosshair\"");
        }
    }

    pub fn push_layout(&self, layout: &GameBarWidgetLayout) {
        if let Ok(json) = serde_json::to_string(&IpcStreamLine::Layout {
            layout: layout.clone(),
        }) {
            self.push_line(format!("{json}\n"));
        }
    }

    fn push_coalesced_line(&self, line: String, marker: &str) {
        if let Ok(mut guard) = self.inner.lock() {
            if guard.back().is_some_and(|last| last.contains(marker)) {
                guard.pop_back();
            }
            if guard.len() >= IPC_STREAM_QUEUE_LIMIT {
                guard.pop_front();
            }
            guard.push_back(line);
        }
    }

    fn push_line(&self, line: String) {
        if let Ok(mut guard) = self.inner.lock() {
            if guard.len() >= IPC_STREAM_QUEUE_LIMIT {
                guard.pop_front();
            }
            guard.push_back(line);
        }
    }

    pub fn drain(&self) -> Vec<String> {
        self.inner
            .lock()
            .map(|mut guard| guard.drain(..).collect())
            .unwrap_or_default()
    }

    #[cfg(test)]
    fn len(&self) -> usize {
        self.inner.lock().map(|guard| guard.len()).unwrap_or(0)
    }
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum IpcStreamLine {
    Ping,
    ShootingRecord {
        record: ShootingErrorRecord,
    },
    AssessmentRecord {
        record: CounterStrafingAssessmentRecord,
    },
    Layout {
        layout: GameBarWidgetLayout,
    },
    MovingCrosshair {
        state: MovingCrosshairSnapshot,
    },
}

pub struct IpcServer {
    stop_flag: Arc<AtomicBool>,
    listener: Arc<Mutex<Option<TcpListener>>>,
    handle: Option<JoinHandle<()>>,
    snapshot_signal: SnapshotSignal,
    #[allow(dead_code)]
    port: u16,
}

pub struct IpcSupervisor {
    stop_flag: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
    snapshot_signal: SnapshotSignal,
    tracker: IpcConnectionTracker,
    app: AppHandle,
}

impl IpcSupervisor {
    pub fn start(
        app: AppHandle,
        tracker: IpcConnectionTracker,
        get_snapshot: Arc<dyn Fn() -> GameBarIpcSnapshot + Send + Sync>,
        snapshot_signal: SnapshotSignal,
        ipc_stream_queue: IpcStreamQueue,
        handle_widget_update: WidgetIpcHandler,
    ) -> Result<Self, String> {
        tracker.set_starting(&app);
        let stop_flag = Arc::new(AtomicBool::new(false));
        let stop_for_thread = Arc::clone(&stop_flag);
        let app_for_thread = app.clone();
        let tracker_for_thread = tracker.clone();
        let signal_for_thread = snapshot_signal.clone();
        let handle = match thread::Builder::new()
            .name("counter-strafing-ipc-supervisor".into())
            .spawn(move || {
                supervisor_loop(
                    app_for_thread,
                    tracker_for_thread,
                    get_snapshot,
                    signal_for_thread,
                    ipc_stream_queue,
                    handle_widget_update,
                    stop_for_thread,
                )
            }) {
            Ok(handle) => handle,
            Err(error) => {
                let message =
                    format!("ipcServerStartFailed: failed to start IPC supervisor: {error}");
                tracker.set_retrying(&app, 1, &message, true);
                return Err(message);
            }
        };

        Ok(Self {
            stop_flag,
            handle: Some(handle),
            snapshot_signal,
            tracker,
            app,
        })
    }

    pub fn request_stop(&mut self) {
        self.stop_flag.store(true, Ordering::SeqCst);
        self.snapshot_signal.bump();
    }

    pub fn stop(&mut self) {
        self.request_stop();
        if let Some(handle) = self.handle.take() {
            let _ = join_with_timeout(handle, IPC_STOP_JOIN_TIMEOUT);
        }
        self.tracker.set_stopped(&self.app);
    }
}

impl Drop for IpcSupervisor {
    fn drop(&mut self) {
        self.stop();
    }
}

fn supervisor_loop(
    app: AppHandle,
    tracker: IpcConnectionTracker,
    get_snapshot: Arc<dyn Fn() -> GameBarIpcSnapshot + Send + Sync>,
    snapshot_signal: SnapshotSignal,
    ipc_stream_queue: IpcStreamQueue,
    handle_widget_update: WidgetIpcHandler,
    stop_flag: Arc<AtomicBool>,
) {
    let mut failure_count = 0usize;

    while !stop_flag.load(Ordering::SeqCst) {
        match IpcServer::start(
            app.clone(),
            Arc::clone(&get_snapshot),
            snapshot_signal.clone(),
            ipc_stream_queue.clone(),
            Arc::clone(&handle_widget_update),
            tracker.clone(),
        ) {
            Ok((mut server, port, discovery_warning)) => {
                tracker.set_listening(&app, port, discovery_warning);
                while !stop_flag.load(Ordering::SeqCst) {
                    snapshot_signal.wait_timeout(SUPERVISOR_POLL);
                }
                server.stop();
                break;
            }
            Err(error) => {
                failure_count = failure_count.saturating_add(1);
                let (delay, initial_recovery_exhausted) = retry_policy(failure_count);
                tracker.set_retrying(
                    &app,
                    failure_count as u32,
                    &error,
                    initial_recovery_exhausted,
                );
                sleep_interruptibly(delay, &stop_flag);
            }
        }
    }

    tracker.set_stopped(&app);
}

fn retry_policy(failure_count: usize) -> (Duration, bool) {
    if failure_count > IPC_RETRY_DELAYS.len() {
        (IPC_BACKGROUND_RETRY_DELAY, true)
    } else {
        (IPC_RETRY_DELAYS[failure_count.saturating_sub(1)], false)
    }
}

fn sleep_interruptibly(delay: Duration, stop_flag: &AtomicBool) {
    let mut elapsed = Duration::ZERO;
    while elapsed < delay && !stop_flag.load(Ordering::SeqCst) {
        let remaining = delay.saturating_sub(elapsed);
        let slice = remaining.min(SUPERVISOR_POLL);
        thread::sleep(slice);
        elapsed += slice;
    }
}

impl IpcServer {
    pub fn start(
        app: AppHandle,
        get_snapshot: Arc<dyn Fn() -> GameBarIpcSnapshot + Send + Sync>,
        snapshot_signal: SnapshotSignal,
        ipc_stream_queue: IpcStreamQueue,
        handle_widget_update: WidgetIpcHandler,
        tracker: IpcConnectionTracker,
    ) -> Result<(Self, u16, Option<String>), String> {
        let (listener, port) = ipc_port_discovery::bind_ipc_listener()?;
        listener.set_nonblocking(true).map_err(|e| {
            format!("ipcServerStartFailed: configure nonblocking listener failed: {e}")
        })?;
        let discovery_warning = ipc_port_discovery::write_ipc_port_discovery(port)
            .err()
            .map(|error| format!("ipc-port.json unavailable: {error}"));
        if let Some(warning) = discovery_warning.as_deref() {
            eprintln!("[counter-strafing-ipc] {warning}");
        }

        let stop_flag = Arc::new(AtomicBool::new(false));
        let stop_for_thread = Arc::clone(&stop_flag);
        let listener_slot = Arc::new(Mutex::new(Some(listener)));
        let listener_for_thread = Arc::clone(&listener_slot);
        let ipc_stream_queue = Arc::new(ipc_stream_queue);
        let app_for_thread = app.clone();
        let tracker_for_thread = tracker.clone();
        let signal_for_thread = snapshot_signal.clone();

        let handle = match thread::Builder::new()
            .name("counter-strafing-ipc".into())
            .spawn(move || {
                server_loop(
                    listener_for_thread,
                    app_for_thread,
                    get_snapshot,
                    signal_for_thread,
                    ipc_stream_queue,
                    handle_widget_update,
                    stop_for_thread,
                    tracker_for_thread,
                    port,
                )
            }) {
            Ok(handle) => handle,
            Err(error) => {
                ipc_port_discovery::write_ipc_port_discovery_inactive(port);
                ipc_port_discovery::clear_ipc_port_discovery();
                return Err(format!(
                    "ipcServerStartFailed: failed to start IPC thread: {error}"
                ));
            }
        };

        Ok((
            Self {
                stop_flag,
                listener: listener_slot,
                handle: Some(handle),
                snapshot_signal,
                port,
            },
            port,
            discovery_warning,
        ))
    }

    #[allow(dead_code)]
    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn stop(&mut self) {
        self.stop_flag.store(true, Ordering::SeqCst);
        self.snapshot_signal.bump();
        ipc_port_discovery::write_ipc_port_discovery_inactive(self.port);
        // Take the listener out of the mutex first. Dropping a Windows
        // TcpListener while a cloned handle is in accept() can block; doing
        // that while still holding the slot lock deadlocks the accept loop.
        let listener = self
            .listener
            .lock()
            .ok()
            .and_then(|mut guard| guard.take());
        if let Some(handle) = self.handle.take() {
            let _ = join_with_timeout(handle, IPC_STOP_JOIN_TIMEOUT);
        }
        drop(listener);
        ipc_port_discovery::clear_ipc_port_discovery();
    }
}

impl Drop for IpcServer {
    fn drop(&mut self) {
        self.stop();
    }
}

struct JsonCache {
    revision: u64,
    body: String,
}

fn server_loop(
    listener_slot: Arc<Mutex<Option<TcpListener>>>,
    app: AppHandle,
    get_snapshot: Arc<dyn Fn() -> GameBarIpcSnapshot + Send + Sync>,
    snapshot_signal: SnapshotSignal,
    ipc_stream_queue: Arc<IpcStreamQueue>,
    handle_widget_update: WidgetIpcHandler,
    stop_flag: Arc<AtomicBool>,
    tracker: IpcConnectionTracker,
    port: u16,
) {
    let cache = Arc::new(Mutex::new(JsonCache {
        revision: 0,
        body: String::new(),
    }));
    let stream_generation = Arc::new(AtomicU64::new(0));

    while !stop_flag.load(Ordering::SeqCst) {
        let cloned = {
            let guard = match listener_slot.lock() {
                Ok(guard) => guard,
                Err(_) => break,
            };
            let Some(listener) = guard.as_ref() else {
                break;
            };
            listener.try_clone()
        };
        let accept_result = match cloned {
            Ok(listener) => {
                let _ = listener.set_nonblocking(true);
                listener.accept()
            }
            Err(_) => break,
        };

        match accept_result {
            Ok((stream, _)) => {
                if stop_flag.load(Ordering::SeqCst) {
                    break;
                }
                let get_snapshot = Arc::clone(&get_snapshot);
                let cache = Arc::clone(&cache);
                let signal = snapshot_signal.clone();
                let stream_queue = Arc::clone(&ipc_stream_queue);
                let stop = Arc::clone(&stop_flag);
                let generation = Arc::clone(&stream_generation);
                let update_layout = Arc::clone(&handle_widget_update);
                let connection_tracker = tracker.clone();
                let app_for_connection = app.clone();
                thread::Builder::new()
                    .name("counter-strafing-ipc-conn".into())
                    .spawn(move || {
                        if let Err(e) = handle_client(
                            stream,
                            get_snapshot,
                            cache,
                            signal,
                            stream_queue,
                            update_layout,
                            stop,
                            generation,
                            connection_tracker,
                            app_for_connection,
                            port,
                        ) {
                            if should_log_connection_error(&e, &Arc::new(AtomicBool::new(false))) {
                                eprintln!("[counter-strafing-ipc] connection error: {e}");
                            }
                        }
                    })
                    .ok();
            }
            Err(e) if e.kind() == ErrorKind::WouldBlock => {
                thread::sleep(ACCEPT_POLL);
            }
            Err(e) => {
                if should_log_connection_error(&e, &stop_flag) {
                    eprintln!("[counter-strafing-ipc] accept error: {e}");
                }
                thread::sleep(ACCEPT_POLL);
            }
        }
    }
}

fn handle_client(
    mut stream: TcpStream,
    get_snapshot: Arc<dyn Fn() -> GameBarIpcSnapshot + Send + Sync>,
    cache: Arc<Mutex<JsonCache>>,
    snapshot_signal: SnapshotSignal,
    ipc_stream_queue: Arc<IpcStreamQueue>,
    handle_widget_update: WidgetIpcHandler,
    stop_flag: Arc<AtomicBool>,
    stream_generation: Arc<AtomicU64>,
    tracker: IpcConnectionTracker,
    app: AppHandle,
    port: u16,
) -> std::io::Result<()> {
    if stop_flag.load(Ordering::Relaxed) {
        return Ok(());
    }

    if let Err(e) = stream.set_nonblocking(false) {
        eprintln!("[counter-strafing-ipc] set blocking mode failed: {e}");
        return Err(e);
    }
    let timeout = if stop_flag.load(Ordering::Relaxed) {
        SHUTDOWN_IO_TIMEOUT
    } else {
        Duration::from_secs(2)
    };
    let _ = stream.set_read_timeout(Some(timeout));
    let _ = stream.set_write_timeout(Some(timeout));

    let mut buf = [0u8; READ_BUF_SIZE];
    let read = stream.read(&mut buf)?;
    if read == 0 {
        return Ok(());
    }

    if stop_flag.load(Ordering::Relaxed) {
        return Ok(());
    }

    let request = String::from_utf8_lossy(&buf[..read]);
    let first_line = request.lines().next().unwrap_or_default();
    let method = first_line.split_whitespace().next().unwrap_or_default();
    let path = first_line.split_whitespace().nth(1).unwrap_or_default();

    if method == "POST" && path == "/widget-layout" {
        return handle_widget_layout_post(&mut stream, &request, handle_widget_update.as_ref());
    }

    if method == "POST" && path == "/widget-runtime" {
        return handle_widget_runtime_post(&mut stream, &request, handle_widget_update.as_ref());
    }

    if path == "/stream" {
        let _ = stream.set_read_timeout(None);
        // Longer than a ping, shorter than the Widget read timeout, so a stalled client
        // still cannot pin the server write path indefinitely.
        let _ = stream.set_write_timeout(Some(STREAM_WRITE_TIMEOUT));
        let my_generation = stream_generation.fetch_add(1, Ordering::SeqCst) + 1;
        let result = handle_stream_connection(
            &mut stream,
            get_snapshot.as_ref(),
            snapshot_signal,
            ipc_stream_queue.as_ref(),
            &stop_flag,
            &stream_generation,
            my_generation,
            &tracker,
            &app,
            port,
        );
        if result.is_err() && stream_generation.load(Ordering::Relaxed) == my_generation {
            tracker.set_disconnected(&app, port);
        }
        result
    } else if path == "/snapshot" || path == "/" {
        handle_snapshot_connection(&mut stream, get_snapshot.as_ref(), &cache)
    } else {
        let body = error_json("not found");
        let response = format!(
            "HTTP/1.1 404 Not Found\r\n\
             Content-Type: application/json; charset=utf-8\r\n\
             Access-Control-Allow-Origin: *\r\n\
             Connection: close\r\n\
             Content-Length: {}\r\n\
             \r\n\
             {body}",
            body.len()
        );
        stream.write_all(response.as_bytes())?;
        stream.flush()?;
        Ok(())
    }
}

fn handle_snapshot_connection(
    stream: &mut TcpStream,
    get_snapshot: &(dyn Fn() -> GameBarIpcSnapshot + Send + Sync),
    cache: &Arc<Mutex<JsonCache>>,
) -> std::io::Result<()> {
    let (status, body) = match cached_snapshot_json(get_snapshot, cache) {
        Ok(json) => ("200 OK", json),
        Err(e) => ("500 Internal Server Error", error_json(&e)),
    };

    let response = format!(
        "HTTP/1.1 {status}\r\n\
         Content-Type: application/json; charset=utf-8\r\n\
         Access-Control-Allow-Origin: *\r\n\
         Connection: close\r\n\
         Content-Length: {}\r\n\
         \r\n\
         {body}",
        body.len()
    );
    stream.write_all(response.as_bytes())?;
    stream.flush()?;
    Ok(())
}

fn handle_stream_connection(
    stream: &mut TcpStream,
    get_snapshot: &(dyn Fn() -> GameBarIpcSnapshot + Send + Sync),
    snapshot_signal: SnapshotSignal,
    ipc_stream_queue: &IpcStreamQueue,
    stop_flag: &Arc<AtomicBool>,
    stream_generation: &Arc<AtomicU64>,
    my_generation: u64,
    tracker: &IpcConnectionTracker,
    app: &AppHandle,
    port: u16,
) -> std::io::Result<()> {
    let headers = "HTTP/1.1 200 OK\r\n\
         Content-Type: application/x-ndjson\r\n\
         Transfer-Encoding: chunked\r\n\
         Connection: keep-alive\r\n\
         Access-Control-Allow-Origin: *\r\n\
         \r\n";
    stream.write_all(headers.as_bytes())?;
    stream.flush()?;

    // Drop backlog accumulated while no Widget was connected; initial snapshot
    // already carries the tail window the UI should show statically.
    let _ = ipc_stream_queue.drain();

    if stop_flag.load(Ordering::Relaxed) {
        return Ok(());
    }
    let initial_snapshot = get_snapshot();
    if stop_flag.load(Ordering::Relaxed) {
        return Ok(());
    }
    let mut last_revision = snapshot_revision(&initial_snapshot);
    let initial_json = match serde_json::to_string(&initial_snapshot) {
        Ok(json) => format!("{json}\n"),
        Err(e) => {
            let body = error_json(&e.to_string());
            write_chunk(stream, body.as_bytes())?;
            return Ok(());
        }
    };
    write_chunk(stream, initial_json.as_bytes())?;
    tracker.set_connected(app, port);

    let result = (|| -> std::io::Result<()> {
        while !stop_flag.load(Ordering::Relaxed) {
            if stream_generation.load(Ordering::Relaxed) != my_generation {
                break;
            }

            let timed_out = snapshot_signal.wait_timeout(STREAM_KEEPALIVE);
            if stop_flag.load(Ordering::Relaxed) {
                break;
            }
            if stream_generation.load(Ordering::Relaxed) != my_generation {
                break;
            }

            let drained = ipc_stream_queue.drain();
            for line in &drained {
                if write_chunk(stream, line.as_bytes()).is_err() {
                    return Ok(());
                }
            }
            if stop_flag.load(Ordering::Relaxed) {
                break;
            }

            // Layout/record deltas already updated the Widget. Skip the full snapshot
            // unless this wake is a keepalive or a data-only bump with an empty queue.
            if !drained.is_empty() && !timed_out {
                continue;
            }

            let snapshot = get_snapshot();
            if stop_flag.load(Ordering::Relaxed) {
                break;
            }
            let revision = snapshot_revision(&snapshot);
            if revision != last_revision {
                let json = match serde_json::to_string(&snapshot) {
                    Ok(json) => format!("{json}\n"),
                    Err(e) => {
                        let body = error_json(&e.to_string());
                        if write_chunk(stream, body.as_bytes()).is_err() {
                            break;
                        }
                        continue;
                    }
                };
                if write_chunk(stream, json.as_bytes()).is_err() {
                    break;
                }
                last_revision = revision;
            } else if timed_out {
                let ping = match serde_json::to_string(&IpcStreamLine::Ping) {
                    Ok(json) => format!("{json}\n"),
                    Err(_) => break,
                };
                if write_chunk(stream, ping.as_bytes()).is_err() {
                    break;
                }
            }
        }

        Ok(())
    })();

    if stream_generation.load(Ordering::Relaxed) == my_generation {
        tracker.set_disconnected(app, port);
    }
    result
}

fn write_chunk(stream: &mut TcpStream, data: &[u8]) -> std::io::Result<()> {
    write!(stream, "{:x}\r\n", data.len())?;
    stream.write_all(data)?;
    stream.write_all(b"\r\n")?;
    stream.flush()?;
    Ok(())
}

fn should_log_connection_error(error: &std::io::Error, stop_flag: &Arc<AtomicBool>) -> bool {
    if stop_flag.load(Ordering::Relaxed) {
        return false;
    }
    !matches!(
        error.kind(),
        ErrorKind::WouldBlock
            | ErrorKind::TimedOut
            | ErrorKind::ConnectionReset
            | ErrorKind::ConnectionAborted
            | ErrorKind::BrokenPipe
            | ErrorKind::UnexpectedEof
    )
}

fn cached_snapshot_json(
    get_snapshot: &(dyn Fn() -> GameBarIpcSnapshot + Send + Sync),
    cache: &Arc<Mutex<JsonCache>>,
) -> Result<String, String> {
    let snapshot = get_snapshot();
    let revision = snapshot_revision(&snapshot);
    let mut guard = cache
        .lock()
        .map_err(|_| "cache lock poisoned".to_string())?;
    if revision == guard.revision && !guard.body.is_empty() {
        return Ok(guard.body.clone());
    }
    let body = serde_json::to_string(&snapshot).map_err(|e| e.to_string())?;
    guard.revision = revision;
    guard.body = body.clone();
    Ok(body)
}

fn fold_u64(mut hash: u64, value: u64) -> u64 {
    hash = hash.wrapping_mul(31).wrapping_add(value);
    hash
}

fn snapshot_revision(snapshot: &GameBarIpcSnapshot) -> u64 {
    let assessment = &snapshot.assessment;
    let mut hash = fold_u64(0, assessment.active as u8 as u64);
    hash = fold_u64(hash, assessment.listening as u8 as u64);
    hash = fold_u64(hash, assessment.records.len() as u64);
    if let Some(record) = assessment.records.last() {
        hash = fold_u64(hash, record.timestamp_ms);
    }
    hash = fold_u64(hash, assessment.avg_diff_ms.to_bits());
    hash = fold_u64(hash, assessment.success_rate.to_bits());
    hash = fold_u64(hash, assessment.std_dev_ms.to_bits());
    if let Some(record) = &assessment.last_record {
        hash = fold_u64(hash, record.timestamp_ms);
    }
    if let Some(shooting) = &snapshot.shooting {
        hash = fold_u64(hash, shooting.shot_records.len() as u64);
        if let Some(record) = shooting.shot_records.last() {
            hash = fold_u64(hash, record.timestamp_ms);
        }
        hash = fold_u64(hash, shooting.avg_error.to_bits());
        hash = fold_u64(hash, shooting.stable_rate.to_bits());
        hash = fold_u64(hash, shooting.hud_show_stable_bars as u8 as u64);
        hash = fold_u64(hash, shooting.hud_show_tap_markers as u8 as u64);
    }
    if let Some(recoil) = &snapshot.recoil_trace {
        hash = fold_u64(hash, recoil.revision);
        hash = fold_u64(hash, recoil.dropped_input_events);
    }
    if let Some(air_sync) = &snapshot.air_strafe_sync {
        hash = fold_u64(hash, air_sync.revision);
        hash = fold_u64(hash, air_sync.dropped_input_events);
    }
    if let Some(crosshair) = &snapshot.moving_crosshair {
        hash = fold_u64(hash, crosshair.enabled as u8 as u64);
        hash = fold_u64(hash, crosshair.listening as u8 as u64);
        hash = fold_u64(hash, crosshair.speed_ratio.to_bits());
        hash = fold_u64(hash, crosshair.estimated_speed_units.to_bits());
        hash = fold_u64(hash, crosshair.weapon_max_speed_units.to_bits());
        hash = fold_u64(hash, crosshair.accurate as u8 as u64);
        hash = fold_u64(hash, crosshair.show_speed as u8 as u64);
        hash = fold_u64(hash, crosshair.base_gap_px.to_bits());
        hash = fold_u64(hash, crosshair.max_gap_px.to_bits());
        hash = fold_u64(hash, crosshair.length_px.to_bits());
        hash = fold_u64(hash, crosshair.thickness_px.to_bits());
        if let Some(weapon) = &crosshair.weapon_name {
            for byte in weapon.as_bytes() {
                hash = fold_u64(hash, *byte as u64);
            }
        }
    }
    let layout = &snapshot.layout;
    hash = fold_u64(hash, layout.mode as u8 as u64);
    hash = fold_u64(hash, layout.canvas_width.to_bits());
    hash = fold_u64(hash, layout.canvas_height.to_bits());
    hash = fold_u64(hash, layout.modules.len() as u64);
    for module in &layout.modules {
        for byte in module.id.as_bytes() {
            hash = fold_u64(hash, *byte as u64);
        }
        hash = fold_u64(hash, module.visible as u8 as u64);
        hash = fold_u64(hash, module.u.to_bits());
        hash = fold_u64(hash, module.v.to_bits());
        hash = fold_u64(hash, module.width.to_bits());
        hash = fold_u64(hash, module.height.to_bits());
        hash = fold_u64(hash, module.opacity.to_bits());
        hash = fold_u64(hash, module.z_index as u64);
    }
    hash = fold_u64(hash, layout.show_assessment_chart as u8 as u64);
    hash = fold_u64(hash, layout.show_shooting_chart as u8 as u64);
    hash = fold_u64(hash, layout.assessment_ratio.to_bits());
    hash = fold_u64(hash, layout.assessment_on_top as u8 as u64);
    hash = fold_u64(hash, layout.stat_text_scale.to_bits());
    hash = fold_u64(hash, layout.line_stroke_width.to_bits());
    hash = fold_u64(hash, layout.assessment_chart_opacity.to_bits());
    hash = fold_u64(hash, layout.shooting_chart_opacity.to_bits());
    hash = fold_u64(hash, layout.assessment_chart_type as u8 as u64);
    hash
}

fn parse_request_body(request: &str) -> Option<String> {
    let header_end = request.find("\r\n\r\n")?;
    let body_start = header_end + 4;
    let headers = &request[..header_end];
    let mut content_length = None;
    for line in headers.lines().skip(1) {
        if let Some(value) = line
            .strip_prefix("Content-Length:")
            .or_else(|| line.strip_prefix("content-length:"))
        {
            content_length = value.trim().parse::<usize>().ok();
        }
    }
    let body = &request[body_start..];
    if let Some(len) = content_length {
        if body.len() >= len {
            return Some(body[..len].to_string());
        }
    } else if !body.is_empty() {
        return Some(body.to_string());
    }
    None
}

fn handle_widget_layout_post(
    stream: &mut TcpStream,
    request: &str,
    handle_widget_update: &(dyn Fn(WidgetIpcCommand) -> Result<(), String> + Send + Sync),
) -> std::io::Result<()> {
    let (status, body) = match parse_request_body(request) {
        Some(body_text) => match serde_json::from_str::<WidgetLayoutPatch>(&body_text) {
            Ok(payload)
                if payload.gamebar_assessment_ratio.is_none()
                    && payload.mode.is_none()
                    && payload.canvas_width.is_none()
                    && payload.canvas_height.is_none()
                    && payload.modules.is_none() =>
            {
                ("400 Bad Request", error_json("empty layout patch"))
            }
            Ok(payload) => match handle_widget_update(WidgetIpcCommand::Layout(payload)) {
                Ok(()) => ("200 OK", ok_json()),
                Err(e) => ("400 Bad Request", error_json(&e)),
            },
            Err(e) => ("400 Bad Request", error_json(&e.to_string())),
        },
        None => ("400 Bad Request", error_json("missing request body")),
    };

    write_json_response(stream, status, &body)
}

fn handle_widget_runtime_post(
    stream: &mut TcpStream,
    request: &str,
    handle_widget_update: &(dyn Fn(WidgetIpcCommand) -> Result<(), String> + Send + Sync),
) -> std::io::Result<()> {
    let (status, body) = match parse_request_body(request) {
        Some(body_text) => match serde_json::from_str::<WidgetRuntimeSnapshot>(&body_text) {
            Ok(runtime) => match handle_widget_update(WidgetIpcCommand::Runtime(runtime)) {
                Ok(()) => ("200 OK", ok_json()),
                Err(e) => ("400 Bad Request", error_json(&e)),
            },
            Err(e) => ("400 Bad Request", error_json(&e.to_string())),
        },
        None => ("400 Bad Request", error_json("missing request body")),
    };

    write_json_response(stream, status, &body)
}

fn write_json_response(stream: &mut TcpStream, status: &str, body: &str) -> std::io::Result<()> {
    let response = format!(
        "HTTP/1.1 {status}\r\n\
         Content-Type: application/json; charset=utf-8\r\n\
         Access-Control-Allow-Origin: *\r\n\
         Connection: close\r\n\
         Content-Length: {}\r\n\
         \r\n\
         {body}",
        body.len()
    );
    stream.write_all(response.as_bytes())?;
    stream.flush()?;
    Ok(())
}

fn ok_json() -> String {
    #[derive(Serialize)]
    struct OkBody {
        ok: bool,
    }
    serde_json::to_string(&OkBody { ok: true }).unwrap_or_else(|_| r#"{"ok":true}"#.to_string())
}

fn error_json(message: &str) -> String {
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct ErrorBody<'a> {
        error: &'a str,
    }
    serde_json::to_string(&ErrorBody { error: message })
        .unwrap_or_else(|_| r#"{"error":"internal"}"#.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn supervisor_uses_bounded_fast_recovery_before_background_retry() {
        assert_eq!(retry_policy(1), (Duration::from_millis(250), false));
        assert_eq!(retry_policy(6), (Duration::from_secs(8), false));
        assert_eq!(retry_policy(7), (Duration::from_secs(10), true));
        assert_eq!(retry_policy(20), (Duration::from_secs(10), true));
    }

    #[test]
    fn connection_status_defaults_to_stopped() {
        let status = GameBarWidgetConnectionStatus::default();
        assert_eq!(status.state, "stopped");
        assert_eq!(status.port, None);
        assert_eq!(status.retry_attempt, 0);
        assert!(status.last_connected_at.is_none());
    }

    #[test]
    fn snapshot_path_returns_json() {
        let snapshot = GameBarIpcSnapshot {
            assessment: Default::default(),
            shooting: None,
            recoil_trace: None,
            air_strafe_sync: None,
            moving_crosshair: None,
            layout: Default::default(),
        };
        let body = serde_json::to_string(&snapshot).unwrap();
        assert!(body.contains("\"active\":false"));
    }

    #[test]
    fn revision_changes_when_records_change() {
        use crate::counter_strafing::types::{
            AssessmentAxis, AssessmentTiming, CounterStrafingAssessmentRecord,
        };

        let mut snapshot = GameBarIpcSnapshot {
            assessment: Default::default(),
            shooting: None,
            recoil_trace: None,
            air_strafe_sync: None,
            moving_crosshair: None,
            layout: Default::default(),
        };
        let base = snapshot_revision(&snapshot);
        snapshot
            .assessment
            .records
            .push(CounterStrafingAssessmentRecord {
                axis: AssessmentAxis::Horizontal,
                from_key: "A".to_string(),
                to_key: "D".to_string(),
                diff_ms: 1.0,
                timing: AssessmentTiming::Late,
                timing_label: "偏晚".to_string(),
                is_perfect: false,
                is_success: false,
                timestamp_ms: 42,
                from_key_hold_ms: None,
                context_mode: Default::default(),
            });
        assert_ne!(base, snapshot_revision(&snapshot));
    }

    #[test]
    fn revision_changes_when_assessment_chart_style_changes() {
        use crate::counter_strafing::types::AssessmentChartType;

        let mut snapshot = GameBarIpcSnapshot {
            assessment: Default::default(),
            shooting: None,
            recoil_trace: None,
            air_strafe_sync: None,
            moving_crosshair: None,
            layout: Default::default(),
        };
        let base = snapshot_revision(&snapshot);
        snapshot.layout.assessment_chart_type = AssessmentChartType::Scatter;
        assert_ne!(base, snapshot_revision(&snapshot));
    }

    #[test]
    fn snapshot_signal_notifies_waiters() {
        let signal = SnapshotSignal::new();
        let signal_for_thread = signal.clone();
        let handle = thread::spawn(move || {
            assert!(!signal_for_thread.wait_timeout(Duration::from_millis(500)));
        });
        thread::sleep(Duration::from_millis(20));
        signal.bump();
        handle.join().unwrap();
    }

    #[test]
    fn ipc_stream_queue_emits_ndjson_delta_lines() {
        use crate::counter_strafing::types::{
            AssessmentAxis, AssessmentTiming, CounterStrafingAssessmentRecord, FireSampleKind,
            ShootingErrorReason,
        };

        let queue = IpcStreamQueue::new();
        queue.push_shooting_record(&ShootingErrorRecord {
            error: 0.5,
            score_label: "test".to_string(),
            reason: ShootingErrorReason::MultipleDirectionsHeld,
            movement_keys_down: 1,
            crouching: false,
            last_stop_age_ms: 0.0,
            timing_diff_ms: 0.0,
            fire_held: true,
            sample_kind: FireSampleKind::FireDown,
            is_stable: false,
            timestamp_ms: 100,
            estimated_speed: 0.0,
            accuracy_threshold: 0.0,
            speed_ratio: 0.0,
            stop_success_age_ms: 0.0,
            counter_strafe_active: false,
            axis_conflict: false,
            fire_sample_delayed: false,
            shot_sequence_index: 1,
            crouch_grace_active: false,
            context_mode: Default::default(),
            weapon_name: None,
            shot_confirmed: false,
        });
        queue.push_assessment_record(&CounterStrafingAssessmentRecord {
            axis: AssessmentAxis::Horizontal,
            from_key: "A".to_string(),
            to_key: "D".to_string(),
            diff_ms: 2.0,
            timing: AssessmentTiming::Late,
            timing_label: "偏晚".to_string(),
            is_perfect: false,
            is_success: false,
            timestamp_ms: 200,
            from_key_hold_ms: None,
            context_mode: Default::default(),
        });

        let lines = queue.drain();
        assert_eq!(lines.len(), 2);
        assert!(lines[0].contains("\"type\":\"shootingRecord\""));
        assert!(lines[0].ends_with('\n'));
        assert!(lines[1].contains("\"type\":\"assessmentRecord\""));
        assert!(queue.drain().is_empty());
    }

    #[test]
    fn ipc_stream_ping_line_is_json_object() {
        let json = serde_json::to_string(&IpcStreamLine::Ping).unwrap();
        assert_eq!(json, "{\"type\":\"ping\"}");
        assert_eq!(STREAM_PING, b"{\"type\":\"ping\"}\n");
    }

    #[test]
    fn ipc_stream_queue_emits_layout_delta_lines() {
        let queue = IpcStreamQueue::new();
        queue.push_layout(&GameBarWidgetLayout {
            canvas_width: 480.0,
            canvas_height: 320.0,
            ..Default::default()
        });
        let lines = queue.drain();
        assert_eq!(lines.len(), 1);
        assert!(lines[0].contains("\"type\":\"layout\""));
        assert!(
            lines[0].contains("\"canvasWidth\":480.0") || lines[0].contains("\"canvasWidth\":480")
        );
        assert!(lines[0].ends_with('\n'));
    }

    #[test]
    fn ipc_stream_queue_drops_oldest_lines_when_full() {
        use crate::counter_strafing::types::{FireSampleKind, ShootingErrorReason};

        let queue = IpcStreamQueue::new();
        let record = ShootingErrorRecord {
            error: 0.5,
            score_label: "test".to_string(),
            reason: ShootingErrorReason::MultipleDirectionsHeld,
            movement_keys_down: 1,
            crouching: false,
            last_stop_age_ms: 0.0,
            timing_diff_ms: 0.0,
            fire_held: true,
            sample_kind: FireSampleKind::FireDown,
            is_stable: false,
            timestamp_ms: 100,
            estimated_speed: 0.0,
            accuracy_threshold: 0.0,
            speed_ratio: 0.0,
            stop_success_age_ms: 0.0,
            counter_strafe_active: false,
            axis_conflict: false,
            fire_sample_delayed: false,
            shot_sequence_index: 1,
            crouch_grace_active: false,
            context_mode: Default::default(),
            weapon_name: None,
            shot_confirmed: false,
        };
        for _ in 0..(IPC_STREAM_QUEUE_LIMIT + 25) {
            queue.push_shooting_record(&record);
        }
        assert_eq!(queue.len(), IPC_STREAM_QUEUE_LIMIT);
    }

    #[test]
    fn dropping_listener_does_not_deadlock_cloned_nonblocking_accept() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let slot = Arc::new(Mutex::new(Some(listener)));
        let slot_for_thread = Arc::clone(&slot);
        let handle = thread::spawn(move || {
            for _ in 0..40 {
                let cloned = {
                    let guard = match slot_for_thread.lock() {
                        Ok(guard) => guard,
                        Err(_) => return,
                    };
                    let Some(listener) = guard.as_ref() else {
                        return;
                    };
                    listener.try_clone().ok()
                };
                let Some(listener) = cloned else {
                    return;
                };
                let _ = listener.set_nonblocking(true);
                let _ = listener.accept();
                thread::sleep(Duration::from_millis(5));
            }
        });
        thread::sleep(Duration::from_millis(15));
        let listener = slot.lock().unwrap().take();
        handle
            .join()
            .expect("accept loop should exit after listener is taken from the slot");
        drop(listener);
    }

    #[test]
    fn snapshot_signal_wakes_stop_waiters_quickly() {
        let signal = SnapshotSignal::new();
        let signal_for_thread = signal.clone();
        let started = std::time::Instant::now();
        let handle = thread::spawn(move || {
            signal_for_thread.wait_timeout(Duration::from_secs(2));
        });
        thread::sleep(Duration::from_millis(10));
        signal.bump();
        handle.join().unwrap();
        assert!(started.elapsed() < Duration::from_millis(400));
    }
}
