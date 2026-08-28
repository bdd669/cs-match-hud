use std::sync::mpsc;
use std::sync::{Mutex, MutexGuard, TryLockError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

/// Join a thread, but never block longer than `timeout`.
///
/// If the thread is still running when the deadline hits, a helper thread is
/// left waiting on the original join so the caller can continue. That helper
/// exits once the original thread finishes.
pub fn join_with_timeout(handle: JoinHandle<()>, timeout: Duration) -> bool {
    if handle.is_finished() {
        let _ = handle.join();
        return true;
    }
    let (tx, rx) = mpsc::sync_channel(1);
    thread::spawn(move || {
        let _ = handle.join();
        let _ = tx.send(());
    });
    rx.recv_timeout(timeout).is_ok()
}

/// Acquire a mutex, but never block longer than `timeout`.
pub fn lock_with_timeout<'a, T>(
    mutex: &'a Mutex<T>,
    timeout: Duration,
    slice: Duration,
) -> Option<MutexGuard<'a, T>> {
    let deadline = Instant::now() + timeout;
    loop {
        match mutex.try_lock() {
            Ok(guard) => return Some(guard),
            Err(TryLockError::Poisoned(poisoned)) => return Some(poisoned.into_inner()),
            Err(TryLockError::WouldBlock) => {
                if Instant::now() >= deadline {
                    return None;
                }
                thread::sleep(slice);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[test]
    fn join_with_timeout_returns_true_when_the_thread_exits() {
        let handle = thread::spawn(|| {});
        assert!(join_with_timeout(handle, Duration::from_millis(200)));
    }

    #[test]
    fn join_with_timeout_returns_false_without_waiting_for_a_stuck_thread() {
        let block = Arc::new(Mutex::new(()));
        let guard = block.lock().unwrap();
        let block_for_thread = Arc::clone(&block);
        let handle = thread::spawn(move || {
            drop(block_for_thread.lock().unwrap());
        });
        let started = std::time::Instant::now();
        assert!(!join_with_timeout(handle, Duration::from_millis(40)));
        assert!(started.elapsed() < Duration::from_millis(200));
        drop(guard);
    }

    #[test]
    fn lock_with_timeout_returns_none_without_waiting_for_a_held_mutex() {
        let mutex = Mutex::new(1);
        let guard = mutex.lock().unwrap();
        let started = Instant::now();
        assert!(
            lock_with_timeout(&mutex, Duration::from_millis(30), Duration::from_millis(5))
                .is_none()
        );
        assert!(started.elapsed() < Duration::from_millis(200));
        drop(guard);
        assert!(
            lock_with_timeout(&mutex, Duration::from_millis(30), Duration::from_millis(5))
                .is_some()
        );
    }
}
