use cpui::{IconName, Tone, Ui};

use crate::app::TaskManApp;
use crate::config::ThemeMode;
use crate::format::fmt_percent_int;
use crate::model::Page;
use crate::theme::Palette;

pub fn render(app: &mut TaskManApp, ui: &mut Ui<'_>, pal: Palette) {
    let waker = ui.waker();

    let (proc_badge, cpu_badge) = if let Some(snap) = &app.snapshot {
        (
            Some(snap.system.process_count.to_string()),
            Some(fmt_percent_int(snap.system.cpu)),
        )
    } else {
        (None, None)
    };
    let startup_badge = app
        .startup_loaded
        .then(|| app.startup_items.len().to_string());
    let conn_badge = app.conn_loaded.then(|| app.connections.len().to_string());

    ui.column()
        .w(176)
        .h_fill()
        .px(10)
        .pt(14)
        .pb(12)
        .gap(16)
        .bg(pal.sidebar_bg)
        .children(|ui| {
            // Brand header (draggable window handle)
            ui.row()
                .w_fill()
                .px(6)
                .gap(8)
                .items_center()
                .drag_window()
                .children(|ui| {
                    ui.icon(IconName::Cpu).size(17).text_color(pal.accent);
                    ui.text("TaskMan")
                        .text_size(15)
                        .font_bold()
                        .text_color(pal.text_primary);
                    ui.spacer();
                    ui.text(format!("v{}", env!("CARGO_PKG_VERSION")))
                        .text_size(11)
                        .text_color(pal.text_tertiary)
                        .tabular_nums(true);
                });

            // Primary navigation list with live telemetry badges
            ui.column().w_fill().gap(3).children(|ui| {
                nav_item(
                    app,
                    ui,
                    pal,
                    Page::Processes,
                    IconName::Layers,
                    "进程",
                    proc_badge.as_deref(),
                    &waker,
                );
                nav_item(
                    app,
                    ui,
                    pal,
                    Page::Performance,
                    IconName::Zap,
                    "性能",
                    cpu_badge.as_deref(),
                    &waker,
                );
                nav_item(
                    app,
                    ui,
                    pal,
                    Page::Startup,
                    IconName::Power,
                    "启动",
                    startup_badge.as_deref(),
                    &waker,
                );
                nav_item(
                    app,
                    ui,
                    pal,
                    Page::Connections,
                    IconName::Globe,
                    "连接",
                    conn_badge.as_deref(),
                    &waker,
                );
                nav_item(
                    app,
                    ui,
                    pal,
                    Page::Settings,
                    IconName::Settings,
                    "设置",
                    None,
                    &waker,
                );
                nav_item(
                    app,
                    ui,
                    pal,
                    Page::JumpList,
                    IconName::Menu,
                    "快捷菜单",
                    None,
                    &waker,
                );
            });

            // System section (scrollable so short windows stay clean)
            ui.scroll()
                .w_fill()
                .h_fill()
                .min_h(0)
                .gap(1)
                .children(|ui| {
                    ui.text("系统")
                        .mx(10)
                        .mb(2)
                        .text_size(11)
                        .font_bold()
                        .text_color(pal.text_tertiary);

                    system_tool_item(app, ui, pal, IconName::ShieldCheck, "系统服务", "services.msc", None);
                    system_tool_item(app, ui, pal, IconName::Modules, "控制面板", "control.exe", None);
                    system_tool_item(
                        app,
                        ui,
                        pal,
                        IconName::Wifi,
                        "网络共享中心",
                        "control.exe",
                        Some("/name Microsoft.NetworkAndSharingCenter"),
                    );
                    system_tool_item(
                        app,
                        ui,
                        pal,
                        IconName::FileKey,
                        "环境变量",
                        "SystemPropertiesAdvanced.exe",
                        None,
                    );
                    system_tool_item(app, ui, pal, IconName::ListTree, "注册表", "regedit.exe", None);
                    system_tool_item(
                        app,
                        ui,
                        pal,
                        IconName::LockKeyhole,
                        "本地组策略",
                        "gpedit.msc",
                        None,
                    );
                    system_tool_item(
                        app,
                        ui,
                        pal,
                        IconName::Package,
                        "程序和功能",
                        "control.exe",
                        Some("appwiz.cpl"),
                    );
                    system_tool_item(
                        app,
                        ui,
                        pal,
                        IconName::Wrench,
                        "设备管理器",
                        "devmgmt.msc",
                        None,
                    );
                    system_tool_item(
                        app,
                        ui,
                        pal,
                        IconName::Volume,
                        "声音设置",
                        "control.exe",
                        Some("mmsys.cpl"),
                    );
                    system_tool_item(
                        app,
                        ui,
                        pal,
                        IconName::Battery,
                        "电源选项",
                        "control.exe",
                        Some("powercfg.cpl"),
                    );
                    let hosts_path = format!(
                        r"{}\System32\drivers\etc\hosts",
                        std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into())
                    );
                    system_tool_item_ex(
                        app,
                        ui,
                        pal,
                        IconName::FileText,
                        "Hosts 文件",
                        "notepad.exe",
                        Some(&hosts_path),
                        true,
                    );
                });

            ui.row().w_fill().h(1).bg(pal.divider);

            // Bottom utility & status cluster (migrated from old bottom statusbar)
            ui.column().w_fill().gap(8).children(|ui| {
                // Privilege row
                if app.elevated {
                    ui.row().w_fill().px(4).items_center().children(|ui| {
                        ui.row()
                            .px(8)
                            .py(3)
                            .rounded(6)
                            .bg(pal.ok_soft)
                            .children(|ui| {
                                ui.text("管理员")
                                    .text_size(11)
                                    .font_bold()
                                    .text_color(pal.ok_text);
                            });
                        ui.spacer();
                        ui.text("完整权限")
                            .text_size(12)
                            .text_color(pal.text_tertiary);
                    });
                } else {
                    let (_, resp) = ui
                        .row()
                        .w_fill()
                        .px(6)
                        .py(4)
                        .rounded(7)
                        .items_center()
                        .bg(pal.subtle_bg)
                        .hover(|s| s.bg(pal.accent_soft))
                        .children_with_response(|ui| {
                            ui.icon(IconName::ShieldCheck)
                                .size(13)
                                .text_color(pal.text_secondary);
                            ui.text("标准权限")
                                .text_size(12)
                                .text_color(pal.text_secondary);
                            ui.spacer();
                            ui.text("提权")
                                .text_size(12)
                                .font_bold()
                                .text_color(pal.accent_text);
                        });
                    if resp.clicked() {
                        app.trigger_relaunch_admin();
                    }
                }

                // Pause / refresh interval row
                ui.row().w_fill().px(2).items_center().children(|ui| {
                    let (_, pause_resp) = ui
                        .row()
                        .px(6)
                        .py(4)
                        .gap(5)
                        .rounded(6)
                        .items_center()
                        .hover(|s| s.bg(pal.subtle_bg))
                        .children_with_response(|ui| {
                            ui.icon(if app.paused {
                                IconName::Play
                            } else {
                                IconName::Pause
                            })
                            .size(12)
                            .text_color(pal.text_secondary);
                            ui.text(if app.paused { "继续" } else { "暂停" })
                                .text_size(12)
                                .text_color(pal.text_secondary);
                        });
                    if pause_resp.clicked() {
                        app.toggle_paused();
                    }

                    ui.spacer();

                    let rate_label = if app.paused {
                        "已暂停".to_string()
                    } else {
                        match app.cfg.refresh_ms {
                            500 => "0.5s 刷新".into(),
                            1000 => "1s 刷新".into(),
                            2000 => "2s 刷新".into(),
                            5000 => "5s 刷新".into(),
                            other => format!("{:.1}s 刷新", other as f64 / 1000.0),
                        }
                    };
                    let (_, rate_resp) = ui
                        .row()
                        .px(6)
                        .py(4)
                        .rounded(6)
                        .items_center()
                        .hover(|s| s.bg(pal.subtle_bg))
                        .children_with_response(|ui| {
                            ui.text(rate_label)
                                .text_size(12)
                                .text_color(pal.text_tertiary)
                                .tabular_nums(true);
                        });
                    if rate_resp.clicked() {
                        let next = match app.cfg.refresh_ms {
                            500 => 1000,
                            1000 => 2000,
                            2000 => 5000,
                            _ => 500,
                        };
                        app.set_refresh_ms(next);
                    }
                });

                // Theme toggle row
                let (theme_icon, theme_label) = match app.cfg.theme {
                    ThemeMode::System => (IconName::Contrast, "跟随系统主题"),
                    ThemeMode::Light => (IconName::Sun, "浅色外观"),
                    ThemeMode::Dark => (IconName::Moon, "深色外观"),
                };
                let (_, theme_resp) = ui
                    .row()
                    .w_fill()
                    .px(6)
                    .py(4)
                    .rounded(6)
                    .items_center()
                    .hover(|s| s.bg(pal.subtle_bg))
                    .children_with_response(|ui| {
                        ui.text(theme_label)
                            .text_size(12)
                            .text_color(pal.text_tertiary);
                        ui.spacer();
                        ui.icon(theme_icon)
                            .size(14)
                            .text_color(pal.text_secondary);
                    });
                if theme_resp.clicked() {
                    let next = app.cfg.theme.cycle();
                    app.set_theme(next);
                }
            });
        });
}

#[allow(clippy::too_many_arguments)]
fn nav_item(
    app: &mut TaskManApp,
    ui: &mut Ui<'_>,
    pal: Palette,
    target: Page,
    icon: IconName,
    label: &str,
    badge: Option<&str>,
    waker: &cpui::Waker,
) {
    let active = app.page == target;
    let (_, resp) = ui
        .row()
        .w_fill()
        .px(10)
        .py(7)
        .gap(8)
        .rounded(8)
        .items_center()
        .bg(if active {
            pal.accent_soft
        } else {
            pal.sidebar_bg.alpha(0.0)
        })
        .hover(|s| {
            if active {
                s.bg(pal.accent_soft)
            } else {
                s.bg(pal.subtle_bg)
            }
        })
        .children_with_response(|ui| {
            ui.icon(icon).size(15).text_color(if active {
                pal.accent_text
            } else {
                pal.text_secondary
            });
            if active {
                ui.text(label)
                    .text_size(13)
                    .font_bold()
                    .text_color(pal.accent_text);
            } else {
                ui.text(label)
                    .text_size(13)
                    .text_color(pal.text_primary);
            }
            if let Some(b) = badge {
                ui.spacer();
                if active {
                    ui.text(b)
                        .text_size(12)
                        .font_bold()
                        .text_color(pal.accent_text)
                        .tabular_nums(true);
                } else {
                    ui.text(b)
                        .text_size(12)
                        .text_color(pal.text_tertiary)
                        .tabular_nums(true);
                }
            }
        });
    if resp.clicked() {
        app.page = target;
        if target == Page::Startup && !app.startup_loaded {
            app.refresh_startup(waker.clone());
        } else if target == Page::Connections && !app.conn_loaded {
            app.refresh_connections();
        }
    }
}

fn system_tool_item(
    app: &mut TaskManApp,
    ui: &mut Ui<'_>,
    pal: Palette,
    icon: IconName,
    label: &str,
    cmd: &str,
    params: Option<&str>,
) {
    system_tool_item_ex(app, ui, pal, icon, label, cmd, params, false);
}

#[allow(clippy::too_many_arguments)]
fn system_tool_item_ex(
    app: &mut TaskManApp,
    ui: &mut Ui<'_>,
    pal: Palette,
    icon: IconName,
    label: &str,
    cmd: &str,
    params: Option<&str>,
    as_admin: bool,
) {
    let (_, resp) = ui
        .row()
        .w_fill()
        .px(10)
        .py(5)
        .gap(8)
        .rounded(8)
        .items_center()
        .hover(|s| s.bg(pal.subtle_bg))
        .children_with_response(|ui| {
            ui.icon(icon).size(14).text_color(pal.text_secondary);
            ui.text(label)
                .text_size(13)
                .text_color(pal.text_secondary);
            ui.spacer();
            ui.icon(IconName::ExternalLink)
                .size(11)
                .text_color(pal.text_tertiary);
        });
    if resp.clicked() {
        #[cfg(windows)]
        let res = if as_admin && !app.elevated {
            crate::win::open_system_tool_as_admin(cmd, params)
        } else {
            crate::win::open_system_tool(cmd, params)
        };
        #[cfg(windows)]
        match res {
            Ok(()) => app.toast(format!("已启动{label} ({cmd})"), Tone::Neutral),
            Err(e) => app.toast(e, Tone::Warning),
        }
        #[cfg(not(windows))]
        let _ = (cmd, params, as_admin);
    }
}
