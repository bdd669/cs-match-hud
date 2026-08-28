#[cfg(windows)]
mod platform {
    use crate::counter_strafing::thread_join::join_with_timeout;
    use crate::counter_strafing::types::{
        InputBinding, RawInputDiagnostics, RawInputEvent, RawInputKind, WheelDirection,
    };
    use crossbeam_channel::{bounded, Receiver, Sender, TrySendError};
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::sync::Mutex;
    use std::sync::{Arc, OnceLock};
    use std::thread::{self, JoinHandle};
    use std::time::Duration;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{GetLastError, HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
    use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
    use windows::Win32::UI::Input::{
        GetRawInputData, RegisterRawInputDevices, HRAWINPUT, RAWINPUT, RAWINPUTDEVICE,
        RAWINPUTHEADER, RIDEV_INPUTSINK, RIDEV_REMOVE, RID_INPUT, RIM_TYPEKEYBOARD, RIM_TYPEMOUSE,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetWindowLongPtrW,
        MsgWaitForMultipleObjectsEx, PeekMessageW, PostMessageW, PostQuitMessage, RegisterClassW,
        SetWindowLongPtrW, TranslateMessage, CS_HREDRAW, CS_VREDRAW, GWLP_USERDATA, MSG,
        MWMO_INPUTAVAILABLE, PM_REMOVE, QS_ALLINPUT, WM_CLOSE, WM_DESTROY, WM_INPUT, WM_QUIT,
        WNDCLASSW, WS_OVERLAPPED,
    };

    const CLASS_NAME: &str = "CSMatchHudRawInput";
    const HID_USAGE_PAGE_GENERIC: u16 = 0x01;
    const HID_USAGE_GENERIC_KEYBOARD: u16 = 0x06;
    const HID_USAGE_GENERIC_MOUSE: u16 = 0x02;

    const RI_MOUSE_LEFT_BUTTON_DOWN: u16 = 0x0001;
    const RI_MOUSE_LEFT_BUTTON_UP: u16 = 0x0002;
    const RI_MOUSE_RIGHT_BUTTON_DOWN: u16 = 0x0004;
    const RI_MOUSE_RIGHT_BUTTON_UP: u16 = 0x0008;
    const RI_MOUSE_MIDDLE_BUTTON_DOWN: u16 = 0x0010;
    const RI_MOUSE_MIDDLE_BUTTON_UP: u16 = 0x0020;
    const RI_MOUSE_BUTTON_4_DOWN: u16 = 0x0040;
    const RI_MOUSE_BUTTON_4_UP: u16 = 0x0080;
    const RI_MOUSE_BUTTON_5_DOWN: u16 = 0x0100;
    const RI_MOUSE_BUTTON_5_UP: u16 = 0x0200;
    const RI_MOUSE_WHEEL: u16 = 0x0400;
    const MOUSE_MOVE_ABSOLUTE: u16 = 0x0001;

    const ERROR_CLASS_ALREADY_EXISTS: u32 = 1410;
    const INPUT_INIT_TIMEOUT: Duration = Duration::from_secs(2);
    const INPUT_INIT_POLL: Duration = Duration::from_millis(5);
    const INPUT_HEALTH_CHECK: Duration = Duration::from_millis(50);
    const INPUT_MSG_WAIT_TIMEOUT_MS: u32 = 50;
    const INPUT_QUEUE_CAPACITY: usize = 65_536;
    const INPUT_STOP_JOIN_TIMEOUT: Duration = Duration::from_millis(400);

    static INPUT_GENERATION: AtomicU64 = AtomicU64::new(0);

    pub fn is_process_elevated() -> bool {
        use windows::Win32::UI::Shell::IsUserAnAdmin;
        unsafe { IsUserAnAdmin().as_bool() }
    }

    pub fn format_input_listener_error(detail: Option<&str>) -> String {
        let detail = detail.unwrap_or("输入监听初始化超时");
        if is_process_elevated() {
            format!(
                "按键监听启动失败：{detail}。请完全退出本软件后重试；若仍失败，可尝试重启电脑。"
            )
        } else {
            format!(
                "按键监听启动失败：{detail}。监听全局按键通常需要管理员权限，请右键「CS 对局 HUD」→「以管理员身份运行」后重试。"
            )
        }
    }

    fn set_init_error(init_error: &Arc<Mutex<Option<String>>>, msg: impl Into<String>) {
        *init_error.lock().unwrap() = Some(msg.into());
    }

    fn stop_listener_thread(
        running: &Arc<AtomicBool>,
        hwnd_slot: &Arc<Mutex<Option<isize>>>,
        handle: Option<JoinHandle<()>>,
    ) {
        running.store(false, Ordering::SeqCst);
        if let Some(hwnd) = *hwnd_slot.lock().unwrap() {
            unsafe {
                let _ = PostMessageW(HWND(hwnd as _), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
        }
        if let Some(handle) = handle {
            let _ = join_with_timeout(handle, INPUT_STOP_JOIN_TIMEOUT);
        }
    }

    static QPC_FREQ: OnceLock<f64> = OnceLock::new();

    pub fn qpc_secs() -> f64 {
        let freq = *QPC_FREQ.get_or_init(|| unsafe {
            let mut f = i64::default();
            let _ = QueryPerformanceFrequency(&mut f);
            f as f64
        });
        unsafe {
            let mut c = i64::default();
            let _ = QueryPerformanceCounter(&mut c);
            c as f64 / freq
        }
    }

    fn wide(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(Some(0)).collect()
    }

    pub struct InputListener {
        running: Arc<AtomicBool>,
        hwnd: Arc<Mutex<Option<isize>>>,
        handle: Option<JoinHandle<()>>,
        rx: Receiver<RawInputEvent>,
        dropped_events: Arc<AtomicU64>,
        diagnostics: InputDiagnosticsHandle,
        mouse_move_enabled: Arc<AtomicBool>,
    }

    #[derive(Clone, Default)]
    pub struct InputDiagnosticsHandle {
        received_events: Arc<AtomicU64>,
        relevant_events: Arc<AtomicU64>,
        last_input_micros: Arc<AtomicU64>,
        queue_peak: Arc<AtomicU64>,
        dropped_events: Arc<AtomicU64>,
    }

    impl InputDiagnosticsHandle {
        pub fn snapshot(&self) -> RawInputDiagnostics {
            let last_input_micros = self.last_input_micros.load(Ordering::Relaxed);
            let now_micros = (qpc_secs().max(0.0) * 1_000_000.0) as u64;
            RawInputDiagnostics {
                received_events: self.received_events.load(Ordering::Relaxed),
                relevant_events: self.relevant_events.load(Ordering::Relaxed),
                dropped_events: self.dropped_events.load(Ordering::Relaxed),
                last_input_age_ms: (last_input_micros != 0)
                    .then(|| now_micros.saturating_sub(last_input_micros) as f64 / 1_000.0),
                queue_peak: self.queue_peak.load(Ordering::Relaxed),
            }
        }
    }

    impl InputListener {
        pub fn start() -> Result<Self, String> {
            let (tx, rx) = bounded(INPUT_QUEUE_CAPACITY);
            let dropped_events = Arc::new(AtomicU64::new(0));
            let diagnostics = InputDiagnosticsHandle {
                dropped_events: Arc::clone(&dropped_events),
                ..Default::default()
            };
            let mouse_move_enabled = Arc::new(AtomicBool::new(false));
            let running = Arc::new(AtomicBool::new(true));
            let ready = Arc::new(AtomicBool::new(false));
            let init_error: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
            let running_flag = Arc::clone(&running);
            let ready_flag = Arc::clone(&ready);
            let init_error_for_thread = Arc::clone(&init_error);
            let dropped_for_thread = Arc::clone(&dropped_events);
            let diagnostics_for_thread = diagnostics.clone();
            let mouse_move_for_thread = Arc::clone(&mouse_move_enabled);
            let hwnd_slot: Arc<Mutex<Option<isize>>> = Arc::new(Mutex::new(None));

            let hwnd_for_thread = Arc::clone(&hwnd_slot);
            let generation = INPUT_GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
            let handle = thread::Builder::new()
                .name("counter-strafing-input".into())
                .spawn(move || {
                    if let Err(e) = run_message_loop(
                        tx,
                        running_flag,
                        ready_flag,
                        hwnd_for_thread,
                        init_error_for_thread,
                        dropped_for_thread,
                        diagnostics_for_thread,
                        mouse_move_for_thread,
                        generation,
                    ) {
                        eprintln!("[counter-strafing] input loop error: {e}");
                    }
                })
                .map_err(|e| format!("启动输入线程失败: {e}"))?;

            let started = std::time::Instant::now();
            while started.elapsed() < INPUT_INIT_TIMEOUT {
                if ready.load(Ordering::SeqCst) {
                    thread::sleep(INPUT_HEALTH_CHECK);
                    if !running.load(Ordering::SeqCst) {
                        let detail = init_error.lock().unwrap().clone();
                        stop_listener_thread(&running, &hwnd_slot, Some(handle));
                        return Err(format_input_listener_error(detail.as_deref()));
                    }
                    return Ok(Self {
                        running,
                        hwnd: hwnd_slot,
                        handle: Some(handle),
                        rx,
                        dropped_events,
                        diagnostics,
                        mouse_move_enabled,
                    });
                }
                if !running.load(Ordering::SeqCst) {
                    break;
                }
                thread::sleep(INPUT_INIT_POLL);
            }

            let detail = init_error.lock().unwrap().clone();
            stop_listener_thread(&running, &hwnd_slot, Some(handle));
            Err(format_input_listener_error(detail.as_deref()))
        }

        pub fn receiver(&self) -> &Receiver<RawInputEvent> {
            &self.rx
        }

        pub fn dropped_counter(&self) -> Arc<AtomicU64> {
            Arc::clone(&self.dropped_events)
        }

        pub fn diagnostics(&self) -> InputDiagnosticsHandle {
            self.diagnostics.clone()
        }

        pub fn set_mouse_move_enabled(&self, enabled: bool) {
            self.mouse_move_enabled.store(enabled, Ordering::Release);
        }

        pub fn request_stop(&mut self) {
            self.running.store(false, Ordering::SeqCst);
            if let Some(hwnd) = *self.hwnd.lock().unwrap() {
                unsafe {
                    let _ = PostMessageW(HWND(hwnd as _), WM_CLOSE, WPARAM(0), LPARAM(0));
                }
            }
        }

        pub fn stop(&mut self) {
            self.request_stop();
            if let Some(handle) = self.handle.take() {
                let _ = join_with_timeout(handle, INPUT_STOP_JOIN_TIMEOUT);
            }
        }
    }

    impl Drop for InputListener {
        fn drop(&mut self) {
            self.stop();
        }
    }

    struct LoopState {
        tx: Sender<RawInputEvent>,
        dropped_events: Arc<AtomicU64>,
        single_input: RAWINPUT,
        diagnostics: InputDiagnosticsHandle,
        mouse_move_enabled: Arc<AtomicBool>,
    }

    impl LoopState {
        fn emit(&self, event: RawInputEvent) {
            if matches!(event.kind, RawInputKind::MouseMove { .. })
                && !self.mouse_move_enabled.load(Ordering::Acquire)
            {
                return;
            }
            self.diagnostics
                .relevant_events
                .fetch_add(1, Ordering::Relaxed);
            self.diagnostics.last_input_micros.store(
                (event.time_secs.max(0.0) * 1_000_000.0) as u64,
                Ordering::Relaxed,
            );
            if let Err(error) = self.tx.try_send(event) {
                if matches!(error, TrySendError::Full(_)) {
                    self.dropped_events.fetch_add(1, Ordering::Relaxed);
                }
            } else {
                self.diagnostics
                    .queue_peak
                    .fetch_max(self.tx.len() as u64, Ordering::Relaxed);
            }
        }
    }

    fn run_message_loop(
        tx: Sender<RawInputEvent>,
        running: Arc<AtomicBool>,
        ready: Arc<AtomicBool>,
        hwnd_slot: Arc<Mutex<Option<isize>>>,
        init_error: Arc<Mutex<Option<String>>>,
        dropped_events: Arc<AtomicU64>,
        diagnostics: InputDiagnosticsHandle,
        mouse_move_enabled: Arc<AtomicBool>,
        generation: u64,
    ) -> Result<(), String> {
        let class_name = wide(CLASS_NAME);
        let hwnd = unsafe {
            let wc = WNDCLASSW {
                lpfnWndProc: Some(wnd_proc),
                hInstance: Default::default(),
                lpszClassName: PCWSTR(class_name.as_ptr()),
                style: CS_HREDRAW | CS_VREDRAW,
                ..Default::default()
            };
            if RegisterClassW(&wc) == 0 {
                let err = GetLastError().0;
                if err != ERROR_CLASS_ALREADY_EXISTS {
                    running.store(false, Ordering::SeqCst);
                    let msg = format!("RegisterClassW 失败: {err}");
                    set_init_error(&init_error, &msg);
                    return Err(msg);
                }
            }

            let hwnd = CreateWindowExW(
                Default::default(),
                PCWSTR(class_name.as_ptr()),
                PCWSTR(wide("CSMatchHudRawInputHidden").as_ptr()),
                WS_OVERLAPPED,
                0,
                0,
                0,
                0,
                None,
                None,
                None,
                None,
            )
            .map_err(|e| {
                running.store(false, Ordering::SeqCst);
                let msg = format!("CreateWindowExW 失败: {e}");
                set_init_error(&init_error, &msg);
                msg
            })?;

            *hwnd_slot.lock().unwrap() = Some(hwnd.0 as isize);

            let state = Box::new(LoopState {
                tx,
                dropped_events,
                single_input: RAWINPUT::default(),
                diagnostics,
                mouse_move_enabled,
            });
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(state) as isize);

            let devices = [
                RAWINPUTDEVICE {
                    usUsagePage: HID_USAGE_PAGE_GENERIC,
                    usUsage: HID_USAGE_GENERIC_KEYBOARD,
                    dwFlags: RIDEV_INPUTSINK,
                    hwndTarget: hwnd,
                },
                RAWINPUTDEVICE {
                    usUsagePage: HID_USAGE_PAGE_GENERIC,
                    usUsage: HID_USAGE_GENERIC_MOUSE,
                    dwFlags: RIDEV_INPUTSINK,
                    hwndTarget: hwnd,
                },
            ];
            RegisterRawInputDevices(&devices, std::mem::size_of::<RAWINPUTDEVICE>() as u32)
                .map_err(|e| {
                    running.store(false, Ordering::SeqCst);
                    let msg = format!("RegisterRawInputDevices 失败: {e}");
                    set_init_error(&init_error, &msg);
                    msg
                })?;

            ready.store(true, Ordering::SeqCst);

            let mut msg = MSG::default();
            while running.load(Ordering::SeqCst) {
                let _ = MsgWaitForMultipleObjectsEx(
                    None,
                    INPUT_MSG_WAIT_TIMEOUT_MS,
                    QS_ALLINPUT,
                    MWMO_INPUTAVAILABLE,
                );
                while running.load(Ordering::SeqCst)
                    && PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool()
                {
                    if msg.message == WM_QUIT {
                        running.store(false, Ordering::SeqCst);
                        break;
                    }
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }

            if super::should_unregister_raw_input(
                generation,
                INPUT_GENERATION.load(Ordering::SeqCst),
            ) {
                unregister_raw_input_devices();
            }

            let raw = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut LoopState;
            if !raw.is_null() {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                drop(Box::from_raw(raw));
            }
            let _ = DestroyWindow(hwnd);
            *hwnd_slot.lock().unwrap() = None;
            hwnd
        };
        let _ = hwnd;
        Ok(())
    }

    fn unregister_raw_input_devices() {
        unsafe {
            let devices = [
                RAWINPUTDEVICE {
                    usUsagePage: HID_USAGE_PAGE_GENERIC,
                    usUsage: HID_USAGE_GENERIC_KEYBOARD,
                    dwFlags: RIDEV_REMOVE,
                    hwndTarget: HWND(std::ptr::null_mut()),
                },
                RAWINPUTDEVICE {
                    usUsagePage: HID_USAGE_PAGE_GENERIC,
                    usUsage: HID_USAGE_GENERIC_MOUSE,
                    dwFlags: RIDEV_REMOVE,
                    hwndTarget: HWND(std::ptr::null_mut()),
                },
            ];
            let _ = RegisterRawInputDevices(&devices, std::mem::size_of::<RAWINPUTDEVICE>() as u32);
        }
    }

    unsafe extern "system" fn wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_INPUT => {
                let state_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut LoopState;
                if !state_ptr.is_null() {
                    let state = &mut *state_ptr;
                    parse_raw_input_from_handle(state, HRAWINPUT(lparam.0 as _));
                }
                // Only foreground RIM_INPUT messages require system cleanup. Background
                // RIM_INPUTSINK messages are already owned by this window.
                if wparam.0 == 0 {
                    DefWindowProcW(hwnd, msg, wparam, lparam)
                } else {
                    LRESULT(0)
                }
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    /// Read the RAWINPUT payload associated with this exact WM_INPUT message once.
    unsafe fn parse_raw_input_from_handle(state: &mut LoopState, hraw: HRAWINPUT) {
        let header_size = std::mem::size_of::<RAWINPUTHEADER>() as u32;
        let mut size = std::mem::size_of::<RAWINPUT>() as u32;
        let read = GetRawInputData(
            hraw,
            RID_INPUT,
            Some((&mut state.single_input as *mut RAWINPUT).cast()),
            &mut size,
            header_size,
        );
        if read == u32::MAX || read == 0 || read < header_size {
            state.dropped_events.fetch_add(1, Ordering::Relaxed);
            return;
        }

        state
            .diagnostics
            .received_events
            .fetch_add(1, Ordering::Relaxed);
        let event_time = qpc_secs();
        state.diagnostics.last_input_micros.store(
            (event_time.max(0.0) * 1_000_000.0) as u64,
            Ordering::Relaxed,
        );
        let batch = parse_raw_input_record(&state.single_input, event_time);
        for event in batch.iter() {
            state.emit(event);
        }
    }

    #[derive(Clone, Copy)]
    struct RawEventBatch {
        events: [Option<RawInputEvent>; 12],
        len: usize,
    }

    impl RawEventBatch {
        fn new() -> Self {
            Self {
                events: [None; 12],
                len: 0,
            }
        }

        fn push(&mut self, event: RawInputEvent) {
            if self.len < self.events.len() {
                self.events[self.len] = Some(event);
                self.len += 1;
            }
        }

        fn iter(&self) -> impl Iterator<Item = RawInputEvent> + '_ {
            self.events[..self.len].iter().flatten().copied()
        }
    }

    unsafe fn parse_raw_input_record(raw: &RAWINPUT, time: f64) -> RawEventBatch {
        let mut events = RawEventBatch::new();
        if raw.header.dwType == RIM_TYPEKEYBOARD.0 as u32 {
            let kb = raw.data.keyboard;
            let is_down = kb.Flags & 0x01 == 0;
            if kb.VKey != 0x00ff {
                events.push(RawInputEvent {
                    kind: RawInputKind::Key {
                        vk: kb.VKey as u16,
                        is_down,
                    },
                    time_secs: time,
                });
            }
            return events;
        }

        if raw.header.dwType == RIM_TYPEMOUSE.0 as u32 {
            let mouse = raw.data.mouse;
            return parse_mouse_record(
                mouse.Anonymous.Anonymous.usButtonFlags,
                mouse.Anonymous.Anonymous.usButtonData,
                mouse.usFlags.0 & MOUSE_MOVE_ABSOLUTE == 0,
                mouse.lLastX,
                mouse.lLastY,
                time,
            );
        }

        events
    }

    fn parse_mouse_record(
        flags: u16,
        button_data: u16,
        relative: bool,
        dx: i32,
        dy: i32,
        time: f64,
    ) -> RawEventBatch {
        let mut events = RawEventBatch::new();
        push_mouse_event(&mut events, flags, RI_MOUSE_LEFT_BUTTON_DOWN, 0, true, time);
        push_mouse_event(
            &mut events,
            flags,
            RI_MOUSE_RIGHT_BUTTON_DOWN,
            1,
            true,
            time,
        );
        push_mouse_event(
            &mut events,
            flags,
            RI_MOUSE_MIDDLE_BUTTON_DOWN,
            2,
            true,
            time,
        );
        push_mouse_event(&mut events, flags, RI_MOUSE_BUTTON_4_DOWN, 3, true, time);
        push_mouse_event(&mut events, flags, RI_MOUSE_BUTTON_5_DOWN, 4, true, time);
        if flags & RI_MOUSE_WHEEL != 0 {
            let delta = button_data as i16;
            if delta != 0 {
                events.push(RawInputEvent {
                    kind: RawInputKind::Wheel {
                        direction: if delta > 0 {
                            WheelDirection::Up
                        } else {
                            WheelDirection::Down
                        },
                    },
                    time_secs: time,
                });
            }
        }
        if relative && (dx != 0 || dy != 0) {
            events.push(RawInputEvent {
                kind: RawInputKind::MouseMove { dx, dy },
                time_secs: time,
            });
        }
        push_mouse_event(&mut events, flags, RI_MOUSE_LEFT_BUTTON_UP, 0, false, time);
        push_mouse_event(&mut events, flags, RI_MOUSE_RIGHT_BUTTON_UP, 1, false, time);
        push_mouse_event(
            &mut events,
            flags,
            RI_MOUSE_MIDDLE_BUTTON_UP,
            2,
            false,
            time,
        );
        push_mouse_event(&mut events, flags, RI_MOUSE_BUTTON_4_UP, 3, false, time);
        push_mouse_event(&mut events, flags, RI_MOUSE_BUTTON_5_UP, 4, false, time);
        events
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn mouse_record_orders_down_wheel_move_and_up_once() {
            let batch = parse_mouse_record(
                RI_MOUSE_LEFT_BUTTON_DOWN | RI_MOUSE_WHEEL | RI_MOUSE_LEFT_BUTTON_UP,
                120,
                true,
                7,
                -3,
                1.0,
            );
            let events: Vec<_> = batch.iter().map(|event| event.kind).collect();
            assert_eq!(
                events,
                vec![
                    RawInputKind::MouseButton {
                        button: 0,
                        is_down: true,
                    },
                    RawInputKind::Wheel {
                        direction: WheelDirection::Up,
                    },
                    RawInputKind::MouseMove { dx: 7, dy: -3 },
                    RawInputKind::MouseButton {
                        button: 0,
                        is_down: false,
                    },
                ]
            );
        }

        #[test]
        fn mouse_move_interest_filters_only_relative_motion() {
            let (tx, rx) = bounded(4);
            let dropped_events = Arc::new(AtomicU64::new(0));
            let mouse_move_enabled = Arc::new(AtomicBool::new(false));
            let state = LoopState {
                tx,
                dropped_events,
                single_input: RAWINPUT::default(),
                diagnostics: InputDiagnosticsHandle::default(),
                mouse_move_enabled: Arc::clone(&mouse_move_enabled),
            };

            state.emit(RawInputEvent {
                kind: RawInputKind::MouseMove { dx: 3, dy: -2 },
                time_secs: 1.0,
            });
            assert!(rx.try_recv().is_err());

            state.emit(RawInputEvent {
                kind: RawInputKind::MouseButton {
                    button: 0,
                    is_down: true,
                },
                time_secs: 1.1,
            });
            assert!(matches!(
                rx.try_recv().map(|event| event.kind),
                Ok(RawInputKind::MouseButton {
                    button: 0,
                    is_down: true
                })
            ));

            mouse_move_enabled.store(true, Ordering::Release);
            state.emit(RawInputEvent {
                kind: RawInputKind::MouseMove { dx: 4, dy: 1 },
                time_secs: 1.2,
            });
            assert!(matches!(
                rx.try_recv().map(|event| event.kind),
                Ok(RawInputKind::MouseMove { dx: 4, dy: 1 })
            ));
        }
    }

    fn mouse_button_vk(button: u8) -> Option<i32> {
        Some(match button {
            0 => 0x01, // VK_LBUTTON
            1 => 0x02, // VK_RBUTTON
            2 => 0x04, // VK_MBUTTON
            3 => 0x05, // VK_XBUTTON1
            4 => 0x06, // VK_XBUTTON2
            _ => return None,
        })
    }

    fn is_vk_pressed(vk: i32) -> bool {
        unsafe { GetAsyncKeyState(vk) as u16 & 0x8000 != 0 }
    }

    /// 查询绑定键在系统层面的实际按下状态（用于漏 UP 时的兜底校正）。
    pub fn is_binding_physically_pressed(binding: &InputBinding) -> bool {
        match binding {
            InputBinding::Keyboard { vk, .. } => is_vk_pressed(*vk as i32),
            InputBinding::Mouse { button, .. } => {
                mouse_button_vk(*button).map(is_vk_pressed).unwrap_or(false)
            }
            InputBinding::Wheel { .. } | InputBinding::Disabled { .. } => false,
        }
    }

    fn push_mouse_event(
        out: &mut RawEventBatch,
        flags: u16,
        flag: u16,
        button: u8,
        is_down: bool,
        time: f64,
    ) {
        if flags & flag != 0 {
            out.push(RawInputEvent {
                kind: RawInputKind::MouseButton { button, is_down },
                time_secs: time,
            });
        }
    }

    #[derive(Debug, Clone, Copy)]
    pub struct ScreenRect {
        pub x: i32,
        pub y: i32,
        pub width: i32,
        pub height: i32,
    }

    pub fn resolve_hud_target_rect() -> ScreenRect {
        primary_monitor_rect().unwrap_or(ScreenRect {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        })
    }

    fn primary_monitor_rect() -> Option<ScreenRect> {
        unsafe {
            use windows::Win32::UI::WindowsAndMessaging::{
                GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN,
            };
            Some(ScreenRect {
                x: 0,
                y: 0,
                width: GetSystemMetrics(SM_CXSCREEN),
                height: GetSystemMetrics(SM_CYSCREEN),
            })
        }
    }

    #[allow(dead_code)]
    pub fn apply_click_through_styles(_hwnd: isize) {}
}

#[cfg(not(windows))]
mod platform {
    use crate::counter_strafing::types::{InputBinding, RawInputDiagnostics, RawInputEvent};
    use crossbeam_channel::Receiver;
    use std::sync::atomic::AtomicU64;
    use std::sync::Arc;

    pub fn qpc_secs() -> f64 {
        0.0
    }

    pub fn is_process_elevated() -> bool {
        false
    }

    pub fn format_input_listener_error(detail: Option<&str>) -> String {
        let detail = detail.unwrap_or("输入监听初始化超时");
        format!("按键监听启动失败：{detail}。急停采集仅支持 Windows。")
    }

    pub struct InputListener;

    #[derive(Clone, Default)]
    pub struct InputDiagnosticsHandle;

    impl InputDiagnosticsHandle {
        pub fn snapshot(&self) -> RawInputDiagnostics {
            RawInputDiagnostics::default()
        }
    }

    impl InputListener {
        pub fn start() -> Result<Self, String> {
            Err(format_input_listener_error(Some("急停采集仅支持 Windows")))
        }

        pub fn receiver(&self) -> &Receiver<RawInputEvent> {
            unimplemented!()
        }

        pub fn dropped_counter(&self) -> Arc<AtomicU64> {
            Arc::new(AtomicU64::new(0))
        }

        pub fn diagnostics(&self) -> InputDiagnosticsHandle {
            InputDiagnosticsHandle
        }

        pub fn set_mouse_move_enabled(&self, _enabled: bool) {}

        pub fn request_stop(&mut self) {}

        pub fn stop(&mut self) {}
    }

    #[derive(Debug, Clone, Copy)]
    pub struct ScreenRect {
        pub x: i32,
        pub y: i32,
        pub width: i32,
        pub height: i32,
    }

    pub fn resolve_hud_target_rect() -> ScreenRect {
        ScreenRect {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        }
    }

    pub fn apply_click_through_styles(_hwnd: isize) {}

    pub fn is_binding_physically_pressed(_binding: &InputBinding) -> bool {
        false
    }
}

pub use platform::*;

pub fn should_unregister_raw_input(listener_generation: u64, current_generation: u64) -> bool {
    listener_generation != 0 && listener_generation == current_generation
}

#[cfg(test)]
mod tests {
    use super::should_unregister_raw_input;

    #[test]
    fn unregisters_only_the_active_listener_generation() {
        assert!(should_unregister_raw_input(3, 3));
        assert!(!should_unregister_raw_input(3, 4));
        assert!(!should_unregister_raw_input(0, 0));
    }
}
