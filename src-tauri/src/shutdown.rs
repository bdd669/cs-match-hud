use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

static APP_SHUTTING_DOWN: AtomicBool = AtomicBool::new(false);
static HARD_EXIT_SCHEDULED: AtomicBool = AtomicBool::new(false);

const HARD_EXIT_GRACE: Duration = Duration::from_secs(4);

pub fn begin_app_shutdown() -> bool {
    !APP_SHUTTING_DOWN.swap(true, Ordering::SeqCst)
}

pub fn is_app_shutting_down() -> bool {
    APP_SHUTTING_DOWN.load(Ordering::Relaxed)
}

/// If graceful Tauri exit hangs on a stuck thread, still kill this process.
pub fn schedule_forced_process_exit() {
    if HARD_EXIT_SCHEDULED.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::Builder::new()
        .name("forced-process-exit".into())
        .spawn(|| {
            std::thread::sleep(HARD_EXIT_GRACE);
            std::process::exit(0);
        })
        .ok();
}

pub fn force_process_exit() -> ! {
    std::process::exit(0);
}
