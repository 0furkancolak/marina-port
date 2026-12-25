use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};

/// Runs one job at a time on its own thread, so the screen stays responsive.
/// Dropping it asks the job to stop and waits for it, so nothing is left behind.
pub struct Background<T> {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<T>>,
}

impl<T: Send + 'static> Background<T> {
    pub fn new(stop: Arc<AtomicBool>) -> Self {
        Background { stop, thread: None }
    }

    pub fn is_busy(&self) -> bool {
        self.thread.is_some()
    }

    /// Call only when it is not busy.
    pub fn start(&mut self, job: impl FnOnce(&AtomicBool) -> T + Send + 'static) {
        let stop = Arc::clone(&self.stop);
        self.thread = Some(thread::spawn(move || job(&stop)));
    }

    /// The result of the last job, once.
    pub fn take_result(&mut self) -> Option<T> {
        let thread = self.thread.take_if(|thread| thread.is_finished())?;
        // A panic in the thread has already been printed.
        thread.join().ok()
    }
}

impl<T> Drop for Background<T> {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            // The screen that would have shown the result is gone.
            let _ = thread.join();
        }
    }
}
