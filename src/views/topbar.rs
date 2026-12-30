use cpui::{IconName, Shortcut, Tone, Ui};

use crate::app::TaskManApp;
use crate::format::fmt_uptime;
use crate::model::Page;
use crate::theme::Palette;

pub fn render(app: &mut TaskManApp, ui: &mut Ui<'_>, pal: Palette) {
    let waker = ui.waker();
    let (win_w, _) = ui.window_size();
    let wide = win_w >= 960.0;
    let search_w = if wide { 240 } else { 160 };

    let (title, subtitle) = match app.page {
        Page::Processes => {
            let sub = if let Some(snap) = &app.snapshot {
                format!("{} 个进程", snap.system.process_count)
            } else {
                "正在采集系统数据...".to_string()
            };
            ("进程", sub)
        }
        Page::Performance => {
            let sub = if let Some(snap) = &app.snapshot {
                let s = &snap.system;
                format!(
                    "{} 线程 · {} 句柄 · 已运行 {}",
                    s.thread_count,
                    s.handle_count,
                    fmt_uptime(s.uptime_ms)
                )
            } else {
                "实时硬件与资源曲线".to_string()
            };
            ("性能", sub)
        }
        Page::Startup => (
            "启动",
            if app.startup_loaded {
                format!("共 {} 个启动项", app.startup_items.len())
            } else {
                "管理开机自动运行项".to_string()
            },
        ),
        Page::Connections => (
            "连接",
            if app.conn_loaded {
                format!("共 {} 条活动连接", app.connections.len())
            } else {
                "实时 TCP / UDP 网络连接".to_string()
            },
        ),
        Page::Settings => ("设置", "外观、采样频率、系统集成与快捷键".to_string()),
        Page::JumpList => (
            "快捷菜单",
            "自定义任务栏 TaskMan 图标右键菜单（Jump List，即时生效）".to_string(),
        ),
    };

    ui.row()
        .w_fill()
        .h(62)
        .pl(18)
        .pr(10)
        .gap(12)
        .items_center()
        .bg(pal.canvas_bg)
        .drag_window()
        .children(|ui| {
            // Left: Page title + live telemetry subtitle & inline device IPs
            ui.column().min_w(0).gap(2).children(|ui| {
                ui.text(title)
                    .text_size(22)
                    .font_bold()
                    .text_color(pal.text_primary)
                    .truncate();
                ui.row().min_w(0).gap(6).items_center().children(|ui| {
                    ui.text(subtitle)
                        .text_size(12)
                        .text_color(pal.text_tertiary)
                        .tabular_nums(true)
                        .truncate();

                    if app.page == Page::Processes {
                        ui.column().w(1).h(11).bg(pal.divider);

                        let pub_label = if app.public_ip_loading {
                            "获取中..."
                        } else {
                            app.public_ip.as_deref().unwrap_or("获取失败")
                        };
                        let pub_copyable = !app.public_ip_loading && app.public_ip.is_some();
                        ip_chip(
                            ui,
                            pal,
                            IconName::Globe,
                            pub_label,
                            pub_copyable,
                            "公网 IP · 点击复制",
                        );

                        let (_, refresh_resp) = ui
                            .row()
                            .p(2)
                            .rounded(4)
                            .items_center()
                            .hover(|s| s.bg(pal.subtle_bg))
                            .children_with_response(|ui| {
                                ui.icon(IconName::Refresh)
                                    .size(11)
                                    .text_color(if app.public_ip_loading {
                                        pal.accent_text
                                    } else {
                                        pal.text_tertiary
                                    })
                                    .tooltip("刷新公网 IP");
                            });
                        if refresh_resp.clicked() {
                            app.refresh_public_ip(waker.clone());
                        }

                        let (inline_lan, more_lan): (Option<&String>, &[String]) = if wide {
                            (app.lan_ips.first(), app.lan_ips.get(1..).unwrap_or(&[]))
                        } else {
                            (None, app.lan_ips.as_slice())
                        };

                        if let Some(ip) = inline_lan {
                            ip_chip(
                                ui,
                                pal,
                                IconName::Wifi,
                                ip,
                                true,
                                "局域网 IP · 点击复制",
                            );
                        }

                        if !more_lan.is_empty() {
                            let tip = format!("更多局域网 IP ({})", more_lan.len());
                            let (_, more_resp) = ui
                                .row()
                                .px(3)
                                .py(2)
                                .rounded(4)
                                .items_center()
                                .hover(|s| s.bg(pal.subtle_bg))
                                .children_with_response(|ui| {
                                    ui.icon(IconName::ChevronDown)
                                        .size(11)
                                        .text_color(pal.text_tertiary)
                                        .tooltip(tip);
                                });
                            let mut copied: Option<String> = None;
                            ui.dropdown_menu(&more_resp).children(|ui| {
                                for ip in more_lan {
                                    if ui.menu_item(ip).icon(IconName::Wifi).clicked() {
                                        copied = Some(ip.clone());
                                    }
                                }
                            });
                            if let Some(ip) = copied {
                                ui.copy_text(&ip);
                                ui.toast(format!("已复制：{ip}")).tone(Tone::Success);
                            }
                        }
                    }
                });
            });

            ui.spacer();

            // Search box (context-aware across Processes / Startup / Connections)
            let show_search =
                matches!(app.page, Page::Processes | Page::Startup | Page::Connections);
            if show_search {
                let placeholder = match app.page {
                    Page::Processes => "搜索名称、PID 或路径...",
                    Page::Startup => "搜索启动项、发布者或命令...",
                    Page::Connections => "搜索地址、端口、PID 或进程...",
                    _ => "搜索...",
                };
                ui.row().w(search_w).gap(4).items_center().children(|ui| {
                    let search = ui
                        .text_input(&mut app.search)
                        .placeholder(placeholder)
                        .w_fill()
                        .response();
                    if ui.shortcut_pressed(Shortcut::command('f')) {
                        ui.focus(&search);
                    }
                    if !app.search.is_empty()
                        && ui
                            .button("清除")
                            .icon(IconName::Close)
                            .icon_only()
                            .ghost()
                            .small()
                            .tooltip("清除搜索")
                            .clicked()
                    {
                        app.search.clear();
                    }
                });
            }

            // Compact quick action icons
            ui.row().gap(4).items_center().children(|ui| {
                if ui
                    .button("运行新任务")
                    .icon(IconName::Plus)
                    .icon_only()
                    .ghost()
                    .small()
                    .tooltip("运行新任务 (cmd / 程序路径)")
                    .clicked()
                {
                    app.run_task.as_admin = app.elevated;
                    ui.open_dialog("run_task");
                }

                if ui
                    .button("文件占用")
                    .icon(IconName::Lock)
                    .icon_only()
                    .ghost()
                    .small()
                    .tooltip("文件占用解锁 / 句柄查看器")
                    .clicked()
                {
                    ui.open_dialog("file_lock");
                }

                if ui
                    .button("系统任务管理器")
                    .icon(IconName::Monitor)
                    .icon_only()
                    .ghost()
                    .small()
                    .tooltip("打开 Windows 系统任务管理器 (taskmgr.exe)")
                    .clicked()
                {
                    #[cfg(windows)]
                    match crate::win::open_system_taskmgr() {
                        Ok(()) => app.toast("已启动 Windows 系统任务管理器", Tone::Neutral),
                        Err(e) => app.toast(e, Tone::Warning),
                    }
                }
            });

            ui.column().w(1).h(18).bg(pal.divider);

            // Minimal Windows caption buttons
            let is_max = ui.window_maximized();
            ui.row().gap(2).items_center().children(|ui| {
                let (_, min_resp) = ui
                    .row()
                    .w(32)
                    .h(28)
                    .rounded(6)
                    .items_center()
                    .justify_center()
                    .hover(|s| s.bg(pal.subtle_bg))
                    .children_with_response(|ui| {
                        ui.text("─").text_size(12).text_color(pal.text_secondary);
                    });
                if min_resp.clicked() {
                    ui.minimize_window();
                }

                let (_, max_resp) = ui
                    .row()
                    .w(32)
                    .h(28)
                    .rounded(6)
                    .items_center()
                    .justify_center()
                    .hover(|s| s.bg(pal.subtle_bg))
                    .children_with_response(|ui| {
                        ui.text(if is_max { "❐" } else { "□" })
                            .text_size(12)
                            .text_color(pal.text_secondary);
                    });
                if max_resp.clicked() {
                    ui.set_window_maximized(!is_max);
                }

                let (_, cls_resp) = ui
                    .row()
                    .w(34)
                    .h(28)
                    .rounded(6)
                    .items_center()
                    .justify_center()
                    .hover(|s| s.bg(pal.danger_soft))
                    .children_with_response(|ui| {
                        ui.text("×").text_size(14).text_color(pal.danger_text);
                    });
                if cls_resp.clicked() {
                    ui.request_close();
                }
            });
        });
}

fn ip_chip(
    ui: &mut Ui<'_>,
    pal: Palette,
    icon: IconName,
    text: &str,
    copyable: bool,
    tooltip: &str,
) {
    let (_, resp) = ui
        .row()
        .px(5)
        .py(1)
        .gap(4)
        .rounded(4)
        .items_center()
        .hover(|s| {
            if copyable {
                s.bg(pal.subtle_bg)
            } else {
                s
            }
        })
        .children_with_response(|ui| {
            ui.icon(icon).size(11).text_color(pal.text_tertiary);
            let label = ui
                .text(text)
                .text_size(11)
                .text_color(if copyable {
                    pal.text_secondary
                } else {
                    pal.text_tertiary
                })
                .tabular_nums(true)
                .truncate();
            if copyable {
                label.tooltip(tooltip);
            }
        });
    if copyable && resp.clicked() {
        ui.copy_text(text);
        ui.toast(format!("已复制：{text}")).tone(Tone::Success);
    }
}
