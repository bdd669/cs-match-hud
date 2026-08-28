use std::path::Path;
use std::sync::OnceLock;
use std::time::Duration;

const SINGLE_INSTANCE_MUTEX_NAME: &str = "Local\\com.csmatchhud.desktop.single-instance";
const RELAUNCH_ARG: &str = "--relaunch";
const EXISTING_INSTANCE_WAIT: Duration = Duration::from_secs(5);
const PROCESS_EXIT_WAIT: Duration = Duration::from_secs(3);

#[cfg(windows)]
static SINGLE_INSTANCE_MUTEX: OnceLock<isize> = OnceLock::new();

pub fn relaunch_cli_arg() -> &'static str {
    RELAUNCH_ARG
}

pub fn ensure_single_instance() {
    #[cfg(windows)]
    platform::ensure_single_instance();
}

pub fn is_app_executable_path(path: &Path, current_exe: &Path) -> bool {
    let Some(expected) = current_exe.file_name() else {
        return false;
    };
    path.file_name()
        .is_some_and(|name| name.eq_ignore_ascii_case(expected))
}

pub fn is_main_window_title(title: &str) -> bool {
    let title = title.trim();
    title.contains("CS 对局 HUD") || title.contains("CS Match HUD")
}

#[cfg(windows)]
fn is_relaunch_request() -> bool {
    std::env::args().any(|argument| argument == RELAUNCH_ARG)
}

#[cfg(windows)]
mod platform {
    use super::{
        is_app_executable_path, is_main_window_title, is_relaunch_request, EXISTING_INSTANCE_WAIT,
        PROCESS_EXIT_WAIT, SINGLE_INSTANCE_MUTEX, SINGLE_INSTANCE_MUTEX_NAME,
    };
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::path::PathBuf;
    use std::time::{Duration, Instant};
    use windows::core::{PCWSTR, PWSTR};
    use windows::Win32::Foundation::{
        CloseHandle, GetLastError, BOOL, ERROR_ALREADY_EXISTS, HANDLE, HWND, LPARAM,
    };
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    use windows::Win32::System::Threading::{
        AttachThreadInput, CreateMutexW, GetCurrentThreadId, OpenProcess,
        QueryFullProcessImageNameW, TerminateProcess, WaitForSingleObject, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        AllowSetForegroundWindow, BringWindowToTop, EnumWindows, GetWindowTextW,
        GetWindowThreadProcessId, IsIconic, IsWindowVisible, SetForegroundWindow, ShowWindow,
        SW_RESTORE, SW_SHOW,
    };

    struct ProcessEntry {
        pid: u32,
        parent_pid: u32,
        exe_path: Option<PathBuf>,
    }

    pub fn ensure_single_instance() {
        let Ok(current_exe) = std::env::current_exe() else {
            return;
        };
        let relaunch = is_relaunch_request();
        let Some((mut mutex, existed)) = create_mutex() else {
            eprintln!("[instance] failed to create single-instance mutex");
            return;
        };

        if existed {
            if !relaunch && activate_existing_window(&current_exe) {
                unsafe {
                    let _ = CloseHandle(mutex);
                }
                std::process::exit(0);
            }

            wait_for_other_instances(&current_exe, relaunch);

            if !relaunch && activate_existing_window(&current_exe) {
                unsafe {
                    let _ = CloseHandle(mutex);
                }
                std::process::exit(0);
            }

            terminate_other_app_processes(&current_exe);
            wait_until_other_instances_exit(&current_exe, PROCESS_EXIT_WAIT);
            unsafe {
                let _ = CloseHandle(mutex);
            }
            let Some((recreated, existed)) = create_mutex() else {
                std::process::exit(0);
            };
            if existed {
                unsafe {
                    let _ = CloseHandle(recreated);
                }
                std::process::exit(0);
            }
            mutex = recreated;
        }

        keep_mutex(mutex);
        terminate_other_app_processes(&current_exe);
    }

    fn create_mutex() -> Option<(HANDLE, bool)> {
        let name = wide(SINGLE_INSTANCE_MUTEX_NAME);
        unsafe {
            let handle = CreateMutexW(None, false, PCWSTR(name.as_ptr())).ok()?;
            let existed = GetLastError() == ERROR_ALREADY_EXISTS;
            Some((handle, existed))
        }
    }

    fn keep_mutex(handle: HANDLE) {
        let _ = SINGLE_INSTANCE_MUTEX.set(handle.0 as isize);
    }

    fn wait_for_other_instances(current_exe: &std::path::Path, relaunch: bool) {
        let deadline = Instant::now() + EXISTING_INSTANCE_WAIT;
        while Instant::now() < deadline {
            if !relaunch && activate_existing_window(current_exe) {
                std::process::exit(0);
            }
            if leftover_app_pids(current_exe).is_empty() {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    fn wait_until_other_instances_exit(current_exe: &std::path::Path, timeout: Duration) {
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            if leftover_app_pids(current_exe).is_empty() {
                return;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    fn leftover_app_pids(current_exe: &std::path::Path) -> Vec<u32> {
        let self_pid = std::process::id();
        snapshot_processes()
            .into_iter()
            .filter(|process| {
                process.pid != self_pid
                    && process
                        .exe_path
                        .as_deref()
                        .is_some_and(|path| is_app_executable_path(path, current_exe))
            })
            .map(|process| process.pid)
            .collect()
    }

    fn terminate_other_app_processes(current_exe: &std::path::Path) {
        let self_pid = std::process::id();
        let processes = snapshot_processes();
        let leftover: Vec<u32> = processes
            .iter()
            .filter(|process| {
                process.pid != self_pid
                    && process
                        .exe_path
                        .as_deref()
                        .is_some_and(|path| is_app_executable_path(path, current_exe))
            })
            .map(|process| process.pid)
            .collect();

        for pid in leftover {
            let mut tree = descendant_pids(pid, &processes);
            tree.push(pid);
            tree.sort_unstable();
            tree.dedup();
            for child in tree.into_iter().rev() {
                if child != self_pid {
                    terminate_pid(child);
                }
            }
        }
    }

    fn snapshot_processes() -> Vec<ProcessEntry> {
        unsafe {
            let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
                return Vec::new();
            };
            let mut entry = PROCESSENTRY32W {
                dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
                ..Default::default()
            };
            let mut processes = Vec::new();
            if Process32FirstW(snapshot, &mut entry).is_ok() {
                loop {
                    let pid = entry.th32ProcessID;
                    processes.push(ProcessEntry {
                        pid,
                        parent_pid: entry.th32ParentProcessID,
                        exe_path: process_image_path(pid).or_else(|| exe_name_from_entry(&entry)),
                    });
                    if Process32NextW(snapshot, &mut entry).is_err() {
                        break;
                    }
                }
            }
            let _ = CloseHandle(snapshot);
            processes
        }
    }

    fn exe_name_from_entry(entry: &PROCESSENTRY32W) -> Option<PathBuf> {
        let len = entry
            .szExeFile
            .iter()
            .position(|unit| *unit == 0)
            .unwrap_or(entry.szExeFile.len());
        let name = String::from_utf16_lossy(&entry.szExeFile[..len]);
        if name.is_empty() {
            None
        } else {
            Some(PathBuf::from(name))
        }
    }

    fn descendant_pids(root: u32, processes: &[ProcessEntry]) -> Vec<u32> {
        let mut result = Vec::new();
        let mut stack = vec![root];
        while let Some(parent) = stack.pop() {
            for process in processes {
                if process.parent_pid == parent && process.pid != parent && process.pid != 0 {
                    if !result.contains(&process.pid) {
                        result.push(process.pid);
                        stack.push(process.pid);
                    }
                }
            }
        }
        result
    }

    fn process_image_path(pid: u32) -> Option<PathBuf> {
        unsafe {
            let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
            let mut buffer = [0u16; 32768];
            let mut size = buffer.len() as u32;
            let ok = QueryFullProcessImageNameW(
                process,
                PROCESS_NAME_WIN32,
                PWSTR(buffer.as_mut_ptr()),
                &mut size,
            )
            .is_ok();
            let _ = CloseHandle(process);
            if !ok {
                return None;
            }
            Some(PathBuf::from(String::from_utf16_lossy(
                &buffer[..size as usize],
            )))
        }
    }

    fn terminate_pid(pid: u32) {
        unsafe {
            let Ok(process) = OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, false, pid)
            else {
                return;
            };
            let _ = TerminateProcess(process, 1);
            let _ = WaitForSingleObject(process, PROCESS_EXIT_WAIT.as_millis() as u32);
            let _ = CloseHandle(process);
        }
    }

    fn activate_existing_window(current_exe: &std::path::Path) -> bool {
        let Some(hwnd) = find_existing_main_window(current_exe) else {
            return false;
        };
        unsafe {
            let mut pid = 0u32;
            let thread_id = GetWindowThreadProcessId(hwnd, Some(&mut pid));
            let _ = AllowSetForegroundWindow(pid);
            if IsIconic(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            } else {
                let _ = ShowWindow(hwnd, SW_SHOW);
            }
            let current_thread = GetCurrentThreadId();
            let attached = thread_id != 0
                && current_thread != thread_id
                && AttachThreadInput(current_thread, thread_id, true).as_bool();
            let _ = BringWindowToTop(hwnd);
            let _ = SetForegroundWindow(hwnd);
            if attached {
                let _ = AttachThreadInput(current_thread, thread_id, false);
            }
        }
        true
    }

    struct WindowSearch<'a> {
        self_pid: u32,
        current_exe: &'a std::path::Path,
        preferred: Option<HWND>,
        fallback: Option<HWND>,
    }

    fn find_existing_main_window(current_exe: &std::path::Path) -> Option<HWND> {
        let mut search = WindowSearch {
            self_pid: std::process::id(),
            current_exe,
            preferred: None,
            fallback: None,
        };
        unsafe {
            let _ = EnumWindows(
                Some(enum_windows_proc),
                LPARAM(&mut search as *mut _ as isize),
            );
        }
        search.preferred.or(search.fallback)
    }

    unsafe extern "system" fn enum_windows_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let search = &mut *(lparam.0 as *mut WindowSearch<'_>);
        if search.preferred.is_some() {
            return BOOL(0);
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 || pid == search.self_pid {
            return BOOL(1);
        }
        let Some(path) = process_image_path(pid) else {
            return BOOL(1);
        };
        if !is_app_executable_path(&path, search.current_exe) {
            return BOOL(1);
        }
        let mut title = [0u16; 512];
        let len = GetWindowTextW(hwnd, &mut title).max(0) as usize;
        let title = String::from_utf16_lossy(&title[..len]);
        if is_main_window_title(&title) {
            search.preferred = Some(hwnd);
            return BOOL(0);
        }
        if search.fallback.is_none() && IsWindowVisible(hwnd).as_bool() {
            search.fallback = Some(hwnd);
        }
        BOOL(1)
    }

    fn wide(value: &str) -> Vec<u16> {
        OsStr::new(value)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn matches_same_executable_file_name() {
        let current = Path::new(r"C:\Apps\CS 对局 HUD\cs-match-hud.exe");
        assert!(is_app_executable_path(
            Path::new(r"E:\old\cs-match-hud.exe"),
            current
        ));
        assert!(is_app_executable_path(
            Path::new(r"C:\Apps\CS 对局 HUD\CS-Match-HUD.EXE"),
            current
        ));
        assert!(!is_app_executable_path(
            Path::new(r"C:\Apps\msedgewebview2.exe"),
            current
        ));
    }

    #[test]
    fn matches_main_window_titles() {
        assert!(is_main_window_title("CS 对局 HUD - By 小淳 v1.0.0"));
        assert!(is_main_window_title("CS Match HUD - By 小淳 v1.0.0"));
        assert!(!is_main_window_title("Counter-Strike 2"));
    }
}
