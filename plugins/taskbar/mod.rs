//! 任务栏快捷菜单插件入口。

pub mod config;
mod win;

use std::sync::{Arc, Mutex, OnceLock};

use crate::plugins::PluginEntry;

static ACTIVE_CTRL: OnceLock<Mutex<Option<Arc<Mutex<Option<win::TaskbarController>>>>>> =
    OnceLock::new();

pub fn reload(cfg: config::TaskbarConfig) {
    if let Some(slot) = ACTIVE_CTRL.get()
        && let Ok(g) = slot.lock()
        && let Some(ctrl_arc) = g.as_ref()
        && let Ok(cg) = ctrl_arc.lock()
        && let Some(ctrl) = cg.as_ref()
    {
        ctrl.reload(cfg);
    }
}

pub fn start() -> Option<PluginEntry> {
    let cfg = config::TaskbarConfig::load();
    let ctrl = win::spawn(cfg)?;
    let ctrl = Arc::new(Mutex::new(Some(ctrl)));
    if let Ok(mut g) = ACTIVE_CTRL.get_or_init(|| Mutex::new(None)).lock() {
        *g = Some(ctrl.clone());
    }
    let toggle_ctrl = ctrl.clone();
    let stop_ctrl = ctrl;
    Some(PluginEntry {
        label: "显示/隐藏任务栏快捷菜单".into(),
        toggle: Box::new(move || {
            if let Ok(guard) = toggle_ctrl.lock()
                && let Some(c) = guard.as_ref()
            {
                c.toggle();
            }
        }),
        stop: Box::new(move || {
            if let Some(slot) = ACTIVE_CTRL.get()
                && let Ok(mut g) = slot.lock()
            {
                *g = None;
            }
            if let Ok(mut guard) = stop_ctrl.lock()
                && let Some(mut c) = guard.take()
            {
                c.shutdown();
            }
        }),
    })
}
