//! TaskMan 插件注册表。后续新增插件在 plugins/<name>/ 下实现并在此注册即可。

#[cfg(all(windows, feature = "plugin-taskbar"))]
#[path = "../plugins/taskbar/mod.rs"]
pub mod taskbar;

pub struct PluginEntry {
    pub label: String,
    pub toggle: Box<dyn Fn() + Send + Sync>,
    pub stop: Box<dyn FnOnce() + Send>,
}

pub fn start_all() -> Vec<PluginEntry> {
    #[allow(unused_mut)]
    let mut list = Vec::new();
    #[cfg(all(windows, feature = "plugin-taskbar"))]
    if let Some(p) = taskbar::start() {
        list.push(p);
    }
    list
}
