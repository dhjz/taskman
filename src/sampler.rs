use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use argus_core::disk_process::DiskQuery;
use argus_core::meta::MetaStore;
use argus_core::{Collector, Snapshot};

pub const HISTORY_LEN: usize = 60;

#[derive(Debug, Clone, Default)]
pub struct PerfHistory {
    pub cpu: VecDeque<f32>,
    pub cpu_kernel: VecDeque<f32>,
    pub mem_pct: VecDeque<f32>,
    pub disk_active: Vec<VecDeque<f32>>,
    pub disk_read: Vec<VecDeque<f32>>,
    pub disk_write: Vec<VecDeque<f32>>,
    pub net_rx: Vec<VecDeque<f32>>,
    pub net_tx: Vec<VecDeque<f32>>,
    pub gpu_util: Vec<VecDeque<f32>>,
}

impl PerfHistory {
    fn push_capped(q: &mut VecDeque<f32>, v: f32) {
        if q.len() >= HISTORY_LEN {
            q.pop_front();
        }
        q.push_back(if v.is_finite() { v.max(0.0) } else { 0.0 });
    }

    pub fn record(&mut self, snap: &Snapshot) {
        Self::push_capped(&mut self.cpu, snap.system.cpu.clamp(0.0, 100.0));
        Self::push_capped(&mut self.cpu_kernel, snap.system.cpu_kernel.clamp(0.0, 100.0));
        let mem_pct = if snap.system.mem_total > 0 {
            (snap.system.mem_used as f64 / snap.system.mem_total as f64 * 100.0) as f32
        } else {
            0.0
        };
        Self::push_capped(&mut self.mem_pct, mem_pct.clamp(0.0, 100.0));

        self.disk_active
            .resize_with(snap.hardware.disks.len(), VecDeque::new);
        self.disk_read
            .resize_with(snap.hardware.disks.len(), VecDeque::new);
        self.disk_write
            .resize_with(snap.hardware.disks.len(), VecDeque::new);
        for (i, d) in snap.hardware.disks.iter().enumerate() {
            Self::push_capped(
                &mut self.disk_active[i],
                d.active.unwrap_or(0.0).clamp(0.0, 100.0),
            );
            Self::push_capped(&mut self.disk_read[i], d.read.unwrap_or(0) as f32);
            Self::push_capped(&mut self.disk_write[i], d.write.unwrap_or(0) as f32);
        }

        self.net_rx
            .resize_with(snap.hardware.nics.len(), VecDeque::new);
        self.net_tx
            .resize_with(snap.hardware.nics.len(), VecDeque::new);
        for (i, n) in snap.hardware.nics.iter().enumerate() {
            Self::push_capped(&mut self.net_rx[i], n.rx as f32);
            Self::push_capped(&mut self.net_tx[i], n.tx as f32);
        }

        self.gpu_util
            .resize_with(snap.hardware.gpus.len(), VecDeque::new);
        for (i, g) in snap.hardware.gpus.iter().enumerate() {
            Self::push_capped(&mut self.gpu_util[i], g.util.clamp(0.0, 100.0));
        }
    }
}

pub struct SampleControl {
    pub interval_ms: AtomicU64,
    pub paused: AtomicBool,
    pub hidden: AtomicBool,
    pub trim_requested: AtomicBool,
    pub stop: AtomicBool,
}

impl SampleControl {
    pub fn new(interval_ms: u64) -> Self {
        Self {
            interval_ms: AtomicU64::new(interval_ms.clamp(250, 10_000)),
            paused: AtomicBool::new(false),
            hidden: AtomicBool::new(false),
            trim_requested: AtomicBool::new(false),
            stop: AtomicBool::new(false),
        }
    }
}

pub struct SamplerHandle {
    pub ctrl: Arc<SampleControl>,
    pub meta: Arc<MetaStore>,
    kick_tx: mpsc::Sender<bool>,
    /// Bounded 1-slot buffer keeping only the newest snapshot (O(1) memory).
    latest: Arc<Mutex<Option<Arc<Snapshot>>>>,
    _thread: Option<std::thread::JoinHandle<()>>,
}

impl SamplerHandle {
    pub fn spawn(interval_ms: u64, waker: cpui::Waker) -> Self {
        let ctrl = Arc::new(SampleControl::new(interval_ms));
        let meta = MetaStore::new();
        let (kick_tx, kick_rx) = mpsc::channel::<bool>();
        let latest: Arc<Mutex<Option<Arc<Snapshot>>>> = Arc::new(Mutex::new(None));

        let ctrl_t = ctrl.clone();
        let meta_t = meta.clone();
        let latest_t = latest.clone();

        let handle = std::thread::Builder::new()
            .name("taskman-sampler".into())
            .spawn(move || {
                let elevated = argus_core::privilege::is_elevated();
                if elevated {
                    let _ = argus_core::privilege::enable_debug_privilege();
                }

                let mut collector = Collector::for_task_manager(meta_t);
                if elevated {
                    let _ = collector.enable_process_network("TaskMan.ProcessNet.ETW");
                }

                // Best-effort per-process disk I/O tracker (works cleanly when elevated).
                let mut disk_query = elevated.then(DiskQuery::default);
                let mut prev_disk: Option<(std::collections::HashMap<(u32, i64), (u64, u64)>, Instant)> =
                    None;
                let mut last_sweep = Instant::now();
                let mut hidden_trimmed = false;

                // Prime and send first snapshot promptly.
                let mut first = collector.sample();
                enrich_disk_rates(&mut first, &mut disk_query, &mut prev_disk);
                if let Ok(mut slot) = latest_t.lock() {
                    *slot = Some(Arc::new(first));
                }
                waker.wake();

                while !ctrl_t.stop.load(Ordering::Relaxed) {
                    let is_hidden = ctrl_t.hidden.load(Ordering::Relaxed);
                    let refresh_requested = if is_hidden {
                        if !hidden_trimmed {
                            match kick_rx.recv_timeout(Duration::from_secs(30)) {
                                Ok(refresh) => refresh,
                                Err(mpsc::RecvTimeoutError::Timeout) => {
                                    if ctrl_t.stop.load(Ordering::Relaxed) {
                                        break;
                                    }
                                    if ctrl_t.hidden.load(Ordering::Relaxed) {
                                        hidden_trimmed = true;
                                        prev_disk = None;
                                        if let Ok(mut slot) = latest_t.lock() {
                                            *slot = None;
                                        }
                                        argus_core::services::sweep_caches();
                                        ctrl_t.trim_requested.store(true, Ordering::Release);
                                        waker.wake();
                                    }
                                    continue;
                                }
                                Err(mpsc::RecvTimeoutError::Disconnected) => break,
                            }
                        } else {
                            // After 30s hidden trim, block without polling so working set stays low.
                            match kick_rx.recv() {
                                Ok(refresh) => refresh,
                                Err(_) => break,
                            }
                        }
                    } else {
                        hidden_trimmed = false;
                        let is_paused = ctrl_t.paused.load(Ordering::Relaxed);
                        let wait = if is_paused {
                            Duration::from_secs(5)
                        } else {
                            Duration::from_millis(
                                ctrl_t.interval_ms.load(Ordering::Relaxed).clamp(250, 10_000),
                            )
                        };
                        match kick_rx.recv_timeout(wait) {
                            Ok(refresh) => refresh,
                            Err(mpsc::RecvTimeoutError::Timeout) => false,
                            Err(mpsc::RecvTimeoutError::Disconnected) => break,
                        }
                    };

                    if ctrl_t.stop.load(Ordering::Relaxed) {
                        break;
                    }
                    // Periodically sweep unused argus-core caches to keep memory flat over long runs.
                    if !ctrl_t.hidden.load(Ordering::Relaxed)
                        && last_sweep.elapsed() >= Duration::from_secs(60)
                    {
                        last_sweep = Instant::now();
                        argus_core::services::sweep_caches();
                    }
                    // When hidden or paused and not explicitly refreshed, skip collection.
                    if ctrl_t.hidden.load(Ordering::Relaxed) && !refresh_requested {
                        continue;
                    }
                    if ctrl_t.paused.load(Ordering::Relaxed) && !refresh_requested {
                        continue;
                    }

                    let mut snap = collector.sample();
                    enrich_disk_rates(&mut snap, &mut disk_query, &mut prev_disk);
                    if let Ok(mut slot) = latest_t.lock() {
                        *slot = Some(Arc::new(snap));
                    }
                    waker.wake();
                }
            })
            .ok();

        Self {
            ctrl,
            meta,
            kick_tx,
            latest,
            _thread: handle,
        }
    }

    pub fn set_interval_ms(&self, ms: u64) {
        self.ctrl.interval_ms.store(ms.clamp(250, 10_000), Ordering::Relaxed);
    }

    pub fn set_paused(&self, paused: bool) {
        self.ctrl.paused.store(paused, Ordering::Relaxed);
    }

    pub fn set_hidden(&self, hidden: bool) {
        let prev = self.ctrl.hidden.swap(hidden, Ordering::Relaxed);
        if !hidden {
            self.ctrl.trim_requested.store(false, Ordering::Relaxed);
        }
        if prev != hidden {
            let _ = self.kick_tx.send(false);
        }
    }

    pub fn take_trim_requested(&self) -> bool {
        self.ctrl.trim_requested.swap(false, Ordering::AcqRel)
    }

    pub fn refresh_now(&self) {
        let _ = self.kick_tx.send(true);
    }

    /// Takes the newest snapshot if one has arrived (O(1), never piles up).
    pub fn take_latest(&self) -> Option<Arc<Snapshot>> {
        self.latest.lock().ok().and_then(|mut s| s.take())
    }

    pub fn stop(&self) {
        self.ctrl.stop.store(true, Ordering::Relaxed);
        let _ = self.kick_tx.send(false);
    }
}

fn enrich_disk_rates(
    snap: &mut Snapshot,
    disk_query: &mut Option<DiskQuery>,
    prev: &mut Option<(std::collections::HashMap<(u32, i64), (u64, u64)>, Instant)>,
) {
    let Some(q) = disk_query.as_mut() else {
        return;
    };
    let Ok(curr) = q.read() else {
        return;
    };
    let mut curr_map = std::collections::HashMap::with_capacity(curr.counters.len());
    for (pid, birth, read, written) in curr.counters {
        curr_map.insert((pid, birth.raw()), (read, written));
    }
    let now = Instant::now();
    if let Some((old_map, old_at)) = prev.as_ref() {
        let dt = now.saturating_duration_since(*old_at).as_secs_f64();
        if dt > 0.05 && dt < 30.0 {
            for proc_row in &mut snap.processes {
                let key = (proc_row.pid, proc_row.create_time.raw());
                if let (Some(&(cr, cw)), Some(&(pr, pw))) = (curr_map.get(&key), old_map.get(&key))
                {
                    let dr = cr.saturating_sub(pr);
                    let dw = cw.saturating_sub(pw);
                    proc_row.disk_read = Some((dr as f64 / dt) as u64);
                    proc_row.disk_write = Some((dw as f64 / dt) as u64);
                }
            }
        }
    }
    *prev = Some((curr_map, now));
}
