//! Opt-in, report-only FSEvents adapter. Reconcile after coalescing, overflow or read failure.
use super::{
    tree,
    unix::{inspect_file, Service},
};
use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc, Arc,
    },
    thread,
    time::{Duration, Instant},
};

#[derive(Default)]
pub(crate) struct Health {
    requested: AtomicBool,
    ready: AtomicBool,
    gaps: AtomicU64,
    covered: AtomicU64,
    drops: AtomicU64,
}
impl Health {
    pub(crate) fn status(&self) -> (bool, &'static str, u64) {
        let requested = self.requested.load(Ordering::Acquire);
        let healthy = self.ready.load(Ordering::Acquire)
            && self.gaps.load(Ordering::Acquire) == self.covered.load(Ordering::Acquire);
        (
            requested,
            if !requested {
                "disabled"
            } else if healthy {
                "ready"
            } else {
                "degraded"
            },
            self.drops.load(Ordering::Relaxed),
        )
    }
    fn lost(&self) {
        self.drops.fetch_add(1, Ordering::Relaxed);
        self.gaps.fetch_add(1, Ordering::Release);
    }
}

fn enqueue(tx: &mpsc::SyncSender<PathBuf>, path: PathBuf, health: &Health) {
    if tx.try_send(path).is_err() {
        health.lost();
    }
}

pub(crate) struct Monitor {
    subscription: Option<RecommendedWatcher>,
    stop: Arc<AtomicBool>,
    thread: Option<thread::JoinHandle<()>>,
}
impl Drop for Monitor {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        self.subscription.take();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

pub(crate) fn start(s: Service, runtime: &Path) -> Option<Monitor> {
    let health = s.monitor.clone();
    health.requested.store(true, Ordering::Release);
    health.gaps.store(1, Ordering::Release);
    let root = s.root.as_ref()?.clone();
    let ignored = runtime.canonicalize().ok()?;
    let (tx, rx) = mpsc::sync_channel::<PathBuf>(2048);
    let cb = health.clone();
    let mut watcher = notify::recommended_watcher(move |event: notify::Result<Event>| {
        let Ok(event) = event else {
            cb.lost();
            return;
        };
        if event.need_rescan() {
            cb.lost();
        }
        if !matches!(
            event.kind,
            EventKind::Create(_) | EventKind::Modify(_) | EventKind::Any
        ) {
            return;
        }
        for path in event.paths {
            if !path.starts_with(&ignored) {
                enqueue(&tx, path, &cb);
            }
        }
    })
    .ok()?;
    watcher.watch(root.path(), RecursiveMode::Recursive).ok()?;
    let stop = Arc::new(AtomicBool::new(false));
    let stopped = stop.clone();
    let thread = thread::spawn(move || {
        let mut next_retry = Instant::now();
        let mut retry_delay = Duration::from_secs(1);
        while !stopped.load(Ordering::Acquire) {
            let epoch = health.gaps.load(Ordering::Acquire);
            if epoch != health.covered.load(Ordering::Acquire) && Instant::now() >= next_retry {
                if tree::reconcile(&s, &stopped) {
                    health.covered.store(epoch, Ordering::Release);
                    health.ready.store(true, Ordering::Release);
                    retry_delay = Duration::from_secs(1);
                } else {
                    retry_delay = (retry_delay * 2).min(Duration::from_secs(300));
                }
                next_retry = Instant::now() + retry_delay;
            }
            let first = match rx.recv_timeout(Duration::from_millis(200)) {
                Ok(path) => path,
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
                Err(_) => break,
            };
            let mut paths = HashSet::from([first]);
            paths.extend(rx.try_iter().take(255));
            for path in paths {
                if stopped.load(Ordering::Acquire) {
                    break;
                }
                let Ok(relative) = path.strip_prefix(root.path()) else {
                    health.lost();
                    continue;
                };
                match std::fs::symlink_metadata(&path) {
                    Ok(m) if m.is_dir() => {
                        health.gaps.fetch_add(1, Ordering::Release);
                    }
                    Ok(m) if m.is_file() => {
                        let outcome = (|| {
                            let file = anton::local_service::open_relative(&root, relative).ok()?;
                            let defs = anton::definitions::active_snapshot().ok()?;
                            let (_, r) = inspect_file(&s, file, &defs, relative).ok()?;
                            r.complete.then_some(())
                        })();
                        if outcome.is_none() {
                            health.gaps.fetch_add(1, Ordering::Release);
                        }
                    }
                    Err(e) if e.kind() != std::io::ErrorKind::NotFound => health.lost(),
                    _ => (),
                }
            }
        }
        health.ready.store(false, Ordering::Release);
    });
    Some(Monitor {
        subscription: Some(watcher),
        stop,
        thread: Some(thread),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn full_monitor_queue_invalidates_ready_coverage() {
        let h = Health::default();
        h.requested.store(true, Ordering::Release);
        h.ready.store(true, Ordering::Release);
        let (tx, rx) = mpsc::sync_channel(1);
        enqueue(&tx, "first".into(), &h);
        assert_eq!(h.status(), (true, "ready", 0));
        enqueue(&tx, "second".into(), &h);
        assert_eq!(h.status(), (true, "degraded", 1));
        assert_eq!(rx.recv().unwrap(), PathBuf::from("first"));
        assert_eq!(h.status(), (true, "degraded", 1));
    }
}
