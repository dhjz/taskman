use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::Read;
use std::net::Ipv4Addr;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, mpsc};
use std::time::Duration;

const PUBLIC_IP_URLS: &[&str] = &[
    "https://ifconfig.me/ip",
    "https://ipv4.icanhazip.com",
    "https://httpbin.org/ip",
    "https://ip.3322.net/",
    "https://ip.sb/ip",
];

use argus_core::connections::Connection;
use argus_core::filelock::{self, LockReport};
use argus_core::startup::StartupItem;
use argus_core::{ProcessRow, Snapshot, actions};
use argus_view_logic::model::{AppKeys, lead_order};
use cpui::{App, AppControl, Bitmap, Sort, SortDirection, Tone, Ui, Window};

use crate::config::{AppConfig, ThemeMode, parse_hotkey};
use crate::format::{fmt_action_error, startup_location_zh, tcp_state_zh};
use crate::model::{
    ConnProtoFilter, FileLockState, Page, PendingKill, PerfDevice, ProcessDisplayRow,
    ProcessGroupKind, RunTaskState,
};
use crate::sampler::{PerfHistory, SamplerHandle};
use crate::theme::Palette;
use crate::views;
#[cfg(windows)]
use crate::win::{self, TrayEvent, TrayHandle};

#[derive(Debug, Clone)]
pub enum UpdateStage {
    Checking,
    UpToDate { current: String },
    Available(crate::updater::UpdateInfo),
    Downloading { downloaded: u64, total: u64 },
    Extracting,
    Error(String),
}

pub struct TaskManApp {
    pub cfg: AppConfig,
    pub page: Page,
    pub search: String,
    pub elevated: bool,
    pub taskmgr_replaced: bool,
    pub autostart: bool,
    pub paused: bool,

    // Sampling & live data
    pub sampler: Option<SamplerHandle>,
    pub snapshot: Option<Arc<Snapshot>>,
    pub history: PerfHistory,

    // Process icons decoded lazily from argus-core MetaStore PNG bytes
    pub icon_cache: HashMap<u32, Bitmap>,

    // Processes tab UI state
    pub expanded_groups: HashSet<String>,
    pub selected_proc_row: Option<usize>,
    pub selected_pid: Option<u32>,
    pub selected_group_key: Option<String>,
    pub proc_sort: Option<Sort>,
    pub proc_col_widths: Vec<f32>,

    // Cached process projection (avoids cloning 300+ rows / recomputing AppKeys every frame)
    cached_proc_rows: Vec<ProcessDisplayRow>,
    cached_app_keys: Option<Arc<AppKeys>>,
    cached_rows_seq: u64,
    cached_rows_search: String,
    cached_rows_sort: Option<Sort>,
    cached_rows_grouped: bool,
    rows_dirty: bool,

    // Performance tab UI state
    pub perf_device: PerfDevice,
    pub disk_smart: HashMap<u32, argus_core::hardware::disk_details::DiskDetails>,
    pub disk_smart_busy: HashSet<u32>,
    disk_smart_rx: Option<mpsc::Receiver<(u32, argus_core::hardware::disk_details::DiskDetails)>>,
    disk_smart_tx: Option<mpsc::Sender<(u32, argus_core::hardware::disk_details::DiskDetails)>>,

    // Startup tab state
    pub startup_items: Vec<StartupItem>,
    pub startup_loaded: bool,
    pub startup_busy: bool,
    pub startup_rx: Option<mpsc::Receiver<Vec<StartupItem>>>,
    pub startup_selected: Option<usize>,
    pub startup_sort: Option<Sort>,
    pub startup_col_widths: Vec<f32>,

    // Connections tab state
    pub connections: Vec<Connection>,
    pub conn_loaded: bool,
    pub conn_filter: ConnProtoFilter,
    pub conn_selected: Option<usize>,
    pub conn_sort: Option<Sort>,
    pub conn_col_widths: Vec<f32>,
    pub pid_names: HashMap<u32, String>,

    // Settings state
    pub hotkey_draft: String,
    pub hotkey_error: Option<String>,
    pub pending_appearance: Option<ThemeMode>,

    // Taskbar Jump List manager state
    #[cfg(windows)]
    pub jumplist: crate::jumplist::JumpListState,

    // Taskbar quick-menu plugin settings state
    #[cfg(all(windows, feature = "plugin-taskbar"))]
    pub taskbar_cfg: crate::plugins::taskbar::config::TaskbarConfig,
    #[cfg(all(windows, feature = "plugin-taskbar"))]
    pub taskbar_icon_size_draft: String,

    // Modals
    pub run_task: RunTaskState,
    pub file_lock: FileLockState,
    pub file_lock_rx: Option<mpsc::Receiver<Result<LockReport, String>>>,
    pub pending_kill: Option<PendingKill>,
    pub open_dialog_queue: Option<&'static str>,

    // Device IP display (sidebar)
    pub public_ip: Option<String>,
    pub public_ip_loading: bool,
    public_ip_started: bool,
    public_ip_gen: u64,
    public_ip_cancel: Option<Arc<AtomicBool>>,
    public_ip_rx: Option<mpsc::Receiver<(u64, Option<String>)>>,
    pub lan_ips: Vec<String>,

    // Software updater state
    pub update_stage: Option<UpdateStage>,
    update_rx: Option<mpsc::Receiver<crate::updater::UpdateProgress>>,

    // Toast queue (flushed in ui())
    toasts: Vec<(String, Tone)>,

    // Lifecycle & Windows shell handles
    #[cfg(windows)]
    tray_handle: Option<TrayHandle>,
    #[cfg(windows)]
    tray_rx: Option<mpsc::Receiver<TrayEvent>>,
    plugins: Vec<crate::plugins::PluginEntry>,
    ui_waker: Option<cpui::Waker>,
    hide_requested: bool,
    allow_quit: bool,
}

impl TaskManApp {
    pub fn new(cfg: AppConfig, start_hidden: bool) -> Self {
        let elevated = cfg!(windows) && {
            #[cfg(windows)]
            {
                win::is_elevated()
            }
            #[cfg(not(windows))]
            {
                false
            }
        };
        let taskmgr_replaced = {
            #[cfg(windows)]
            {
                win::is_taskmgr_replaced()
            }
            #[cfg(not(windows))]
            {
                false
            }
        };
        let autostart = {
            #[cfg(windows)]
            {
                win::is_autostart_enabled()
            }
            #[cfg(not(windows))]
            {
                false
            }
        };
        let hotkey_draft = cfg.global_hotkey.clone();
        #[cfg(all(windows, feature = "plugin-taskbar"))]
        let taskbar_cfg = crate::plugins::taskbar::config::TaskbarConfig::from_app(&cfg);
        #[cfg(all(windows, feature = "plugin-taskbar"))]
        let taskbar_icon_size_draft = taskbar_cfg.icon_size.to_string();
        let proc_sort = Some(if cfg.proc_sort_desc {
            Sort::descending(cfg.proc_sort_col)
        } else {
            Sort::ascending(cfg.proc_sort_col)
        });
        let startup_sort = Some(if cfg.startup_sort_desc {
            Sort::descending(cfg.startup_sort_col)
        } else {
            Sort::ascending(cfg.startup_sort_col)
        });
        let conn_sort = Some(if cfg.conn_sort_desc {
            Sort::descending(cfg.conn_sort_col)
        } else {
            Sort::ascending(cfg.conn_sort_col)
        });
        let conn_filter = match cfg.conn_filter.as_str() {
            "tcp" => ConnProtoFilter::Tcp,
            "udp" => ConnProtoFilter::Udp,
            "listen" => ConnProtoFilter::Listen,
            _ => ConnProtoFilter::All,
        };
        Self {
            cfg,
            page: Page::Processes,
            search: String::new(),
            elevated,
            taskmgr_replaced,
            autostart,
            paused: false,
            sampler: None,
            snapshot: None,
            history: PerfHistory::default(),
            icon_cache: HashMap::new(),
            expanded_groups: HashSet::new(),
            selected_proc_row: None,
            selected_pid: None,
            selected_group_key: None,
            proc_sort,
            proc_col_widths: Vec::new(),
            cached_proc_rows: Vec::new(),
            cached_app_keys: None,
            cached_rows_seq: u64::MAX,
            cached_rows_search: String::new(),
            cached_rows_sort: None,
            cached_rows_grouped: true,
            rows_dirty: true,
            perf_device: PerfDevice::Cpu,
            disk_smart: HashMap::new(),
            disk_smart_busy: HashSet::new(),
            disk_smart_rx: None,
            disk_smart_tx: None,
            startup_items: Vec::new(),
            startup_loaded: false,
            startup_busy: false,
            startup_rx: None,
            startup_selected: None,
            startup_sort,
            startup_col_widths: Vec::new(),
            connections: Vec::new(),
            conn_loaded: false,
            conn_filter,
            conn_selected: None,
            conn_sort,
            conn_col_widths: Vec::new(),
            pid_names: HashMap::new(),
            hotkey_draft,
            hotkey_error: None,
            pending_appearance: None,
            #[cfg(windows)]
            jumplist: crate::jumplist::JumpListState::default(),
            #[cfg(all(windows, feature = "plugin-taskbar"))]
            taskbar_cfg,
            #[cfg(all(windows, feature = "plugin-taskbar"))]
            taskbar_icon_size_draft,
            run_task: RunTaskState::default(),
            file_lock: FileLockState::default(),
            file_lock_rx: None,
            pending_kill: None,
            open_dialog_queue: None,
            public_ip: None,
            public_ip_loading: false,
            public_ip_started: false,
            public_ip_gen: 0,
            public_ip_cancel: None,
            public_ip_rx: None,
            lan_ips: Vec::new(),
            update_stage: None,
            update_rx: None,
            toasts: Vec::new(),
            #[cfg(windows)]
            tray_handle: None,
            #[cfg(windows)]
            tray_rx: None,
            plugins: Vec::new(),
            ui_waker: None,
            hide_requested: start_hidden,
            allow_quit: false,
        }
    }

    pub fn toast(&mut self, msg: impl Into<String>, tone: Tone) {
        self.toasts.push((msg.into(), tone));
    }

    pub fn set_theme(&mut self, mode: ThemeMode) {
        self.cfg.theme = mode;
        self.cfg.save();
        self.pending_appearance = Some(mode);
    }

    pub fn set_refresh_ms(&mut self, ms: u64) {
        self.cfg.refresh_ms = ms;
        self.cfg.save();
        self.paused = false;
        if let Some(s) = &self.sampler {
            s.set_paused(false);
            s.set_interval_ms(ms);
            s.refresh_now();
        }
    }

    pub fn toggle_paused(&mut self) {
        self.paused = !self.paused;
        if let Some(s) = &self.sampler {
            s.set_paused(self.paused);
            if !self.paused {
                s.refresh_now();
            }
        }
    }

    pub fn get_icon(&mut self, icon_id: Option<u32>) -> Option<Bitmap> {
        let id = icon_id?;
        if let Some(bmp) = self.icon_cache.get(&id) {
            return Some(bmp.clone());
        }
        let png = self.sampler.as_ref()?.meta.icon_png(id)?;
        let bmp = Bitmap::from_png(&png).ok()?;
        // Prune dead icon entries when cache grows instead of retaining unbounded bitmaps.
        if self.icon_cache.len() >= 200 {
            self.prune_icon_cache();
        }
        self.icon_cache.insert(id, bmp.clone());
        Some(bmp)
    }

    fn prune_icon_cache(&mut self) {
        if let Some(snap) = &self.snapshot {
            let mut live: HashSet<u32> = HashSet::with_capacity(snap.processes.len());
            for p in &snap.processes {
                if let Some(id) = p.icon {
                    live.insert(id);
                }
            }
            for it in &self.startup_items {
                if let Some(id) = it.icon {
                    live.insert(id);
                }
            }
            self.icon_cache.retain(|k, _| live.contains(k));
        }
        if self.icon_cache.len() >= 256 {
            self.icon_cache.clear();
        }
    }

    fn trim_hidden_caches(&mut self) {
        self.icon_cache.clear();
        self.icon_cache.shrink_to_fit();
        self.snapshot = None;
        self.cached_proc_rows.clear();
        self.cached_proc_rows.shrink_to_fit();
        self.cached_app_keys = None;
        self.rows_dirty = true;
        self.disk_smart.clear();
        self.disk_smart.shrink_to_fit();
        self.startup_items.clear();
        self.startup_items.shrink_to_fit();
        self.startup_loaded = false;
        self.connections.clear();
        self.connections.shrink_to_fit();
        self.conn_loaded = false;
        self.pid_names.clear();
        self.pid_names.shrink_to_fit();
    }

    pub fn refresh_public_ip(&mut self, waker: cpui::Waker) {
        if let Some(prev) = self.public_ip_cancel.take() {
            prev.store(true, Ordering::Release);
        }
        self.public_ip_started = true;
        self.public_ip_loading = true;
        self.public_ip_gen = self.public_ip_gen.wrapping_add(1);
        let req_gen = self.public_ip_gen;

        let (tx, rx) = mpsc::channel();
        self.public_ip_rx = Some(rx);

        let done = Arc::new(AtomicBool::new(false));
        self.public_ip_cancel = Some(done.clone());
        let remaining = Arc::new(AtomicUsize::new(PUBLIC_IP_URLS.len()));

        for &url in PUBLIC_IP_URLS {
            let tx = tx.clone();
            let done = done.clone();
            let remaining = remaining.clone();
            let waker = waker.clone();
            std::thread::spawn(move || {
                let found = if done.load(Ordering::Acquire) {
                    None
                } else {
                    fetch_public_ip_from(url, &done)
                };
                if let Some(ip) = found {
                    if done
                        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
                        .is_ok()
                    {
                        let _ = tx.send((req_gen, Some(ip)));
                        waker.wake();
                    }
                    return;
                }
                if remaining.fetch_sub(1, Ordering::AcqRel) == 1
                    && done
                        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
                        .is_ok()
                {
                    let _ = tx.send((req_gen, None));
                    waker.wake();
                }
            });
        }
    }

    pub fn mark_rows_dirty(&mut self) {
        self.rows_dirty = true;
    }

    /// Returns cached process display rows, rebuilding only when inputs change.
    pub fn ensure_process_rows(&mut self) -> Vec<ProcessDisplayRow> {
        let seq = self.snapshot.as_ref().map_or(u64::MAX, |s| s.seq);
        let needs_rebuild = self.rows_dirty
            || self.cached_rows_seq != seq
            || self.cached_rows_search != self.search
            || self.cached_rows_sort != self.proc_sort
            || self.cached_rows_grouped != self.cfg.group_processes;
        if needs_rebuild {
            self.cached_proc_rows = self.build_process_rows();
            if let Some(snap) = &self.snapshot {
                self.cached_app_keys = Some(Arc::new(AppKeys::of(&snap.processes)));
            } else {
                self.cached_app_keys = None;
            }
            self.cached_rows_seq = seq;
            self.cached_rows_search.clone_from(&self.search);
            self.cached_rows_sort = self.proc_sort;
            self.cached_rows_grouped = self.cfg.group_processes;
            self.rows_dirty = false;
        }
        self.cached_proc_rows.clone()
    }

    pub fn selected_process(&self) -> Option<Arc<ProcessRow>> {
        let pid = self.selected_pid?;
        let snap = self.snapshot.as_ref()?;
        snap.processes
            .iter()
            .find(|p| p.pid == pid)
            .map(|p| Arc::new(p.clone()))
    }

    /// Returns all live child/member processes of the selected app group, sorted by memory desc.
    pub fn selected_group_members(&self) -> Vec<Arc<ProcessRow>> {
        let Some(key) = self.selected_group_key.as_deref() else {
            return Vec::new();
        };
        let Some(snap) = self.snapshot.as_ref() else {
            return Vec::new();
        };
        let owned_keys;
        let keys = match &self.cached_app_keys {
            Some(k) => k.as_ref(),
            None => {
                owned_keys = AppKeys::of(&snap.processes);
                &owned_keys
            }
        };
        let mut members: Vec<Arc<ProcessRow>> = keys
            .members(&snap.processes, key)
            .map(|p| Arc::new(p.clone()))
            .collect();
        members.sort_by(|a, b| {
            b.private_ws
                .cmp(&a.private_ws)
                .then_with(|| b.cpu.total_cmp(&a.cpu))
        });
        members
    }

    pub fn request_disk_smart(&mut self, index: u32, force: bool) {
        if self.disk_smart_busy.contains(&index) {
            return;
        }
        if !force && self.disk_smart.contains_key(&index) {
            return;
        }
        if self.disk_smart_tx.is_none() {
            let (tx, rx) = mpsc::channel();
            self.disk_smart_tx = Some(tx);
            self.disk_smart_rx = Some(rx);
        }
        let Some(tx) = self.disk_smart_tx.clone() else {
            return;
        };
        let elevated = self.elevated;
        let waker = self.ui_waker.clone();
        self.disk_smart_busy.insert(index);
        std::thread::spawn(move || {
            let details = if elevated {
                argus_core::hardware::disk_details::query_privileged(index)
            } else {
                argus_core::hardware::disk_details::query(index)
            };
            let _ = tx.send((index, details));
            if let Some(w) = waker {
                w.wake();
            }
        });
    }

    pub fn refresh_startup(&mut self, waker: cpui::Waker) {
        if self.startup_busy {
            return;
        }
        let meta = match self.sampler.as_ref() {
            Some(s) => s.meta.clone(),
            None => argus_core::meta::MetaStore::inactive(),
        };
        self.startup_busy = true;
        let (tx, rx) = mpsc::channel();
        self.startup_rx = Some(rx);
        std::thread::spawn(move || {
            let items = argus_core::startup::list(&meta);
            let _ = tx.send(items);
            waker.wake();
        });
    }

    pub fn toggle_startup_item(&mut self, id: &str, enabled: bool, waker: cpui::Waker) {
        match argus_core::startup::set_enabled(id, enabled) {
            Ok(()) => {
                self.toast(
                    if enabled {
                        "已启用启动项"
                    } else {
                        "已禁用启动项"
                    },
                    Tone::Success,
                );
                self.refresh_startup(waker);
            }
            Err(e) => self.toast(fmt_action_error(&e), Tone::Danger),
        }
    }

    pub fn refresh_connections(&mut self) {
        self.connections = argus_core::connections::list();
        self.conn_loaded = true;
        self.rebuild_pid_names();
    }

    fn rebuild_pid_names(&mut self) {
        self.pid_names.clear();
        if let Some(snap) = &self.snapshot {
            for p in &snap.processes {
                let display = p
                    .description
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .unwrap_or(&p.name);
                self.pid_names.insert(p.pid, display.to_string());
            }
        }
    }

    pub fn request_kill(&mut self, row: &ProcessRow, tree: bool) {
        let target = PendingKill {
            pid: row.pid,
            create_time: row.create_time,
            name: row.name.to_string(),
            tree,
        };
        if self.cfg.confirm_kill {
            self.pending_kill = Some(target);
            self.open_dialog_queue = Some("confirm_kill");
        } else {
            self.execute_kill(&target);
        }
    }

    pub fn execute_kill(&mut self, target: &PendingKill) {
        let res = if target.tree {
            actions::terminate_tree_with(
                target.pid,
                target.create_time,
                |pid, birth| actions::terminate(pid, birth, false),
                |e| {
                    (
                        matches!(e, actions::ActionError::AccessDenied),
                        matches!(e, actions::ActionError::NotFound),
                    )
                },
            )
            .map(|_| ())
        } else {
            actions::terminate(target.pid, target.create_time, false)
        };
        match res {
            Ok(()) => {
                let label = if target.tree {
                    format!("已结束进程树：{} (PID {})", target.name, target.pid)
                } else {
                    format!("已结束进程：{} (PID {})", target.name, target.pid)
                };
                self.toast(label, Tone::Success);
                if self.selected_pid == Some(target.pid) {
                    self.selected_pid = None;
                    self.selected_proc_row = None;
                }
                if let Some(s) = &self.sampler {
                    s.refresh_now();
                }
            }
            Err(e) => self.toast(fmt_action_error(&e), Tone::Danger),
        }
    }

    pub fn set_efficiency(&mut self, row: &ProcessRow, on: bool) {
        match actions::set_efficiency_mode(row.pid, row.create_time, on) {
            Ok(()) => {
                self.toast(
                    if on {
                        format!("已开启效率模式：{}", row.name)
                    } else {
                        format!("已关闭效率模式：{}", row.name)
                    },
                    Tone::Success,
                );
                if let Some(s) = &self.sampler {
                    s.refresh_now();
                }
            }
            Err(e) => self.toast(fmt_action_error(&e), Tone::Danger),
        }
    }

    pub fn start_file_lock_check(&mut self, waker: cpui::Waker) {
        let path = self.file_lock.path_input.trim().trim_matches('"').to_string();
        if path.is_empty() {
            self.file_lock.error = Some("请输入或选择要检测的文件/文件夹路径".into());
            return;
        }
        self.file_lock.busy = true;
        self.file_lock.error = None;
        self.file_lock.report = None;
        let (tx, rx) = mpsc::channel();
        self.file_lock_rx = Some(rx);
        std::thread::spawn(move || {
            let res = filelock::find_lockers(&[path]).map_err(|e| fmt_action_error(&e));
            let _ = tx.send(res);
            waker.wake();
        });
    }

    pub fn apply_hotkey_draft(&mut self) {
        match parse_hotkey(&self.hotkey_draft) {
            Err(msg) => {
                self.hotkey_error = Some(msg);
            }
            Ok(parsed) => {
                #[cfg(windows)]
                {
                    if let Some(tray) = &self.tray_handle {
                        match tray.apply_hotkey(parsed) {
                            Ok(()) => {
                                self.cfg.global_hotkey = self.hotkey_draft.trim().to_string();
                                self.cfg.save();
                                self.hotkey_error = None;
                                self.toast(
                                    if self.cfg.global_hotkey.is_empty() {
                                        "已清除全局唤醒快捷键".into()
                                    } else {
                                        format!("全局快捷键已生效：{}", self.cfg.global_hotkey)
                                    },
                                    Tone::Success,
                                );
                            }
                            Err(e) => {
                                self.hotkey_error = Some(e);
                            }
                        }
                    } else {
                        self.hotkey_error = Some("后台托盘线程尚未就绪，请稍后重试".into());
                    }
                }
                #[cfg(not(windows))]
                {
                    let _ = parsed;
                    self.hotkey_error = Some("仅 Windows 支持全局快捷键".into());
                }
            }
        }
    }

    pub fn toggle_autostart(&mut self, enable: bool) {
        #[cfg(windows)]
        match win::set_autostart_enabled(enable) {
            Ok(()) => {
                self.autostart = win::is_autostart_enabled();
                self.toast(
                    if self.autostart {
                        "已开启开机自启（启动后最小化到托盘）"
                    } else {
                        "已关闭开机自启"
                    },
                    Tone::Success,
                );
            }
            Err(e) => {
                self.autostart = win::is_autostart_enabled();
                self.toast(e, Tone::Danger);
            }
        }
        #[cfg(not(windows))]
        let _ = enable;
    }

    pub fn toggle_taskmgr_replace(&mut self, enable: bool) {
        #[cfg(windows)]
        match win::set_taskmgr_replaced(enable) {
            Ok(actual) => {
                self.taskmgr_replaced = actual;
                self.toast(
                    if actual {
                        "已接管 Ctrl+Shift+Esc 为 TaskMan"
                    } else {
                        "已恢复系统原生任务管理器 (taskmgr.exe)"
                    },
                    Tone::Success,
                );
            }
            Err(e) => {
                self.taskmgr_replaced = win::is_taskmgr_replaced();
                self.toast(e, Tone::Warning);
            }
        }
        #[cfg(not(windows))]
        let _ = enable;
    }

    pub fn trigger_relaunch_admin(&mut self) {
        #[cfg(windows)]
        match win::relaunch_as_admin() {
            Ok(()) => {
                self.allow_quit = true;
            }
            Err(e) => self.toast(e, Tone::Warning),
        }
    }

    fn wake_fn(&self) -> Option<Box<dyn Fn() + Send + Sync>> {
        self.ui_waker.clone().map(|w| {
            Box::new(move || {
                w.wake();
            }) as Box<dyn Fn() + Send + Sync>
        })
    }

    pub fn start_check_update(&mut self) {
        let (tx, rx) = mpsc::channel();
        self.update_rx = Some(rx);
        self.update_stage = Some(UpdateStage::Checking);
        self.open_dialog_queue = Some("update");
        crate::updater::spawn_check(self.cfg.update_mirror.clone(), tx, self.wake_fn());
    }

    pub fn start_download_update(&mut self, info: crate::updater::UpdateInfo) {
        let (tx, rx) = mpsc::channel();
        self.update_rx = Some(rx);
        self.update_stage = Some(UpdateStage::Downloading {
            downloaded: 0,
            total: info.size,
        });
        crate::updater::spawn_download_and_extract(info, tx, self.wake_fn());
    }

    pub fn close_update_dialog(&mut self) {
        self.update_stage = None;
        self.update_rx = None;
    }

    fn poll_update_events(&mut self) {
        let mut finished = false;
        let mut apply_staging: Option<std::path::PathBuf> = None;
        if let Some(rx) = &self.update_rx {
            while let Ok(msg) = rx.try_recv() {
                match msg {
                    crate::updater::UpdateProgress::Checking => {
                        self.update_stage = Some(UpdateStage::Checking);
                    }
                    crate::updater::UpdateProgress::CheckDone(Ok(
                        crate::updater::CheckResult::UpToDate { current },
                    )) => {
                        self.update_stage = Some(UpdateStage::UpToDate { current });
                        finished = true;
                    }
                    crate::updater::UpdateProgress::CheckDone(Ok(
                        crate::updater::CheckResult::Available(info),
                    )) => {
                        self.update_stage = Some(UpdateStage::Available(info));
                        finished = true;
                    }
                    crate::updater::UpdateProgress::CheckDone(Err(err)) => {
                        self.update_stage = Some(UpdateStage::Error(err));
                        finished = true;
                    }
                    crate::updater::UpdateProgress::Downloading { downloaded, total } => {
                        self.update_stage = Some(UpdateStage::Downloading { downloaded, total });
                    }
                    crate::updater::UpdateProgress::Extracting => {
                        self.update_stage = Some(UpdateStage::Extracting);
                    }
                    crate::updater::UpdateProgress::ReadyToApply(staging) => {
                        self.update_stage = Some(UpdateStage::Extracting);
                        apply_staging = Some(staging);
                        finished = true;
                    }
                    crate::updater::UpdateProgress::Error(err) => {
                        self.update_stage = Some(UpdateStage::Error(err));
                        finished = true;
                    }
                }
            }
        }
        if finished {
            self.update_rx = None;
        }
        if let Some(staging) = apply_staging {
            match crate::updater::launch_apply_and_restart(&staging) {
                Ok(()) => {
                    self.allow_quit = true;
                }
                Err(err) => {
                    self.update_stage = Some(UpdateStage::Error(err));
                }
            }
        }
    }

    pub fn jump_to_process(&mut self, pid: u32) {
        self.page = Page::Processes;
        self.search.clear();
        self.selected_pid = Some(pid);
        self.selected_group_key = None;

        // Expand the containing group when grouped view is active so the exact child row exists.
        if self.cfg.group_processes
            && let Some(snap) = &self.snapshot
            && let Some(idx) = snap.processes.iter().position(|p| p.pid == pid)
        {
            let keys = AppKeys::of(&snap.processes);
            let key = keys.get(idx).to_string();
            let group_size = (0..snap.processes.len())
                .filter(|&i| keys.get(i) == key)
                .count();
            if group_size > 1 {
                self.expanded_groups.insert(key);
            }
        }

        self.mark_rows_dirty();
        let rows = self.ensure_process_rows();
        self.selected_proc_row = rows.iter().position(|r| {
            matches!(r, ProcessDisplayRow::Process { row, .. } if row.pid == pid)
        });
    }

    pub fn has_live_parent(&self, child: &ProcessRow) -> bool {
        if child.ppid == 0 {
            return false;
        }
        let Some(snap) = &self.snapshot else {
            return false;
        };
        let Some(parent) = snap.processes.iter().find(|p| p.pid == child.ppid) else {
            return false;
        };
        if parent.create_time.is_known() && child.create_time.is_known() {
            parent.create_time <= child.create_time
        } else {
            true
        }
    }

    pub fn jump_to_parent_process(&mut self, child: &ProcessRow) {
        if self.has_live_parent(child) {
            self.jump_to_process(child.ppid);
        } else {
            self.toast(
                format!("父进程已退出或不存在 (PID {})", child.ppid),
                Tone::Warning,
            );
        }
    }

    /// Builds grouped/sorted/filtered rows for the Processes virtualized table.
    ///
    /// When grouping is enabled, uses `argus_view_logic::model::AppKeys` (mirroring
    /// Windows 11 Task Manager's `SemanticAggregationManager`) so child/renderer/GPU
    /// processes fold into their host app row and aggregate CPU/RAM/Disk/Net/GPU totals.
    pub fn build_process_rows(&self) -> Vec<ProcessDisplayRow> {
        let Some(snap) = &self.snapshot else {
            return Vec::new();
        };
        let q = self.search.trim().to_ascii_lowercase();
        let filtering = !q.is_empty();

        let matches_query = |p: &ProcessRow| -> bool {
            if !filtering {
                return true;
            }
            p.name.to_ascii_lowercase().contains(&q)
                || p.pid.to_string().contains(&q)
                || p.description
                    .as_deref()
                    .is_some_and(|d| d.to_ascii_lowercase().contains(&q))
                || p.company
                    .as_deref()
                    .is_some_and(|c| c.to_ascii_lowercase().contains(&q))
                || p.path
                    .as_deref()
                    .is_some_and(|s| s.to_ascii_lowercase().contains(&q))
        };

        let (sort_col, sort_dir) = self
            .proc_sort
            .map(|s| (s.column, s.direction))
            .unwrap_or((1, SortDirection::Descending));

        let cmp_row = |a: &ProcessRow, b: &ProcessRow| -> std::cmp::Ordering {
            let ord = match sort_col {
                0 => a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()),
                1 => a.cpu.total_cmp(&b.cpu),
                2 => a.private_ws.cmp(&b.private_ws),
                3 => {
                    let ad = a.disk_read.unwrap_or(0)
                        + a.disk_write.unwrap_or(0)
                        + a.io_read
                        + a.io_write;
                    let bd = b.disk_read.unwrap_or(0)
                        + b.disk_write.unwrap_or(0)
                        + b.io_read
                        + b.io_write;
                    ad.cmp(&bd)
                }
                4 => (a.net_received + a.net_sent).cmp(&(b.net_received + b.net_sent)),
                5 => a.gpu.total_cmp(&b.gpu),
                6 => a.pid.cmp(&b.pid),
                _ => a.cpu.total_cmp(&b.cpu),
            };
            match sort_dir {
                SortDirection::Ascending => ord,
                SortDirection::Descending => ord.reverse(),
            }
        };

        let mut out = Vec::with_capacity(snap.processes.len() + 8);
        let group_enabled = self.cfg.group_processes && !filtering;

        if !group_enabled {
            let mut apps: Vec<Arc<ProcessRow>> = Vec::new();
            let mut background: Vec<Arc<ProcessRow>> = Vec::new();
            let mut windows_procs: Vec<Arc<ProcessRow>> = Vec::new();
            for p in &snap.processes {
                if !matches_query(p) {
                    continue;
                }
                let arc = Arc::new(p.clone());
                if p.in_apps() {
                    apps.push(arc);
                } else if p.windows_core {
                    windows_procs.push(arc);
                } else {
                    background.push(arc);
                }
            }
            for (kind, mut list) in [
                (ProcessGroupKind::Apps, apps),
                (ProcessGroupKind::Background, background),
                (ProcessGroupKind::Windows, windows_procs),
            ] {
                if list.is_empty() {
                    continue;
                }
                let sec_cpu: f32 = list.iter().map(|p| p.cpu).sum();
                let sec_mem: u64 = list.iter().map(|p| p.private_ws).sum();
                let sec_disk: u64 = list
                    .iter()
                    .map(|p| {
                        p.disk_read.unwrap_or(0)
                            + p.disk_write.unwrap_or(0)
                            + p.io_read
                            + p.io_write
                    })
                    .sum();
                let sec_net: u64 = list.iter().map(|p| p.net_received + p.net_sent).sum();
                let sec_gpu: f32 = list.iter().map(|p| p.gpu).sum();
                out.push(ProcessDisplayRow::SectionHeader {
                    kind,
                    count: list.len(),
                    cpu: sec_cpu,
                    mem: sec_mem,
                    disk: sec_disk,
                    net: sec_net,
                    gpu: sec_gpu,
                });
                list.sort_by(|a, b| cmp_row(a, b));
                for r in list {
                    out.push(ProcessDisplayRow::Process {
                        row: r,
                        indent: false,
                    });
                }
            }
            return out;
        }

        // Group ALL processes first using Argus's Windows 11-compatible AppKeys tree rules.
        let app_keys = AppKeys::of(&snap.processes);
        let mut grouped: BTreeMap<String, Vec<Arc<ProcessRow>>> = BTreeMap::new();
        for (idx, p) in snap.processes.iter().enumerate() {
            let key = app_keys.get(idx).to_string();
            grouped.entry(key).or_default().push(Arc::new(p.clone()));
        }

        // Classify each group as Apps / Background / Windows based on its members.
        let mut apps_groups: Vec<(String, Arc<ProcessRow>, Vec<Arc<ProcessRow>>)> = Vec::new();
        let mut bg_groups: Vec<(String, Arc<ProcessRow>, Vec<Arc<ProcessRow>>)> = Vec::new();
        let mut win_groups: Vec<(String, Arc<ProcessRow>, Vec<Arc<ProcessRow>>)> = Vec::new();

        for (key, mut items) in grouped {
            // Elect the lead/representative process (window-owning main process first).
            items.sort_by_key(|p| lead_order(p));
            let rep = items[0].clone();
            let is_app = items.iter().any(|p| p.in_apps());
            let is_win = !is_app && items.iter().any(|p| p.windows_core);
            // Sort children for expanded display by the active sort column.
            items.sort_by(|a, b| cmp_row(a, b));
            let entry = (key, rep, items);
            if is_app {
                apps_groups.push(entry);
            } else if is_win {
                win_groups.push(entry);
            } else {
                bg_groups.push(entry);
            }
        }

        let display_name_of = |rep: &ProcessRow| -> String {
            rep.description
                .as_deref()
                .filter(|s| !s.is_empty())
                .unwrap_or(&rep.name)
                .to_string()
        };

        for (kind, mut groups) in [
            (ProcessGroupKind::Apps, apps_groups),
            (ProcessGroupKind::Background, bg_groups),
            (ProcessGroupKind::Windows, win_groups),
        ] {
            if groups.is_empty() {
                continue;
            }
            let sec_cpu: f32 = groups
                .iter()
                .flat_map(|(_, _, g)| g.iter())
                .map(|p| p.cpu)
                .sum();
            let sec_mem: u64 = groups
                .iter()
                .flat_map(|(_, _, g)| g.iter())
                .map(|p| p.private_ws)
                .sum();
            let sec_disk: u64 = groups
                .iter()
                .flat_map(|(_, _, g)| g.iter())
                .map(|p| {
                    p.disk_read.unwrap_or(0)
                        + p.disk_write.unwrap_or(0)
                        + p.io_read
                        + p.io_write
                })
                .sum();
            let sec_net: u64 = groups
                .iter()
                .flat_map(|(_, _, g)| g.iter())
                .map(|p| p.net_received + p.net_sent)
                .sum();
            let sec_gpu: f32 = groups
                .iter()
                .flat_map(|(_, _, g)| g.iter())
                .map(|p| p.gpu)
                .sum();

            // Count app groups (matches Windows Task Manager: "应用 (10)")
            out.push(ProcessDisplayRow::SectionHeader {
                kind,
                count: groups.len(),
                cpu: sec_cpu,
                mem: sec_mem,
                disk: sec_disk,
                net: sec_net,
                gpu: sec_gpu,
            });

            groups.sort_by(|(_, ra, ga), (_, rb, gb)| {
                let ord = match sort_col {
                    0 => display_name_of(ra)
                        .to_ascii_lowercase()
                        .cmp(&display_name_of(rb).to_ascii_lowercase()),
                    1 => {
                        let ca: f32 = ga.iter().map(|p| p.cpu).sum();
                        let cb: f32 = gb.iter().map(|p| p.cpu).sum();
                        ca.total_cmp(&cb)
                    }
                    2 => {
                        let ma: u64 = ga.iter().map(|p| p.private_ws).sum();
                        let mb: u64 = gb.iter().map(|p| p.private_ws).sum();
                        ma.cmp(&mb)
                    }
                    3 => {
                        let da: u64 = ga
                            .iter()
                            .map(|p| {
                                p.disk_read.unwrap_or(0)
                                    + p.disk_write.unwrap_or(0)
                                    + p.io_read
                                    + p.io_write
                            })
                            .sum();
                        let db: u64 = gb
                            .iter()
                            .map(|p| {
                                p.disk_read.unwrap_or(0)
                                    + p.disk_write.unwrap_or(0)
                                    + p.io_read
                                    + p.io_write
                            })
                            .sum();
                        da.cmp(&db)
                    }
                    4 => {
                        let na: u64 = ga.iter().map(|p| p.net_received + p.net_sent).sum();
                        let nb: u64 = gb.iter().map(|p| p.net_received + p.net_sent).sum();
                        na.cmp(&nb)
                    }
                    5 => {
                        let gpa: f32 = ga.iter().map(|p| p.gpu).sum();
                        let gpb: f32 = gb.iter().map(|p| p.gpu).sum();
                        gpa.total_cmp(&gpb)
                    }
                    6 => ra.pid.cmp(&rb.pid),
                    _ => std::cmp::Ordering::Equal,
                };
                match sort_dir {
                    SortDirection::Ascending => ord,
                    SortDirection::Descending => ord.reverse(),
                }
            });

            for (key, rep, items) in groups {
                if items.len() == 1 {
                    out.push(ProcessDisplayRow::Process {
                        row: items[0].clone(),
                        indent: false,
                    });
                } else {
                    let expanded = self.expanded_groups.contains(&key);
                    let display_name = display_name_of(&rep);
                    let cpu: f32 = items.iter().map(|p| p.cpu).sum();
                    let mem: u64 = items.iter().map(|p| p.private_ws).sum();
                    let disk_read: u64 = items
                        .iter()
                        .map(|p| p.disk_read.unwrap_or(p.io_read))
                        .sum();
                    let disk_write: u64 = items
                        .iter()
                        .map(|p| p.disk_write.unwrap_or(p.io_write))
                        .sum();
                    let net: u64 = items.iter().map(|p| p.net_received + p.net_sent).sum();
                    let gpu: f32 = items.iter().map(|p| p.gpu).sum();
                    let any_efficiency = items.iter().any(|p| p.efficiency);
                    let any_suspended = items.iter().all(|p| p.suspended);
                    let count = items.len();
                    out.push(ProcessDisplayRow::GroupParent {
                        group_key: key,
                        display_name,
                        count,
                        expanded,
                        representative: rep,
                        cpu,
                        mem,
                        disk_read,
                        disk_write,
                        net,
                        gpu,
                        any_efficiency,
                        any_suspended,
                    });
                    if expanded {
                        for child in items {
                            out.push(ProcessDisplayRow::Process {
                                row: child,
                                indent: true,
                            });
                        }
                    }
                }
            }
        }
        out
    }

    pub fn filtered_startup_items(&self) -> Vec<StartupItem> {
        let q = self.search.trim().to_ascii_lowercase();
        let mut items: Vec<StartupItem> = self
            .startup_items
            .iter()
            .filter(|it| {
                q.is_empty()
                    || it.name.to_ascii_lowercase().contains(&q)
                    || it.command.to_ascii_lowercase().contains(&q)
                    || it
                        .publisher
                        .as_deref()
                        .is_some_and(|p| p.to_ascii_lowercase().contains(&q))
                    || startup_location_zh(it.location).to_ascii_lowercase().contains(&q)
            })
            .cloned()
            .collect();
        let (col, dir) = self.startup_sort.map(|s| (s.column, s.direction)).unwrap_or((0, SortDirection::Ascending));
        items.sort_by(|a, b| {
            let ord = match col {
                0 => a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()),
                1 => a.enabled.cmp(&b.enabled),
                2 => startup_location_zh(a.location).cmp(startup_location_zh(b.location)),
                3 => a
                    .publisher
                    .as_deref()
                    .unwrap_or("")
                    .cmp(b.publisher.as_deref().unwrap_or("")),
                _ => a.command.cmp(&b.command),
            };
            match dir {
                SortDirection::Ascending => ord,
                SortDirection::Descending => ord.reverse(),
            }
        });
        items
    }

    pub fn filtered_connections(&self) -> Vec<Connection> {
        let q = self.search.trim().to_ascii_lowercase();
        let mut items: Vec<Connection> = self
            .connections
            .iter()
            .filter(|c| {
                let proto_ok = match self.conn_filter {
                    ConnProtoFilter::All => true,
                    ConnProtoFilter::Tcp => c.protocol == "tcp",
                    ConnProtoFilter::Udp => c.protocol == "udp",
                    ConnProtoFilter::Listen => c.state == Some("listen"),
                };
                if !proto_ok {
                    return false;
                }
                if q.is_empty() {
                    return true;
                }
                let pname = self
                    .pid_names
                    .get(&c.pid)
                    .map(String::as_str)
                    .unwrap_or("");
                c.local_address.to_ascii_lowercase().contains(&q)
                    || c.local_port.to_string().contains(&q)
                    || c.remote_address
                        .as_deref()
                        .is_some_and(|r| r.to_ascii_lowercase().contains(&q))
                    || c.remote_port.is_some_and(|p| p.to_string().contains(&q))
                    || c.pid.to_string().contains(&q)
                    || pname.to_ascii_lowercase().contains(&q)
                    || tcp_state_zh(c.state).to_ascii_lowercase().contains(&q)
            })
            .cloned()
            .collect();
        let (col, dir) = self.conn_sort.map(|s| (s.column, s.direction)).unwrap_or((2, SortDirection::Ascending));
        items.sort_by(|a, b| {
            let ord = match col {
                0 => a.protocol.cmp(b.protocol),
                1 => a.local_address.cmp(&b.local_address),
                2 => a.local_port.cmp(&b.local_port),
                3 => a
                    .remote_address
                    .as_deref()
                    .unwrap_or("")
                    .cmp(b.remote_address.as_deref().unwrap_or("")),
                4 => a.remote_port.unwrap_or(0).cmp(&b.remote_port.unwrap_or(0)),
                5 => tcp_state_zh(a.state).cmp(tcp_state_zh(b.state)),
                6 => a.pid.cmp(&b.pid),
                _ => {
                    let pa = self.pid_names.get(&a.pid).map(String::as_str).unwrap_or("");
                    let pb = self.pid_names.get(&b.pid).map(String::as_str).unwrap_or("");
                    pa.cmp(pb)
                }
            };
            match dir {
                SortDirection::Ascending => ord,
                SortDirection::Descending => ord.reverse(),
            }
        });
        items
    }
}

fn extract_lan_ips(snap: &Snapshot) -> Vec<String> {
    let mut out = Vec::new();
    for virtual_pass in [false, true] {
        for nic in &snap.hardware.nics {
            let is_virtual = nic.info.kind == "virtual";
            if is_virtual != virtual_pass {
                continue;
            }
            for ip in &nic.info.ipv4 {
                let s = ip.trim();
                if s.is_empty() || s.starts_with("127.") || s.starts_with("169.254.") {
                    continue;
                }
                if !out.iter().any(|existing| existing == s) {
                    out.push(s.to_string());
                }
            }
        }
    }
    out
}

fn fetch_public_ip_from(url: &str, done: &AtomicBool) -> Option<String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(4)))
        .timeout_global(Some(Duration::from_secs(6)))
        .user_agent(format!("TaskMan/{}", env!("CARGO_PKG_VERSION")))
        .tls_config(
            ureq::tls::TlsConfig::builder()
                .provider(ureq::tls::TlsProvider::NativeTls)
                .build(),
        )
        .build()
        .into();

    if done.load(Ordering::Acquire) {
        return None;
    }
    let mut resp = agent.get(url).call().ok()?;
    if done.load(Ordering::Acquire) {
        return None;
    }

    let mut reader = resp.body_mut().as_reader();
    let mut buf = Vec::with_capacity(256);
    let mut chunk = [0u8; 256];
    while buf.len() < 4096 {
        if done.load(Ordering::Acquire) {
            return None;
        }
        let n = reader.read(&mut chunk).ok()?;
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&chunk[..n]);
        if let Some(ip) = extract_ipv4(&String::from_utf8_lossy(&buf)) {
            return Some(ip);
        }
    }
    extract_ipv4(&String::from_utf8_lossy(&buf))
}

fn extract_ipv4(text: &str) -> Option<String> {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if !bytes[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        let start = i;
        while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'.') {
            i += 1;
        }
        let candidate = text[start..i].trim_matches('.');
        if candidate.parse::<Ipv4Addr>().is_ok() {
            return Some(candidate.to_string());
        }
    }
    None
}

impl App for TaskManApp {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        // Apply pending appearance change cleanly inside ui().
        if let Some(mode) = self.pending_appearance.take() {
            ui.set_appearance(mode.to_appearance());
        }

        // Flush pending dialogs queued by actions/menus.
        if let Some(key) = self.open_dialog_queue.take() {
            ui.open_dialog(key);
        }

        // Handle files/folders dropped onto the main window via CPUI's native OLE drop target.
        let dropped = ui.dropped_files();
        if !dropped.is_empty() {
            let total = dropped.len();
            let path = dropped[0].to_string_lossy().into_owned();
            let waker = ui.waker();
            self.file_lock.path_input = path;
            ui.open_dialog("file_lock");
            if total > 1 {
                self.toast(format!("已拖入 {total} 项，仅检测第一项"), Tone::Neutral);
            }
            self.start_file_lock_check(waker);
        }

        // Flush queued toasts.
        let toasts = std::mem::take(&mut self.toasts);
        for (msg, tone) in toasts {
            ui.toast(msg).tone(tone);
        }

        // Track non-maximized window dimensions so next launch restores the size (centered).
        if !ui.window_maximized() {
            let (ww, wh) = ui.window_size();
            let rw = ww.round() as u32;
            let rh = wh.round() as u32;
            if rw >= 880 && rh >= 560 {
                self.cfg.win_w = rw;
                self.cfg.win_h = rh;
            }
        }

        let pal = Palette::from_theme(&ui.theme());
        views::render_root(self, ui, pal);
    }

    fn update(&mut self, app: &mut AppControl<'_>) {
        // Cache UI waker so close_requested() can trigger hide immediately.
        if self.ui_waker.is_none() {
            self.ui_waker = Some(app.waker());
        }

        // Spawn background sampler once.
        if self.sampler.is_none() {
            let handle = SamplerHandle::spawn(self.cfg.refresh_ms, app.waker());
            self.sampler = Some(handle);
        }

        // Initialize Windows tray icon, wake listener, and global hotkey host once.
        #[cfg(windows)]
        if self.tray_handle.is_none() {
            let (tx, rx) = mpsc::channel();
            let init_hk = parse_hotkey(&self.cfg.global_hotkey).ok().flatten();
            let plugins = crate::plugins::start_all();
            win::set_plugin_menu_labels(plugins.iter().map(|p| p.label.clone()).collect());
            self.plugins = plugins;
            self.tray_handle = Some(win::init_tray_and_wake(tx, app.waker(), init_hk));
            self.tray_rx = Some(rx);
            win::apply_main_window_corners();
        }

        // Take latest snapshot from bounded 1-slot sampler buffer.
        if let Some(sampler) = &self.sampler
            && let Some(s) = sampler.take_latest()
        {
            self.history.record(&s);
            let next_lan_ips = extract_lan_ips(&s);
            if next_lan_ips != self.lan_ips {
                self.lan_ips = next_lan_ips;
                #[cfg(windows)]
                win::set_tray_lan_ips(&self.lan_ips);
            }
            self.snapshot = Some(s);
            self.rows_dirty = true;
            if self.icon_cache.len() >= 180 {
                self.prune_icon_cache();
            }
            if !self.expanded_groups.is_empty() && let Some(snap) = &self.snapshot {
                let live_keys = AppKeys::of(&snap.processes);
                let live_set: HashSet<&str> =
                    (0..snap.processes.len()).map(|i| live_keys.get(i)).collect();
                self.expanded_groups.retain(|k| live_set.contains(k.as_str()));
            }
            if self.pid_names.is_empty() || (self.page == Page::Connections && self.conn_loaded) {
                self.rebuild_pid_names();
            }
        }

        // Release caches and trim working set 30s after the main window hides.
        if self
            .sampler
            .as_ref()
            .is_some_and(|s| s.take_trim_requested())
        {
            self.trim_hidden_caches();
            #[cfg(windows)]
            win::trim_memory();
        }

        // Kick off initial public IP lookup once the window is visible.
        if !self.public_ip_started && !self.hide_requested && app.is_window_visible(Window::MAIN) {
            self.refresh_public_ip(app.waker());
        }

        // Drain public IP race result.
        if let Some(rx) = &self.public_ip_rx {
            while let Ok((req_gen, res)) = rx.try_recv() {
                if req_gen == self.public_ip_gen {
                    self.public_ip_loading = false;
                    self.public_ip = res;
                    self.public_ip_cancel = None;
                    self.public_ip_rx = None;
                    break;
                }
            }
        }

        // Drain disk S.M.A.R.T. query results.
        if let Some(rx) = &self.disk_smart_rx {
            while let Ok((index, details)) = rx.try_recv() {
                self.disk_smart_busy.remove(&index);
                self.disk_smart.insert(index, details);
            }
        }

        // Drain startup scan results.
        if let Some(rx) = &self.startup_rx
            && let Ok(items) = rx.try_recv()
        {
            self.startup_items = items;
            self.startup_loaded = true;
            self.startup_busy = false;
            self.startup_rx = None;
        }

        // Drain file-lock check results.
        if let Some(rx) = &self.file_lock_rx
            && let Ok(res) = rx.try_recv()
        {
            self.file_lock.busy = false;
            match res {
                Ok(report) => self.file_lock.report = Some(report),
                Err(e) => self.file_lock.error = Some(e),
            }
            self.file_lock_rx = None;
        }

        // Drain software updater progress events.
        self.poll_update_events();

        // Handle pending hide request from close_requested().
        if self.hide_requested {
            self.hide_requested = false;
            app.hide_window(Window::MAIN);
            if let Some(s) = &self.sampler {
                s.set_hidden(true);
            }
        }

        // Quit requested by elevated relaunch.
        if self.allow_quit {
            if let Some(s) = &self.sampler {
                s.stop();
            }
            for p in self.plugins.drain(..) {
                (p.stop)();
            }
            self.cfg.save();
            #[cfg(windows)]
            self.tray_handle.take();
            app.quit();
            return;
        }

        // Handle tray & global hotkey events.
        #[cfg(windows)]
        {
            let mut events = Vec::new();
            if let Some(rx) = &self.tray_rx {
                while let Ok(ev) = rx.try_recv() {
                    events.push(ev);
                }
            }
            for ev in events {
                match ev {
                    TrayEvent::Show => {
                        if let Some(s) = &self.sampler {
                            s.set_hidden(false);
                            s.refresh_now();
                        }
                        if self.page == Page::Startup && !self.startup_loaded {
                            self.refresh_startup(app.waker());
                        } else if self.page == Page::Connections && !self.conn_loaded {
                            self.refresh_connections();
                        }
                        app.focus_window(Window::MAIN);
                    }
                    TrayEvent::Toggle => {
                        if app.is_window_visible(Window::MAIN)
                            && !app.is_window_minimized(Window::MAIN)
                        {
                            app.hide_window(Window::MAIN);
                            if let Some(s) = &self.sampler {
                                s.set_hidden(true);
                            }
                        } else {
                            if let Some(s) = &self.sampler {
                                s.set_hidden(false);
                                s.refresh_now();
                            }
                            if self.page == Page::Startup && !self.startup_loaded {
                                self.refresh_startup(app.waker());
                            } else if self.page == Page::Connections && !self.conn_loaded {
                                self.refresh_connections();
                            }
                            app.focus_window(Window::MAIN);
                        }
                    }
                    TrayEvent::OpenSettings => {
                        self.page = Page::Settings;
                        if let Some(s) = &self.sampler {
                            s.set_hidden(false);
                            s.refresh_now();
                        }
                        app.focus_window(Window::MAIN);
                    }
                    TrayEvent::OpenJumpList => {
                        self.page = Page::JumpList;
                        if let Some(s) = &self.sampler {
                            s.set_hidden(false);
                            s.refresh_now();
                        }
                        app.focus_window(Window::MAIN);
                    }
                    TrayEvent::TogglePlugin(idx) => {
                        if let Some(p) = self.plugins.get(idx) {
                            (p.toggle)();
                        }
                    }
                    TrayEvent::RelaunchAdmin => {
                        self.trigger_relaunch_admin();
                    }
                    TrayEvent::CheckUpdate => {
                        if let Some(s) = &self.sampler {
                            s.set_hidden(false);
                            s.refresh_now();
                        }
                        app.focus_window(Window::MAIN);
                        self.start_check_update();
                    }
                    TrayEvent::ToggleAutostart => {
                        let next = !self.autostart;
                        self.toggle_autostart(next);
                    }
                    TrayEvent::Quit => {
                        if let Some(s) = &self.sampler {
                            s.stop();
                        }
                        for p in self.plugins.drain(..) {
                            (p.stop)();
                        }
                        self.cfg.save();
                        self.allow_quit = true;
                        self.tray_handle.take();
                        app.quit();
                        return;
                    }
                }
            }
        }
    }

    fn close_requested(&mut self, _window: Window) -> bool {
        if self.allow_quit || !self.cfg.close_to_tray {
            if let Some(s) = &self.sampler {
                s.stop();
            }
            for p in self.plugins.drain(..) {
                (p.stop)();
            }
            self.cfg.save();
            #[cfg(windows)]
            self.tray_handle.take();
            true
        } else {
            self.cfg.save();
            self.hide_requested = true;
            if let Some(w) = &self.ui_waker {
                w.wake();
            }
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::parse_hotkey;
    use cpui::{Context, Offscreen};

    #[test]
    fn hotkey_parser_validates_combos() {
        assert!(parse_hotkey("").unwrap().is_none());
        assert!(parse_hotkey("Ctrl+Alt+T").unwrap().is_some());
        assert!(parse_hotkey("Ctrl+Shift+F9").unwrap().is_some());
        assert!(parse_hotkey("T").is_err());
        assert!(parse_hotkey("Ctrl+").is_err());
        assert!(parse_hotkey("Ctrl+BadKey").is_err());
    }

    #[test]
    fn offscreen_renders_all_pages_without_panic() {
        let mut app = TaskManApp::new(AppConfig::default(), false);
        let mut snap = Snapshot::default();
        snap.system.cpu = 32.5;
        snap.system.mem_total = 16 * 1024 * 1024 * 1024;
        snap.system.mem_used = 9 * 1024 * 1024 * 1024;
        snap.system.mem_available = 7 * 1024 * 1024 * 1024;
        snap.system.process_count = 2;
        snap.system.thread_count = 24;
        snap.system.handle_count = 1024;
        snap.system.uptime_ms = 3_661_000;
        let mut p1 = ProcessRow::default();
        p1.pid = 1001;
        p1.name = "Code.exe".into();
        p1.cpu = 12.4;
        p1.private_ws = 512 * 1024 * 1024;
        p1.app_window = true;
        let mut p2 = ProcessRow::default();
        p2.pid = 2002;
        p2.name = "svchost.exe".into();
        p2.cpu = 0.5;
        p2.private_ws = 32 * 1024 * 1024;
        p2.windows_core = true;
        snap.processes = vec![p1, p2];
        app.history.record(&snap);
        app.snapshot = Some(Arc::new(snap));
        app.startup_loaded = true;
        app.conn_loaded = true;

        let mut target = Offscreen::new(1340.0, 840.0, 1.0).expect("offscreen target");
        let mut ctx_light = Context::new(crate::theme::light_theme());
        let mut ctx_dark = Context::new(crate::theme::dark_theme());

        for page in [
            Page::Processes,
            Page::Performance,
            Page::Startup,
            Page::Connections,
            Page::Settings,
        ] {
            app.page = page;
            ctx_light.frame(&mut target, &mut app);
            ctx_dark.frame(&mut target, &mut app);
        }
        // Also exercise detail panel with a selected process and a grouped app.
        app.page = Page::Processes;
        app.selected_pid = Some(1001);
        ctx_light.frame(&mut target, &mut app);
    }

    #[test]
    fn app_grouping_aggregates_child_processes_like_taskmgr() {
        use argus_core::identity::ProcessBirthMs;
        let mut app = TaskManApp::new(AppConfig::default(), false);
        let mut snap = Snapshot::default();
        let mut parent = ProcessRow::default();
        parent.pid = 100;
        parent.ppid = 1;
        parent.create_time = ProcessBirthMs::from_raw(1_000_000);
        parent.name = "Antigravity.exe".into();
        parent.cpu = 0.5;
        parent.private_ws = 40 * 1024 * 1024;
        parent.app_window = true;

        let mut child = ProcessRow::default();
        child.pid = 200;
        child.ppid = 100;
        child.create_time = ProcessBirthMs::from_raw(1_001_000);
        child.name = "Antigravity.exe".into();
        child.cpu = 1.2;
        child.private_ws = 200 * 1024 * 1024;
        child.app_window = false;

        snap.processes = vec![parent, child];
        app.snapshot = Some(Arc::new(snap));

        let rows = app.build_process_rows();
        assert_eq!(rows.len(), 2, "expected 1 section header + 1 aggregated group");
        match &rows[0] {
            ProcessDisplayRow::SectionHeader { kind, count, mem, .. } => {
                assert_eq!(*kind, ProcessGroupKind::Apps);
                assert_eq!(*count, 1);
                assert_eq!(*mem, 240 * 1024 * 1024);
            }
            other => panic!("expected section header, got {other:?}"),
        }
        match &rows[1] {
            ProcessDisplayRow::GroupParent { count, cpu, mem, .. } => {
                assert_eq!(*count, 2);
                assert!((*cpu - 1.7).abs() < 0.01);
                assert_eq!(*mem, 240 * 1024 * 1024);
            }
            other => panic!("expected group parent, got {other:?}"),
        }
    }
}
