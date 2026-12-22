use cpui::{IconName, Tone, Ui};

use crate::app::TaskManApp;
use crate::config::ThemeMode;
use crate::model::Page;
use crate::theme::Palette;

pub fn render(app: &mut TaskManApp, ui: &mut Ui<'_>, pal: Palette) {
    let waker = ui.waker();

    ui.row()
        .w_fill()
        .h(46)
        .pl(12)
        .pr(6)
        .gap(8)
        .items_center()
        .bg(pal.header_bg)
        .drag_window()
        .children(|ui| {
            // App badge + name
            ui.row().gap(6).items_center().children(|ui| {
                ui.icon(IconName::Cpu).size(16).text_color(pal.accent);
                ui.text("TaskMan").text_size(14).font_bold().text_color(pal.text_primary);
            });

            ui.column().w(1).h(18).bg(pal.divider);

            // Top horizontal navigation tabs (Argus layout)
            ui.row().gap(3).items_center().children(|ui| {
                tab_btn(app, ui, pal, Page::Processes, "进程", &waker);
                tab_btn(app, ui, pal, Page::Performance, "性能", &waker);
                tab_btn(app, ui, pal, Page::Startup, "启动", &waker);
                tab_btn(app, ui, pal, Page::Connections, "连接", &waker);

                // Services button directly opens system services.msc (no in-app management).
                if ui
                    .button("服务 ↗")
                    .ghost()
                    .small()
                    .tooltip("直接打开 Windows 系统服务管理器 (services.msc)")
                    .clicked()
                {
                    #[cfg(windows)]
                    crate::win::open_services_msc();
                    app.toast("已启动系统服务管理器 (services.msc)", Tone::Neutral);
                }

                tab_btn(app, ui, pal, Page::Settings, "设置", &waker);
            });

            ui.spacer();

            // Search box (context-aware across Processes / Startup / Connections)
            let show_search = matches!(app.page, Page::Processes | Page::Startup | Page::Connections);
            if show_search {
                let placeholder = match app.page {
                    Page::Processes => "搜索名称、PID 或路径...",
                    Page::Startup => "搜索启动项、发布者或命令...",
                    Page::Connections => "搜索地址、端口、PID 或进程...",
                    _ => "搜索...",
                };
                ui.row()
                    .w(260)
                    .gap(4)
                    .items_center()
                    .children(|ui| {
                        ui.text_input(&mut app.search)
                            .placeholder(placeholder)
                            .w_fill();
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

            ui.spacer();

            // Right-side quick toolbar icons
            ui.row().gap(4).items_center().children(|ui| {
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

                if app.page == Page::Processes {
                    let icon = if app.cfg.show_detail_panel {
                        IconName::PanelRight
                    } else {
                        IconName::PanelRightCollapsed
                    };
                    if ui
                        .button("详情面板")
                        .icon(icon)
                        .icon_only()
                        .ghost()
                        .small()
                        .tooltip(if app.cfg.show_detail_panel {
                            "收起右侧本机配置 / 详情面板"
                        } else {
                            "展开右侧本机配置 / 详情面板"
                        })
                        .clicked()
                    {
                        app.cfg.show_detail_panel = !app.cfg.show_detail_panel;
                        app.cfg.save();
                    }
                }

                let (theme_icon, theme_tip) = match app.cfg.theme {
                    ThemeMode::System => (IconName::Contrast, "主题：跟随系统（点击切换）"),
                    ThemeMode::Light => (IconName::Sun, "主题：浅色（点击切换）"),
                    ThemeMode::Dark => (IconName::Moon, "主题：深色（点击切换）"),
                };
                if ui
                    .button("切换主题")
                    .icon(theme_icon)
                    .icon_only()
                    .ghost()
                    .small()
                    .tooltip(theme_tip)
                    .clicked()
                {
                    let next = app.cfg.theme.cycle();
                    app.set_theme(next);
                }
            });

            ui.column().w(1).h(18).bg(pal.divider);

            // Custom Windows caption buttons (Minimize / Maximize-Restore / Close)
            let is_max = ui.window_maximized();
            ui.row().gap(2).items_center().children(|ui| {
                let (_, min_resp) = ui
                    .row()
                    .w(36)
                    .h(30)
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
                    .w(36)
                    .h(30)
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
                    .w(38)
                    .h(30)
                    .rounded(6)
                    .items_center()
                    .justify_center()
                    .hover(|s| s.bg(pal.danger))
                    .children_with_response(|ui| {
                        ui.text("×").text_size(14).text_color(pal.text_secondary);
                    });
                if cls_resp.clicked() {
                    ui.request_close();
                }
            });
        });
}

fn tab_btn(
    app: &mut TaskManApp,
    ui: &mut Ui<'_>,
    pal: Palette,
    target: Page,
    label: &str,
    waker: &cpui::Waker,
) {
    let active = app.page == target;
    let (_, resp) = ui
        .row()
        .px(11)
        .py(5)
        .rounded(7)
        .bg(if active {
            pal.accent_soft
        } else {
            pal.header_bg.alpha(0.0)
        })
        .hover(|s| {
            if active {
                s.bg(pal.accent_soft)
            } else {
                s.bg(pal.subtle_bg)
            }
        })
        .children_with_response(|ui| {
            ui.text(label)
                .text_size(13)
                .text_color(if active {
                    pal.accent
                } else {
                    pal.text_secondary
                })
                .font_weight_if(active);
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

trait BoldIf {
    fn font_weight_if(self, cond: bool) -> Self;
}

impl BoldIf for cpui::Element<'_, '_, cpui::Text> {
    fn font_weight_if(self, cond: bool) -> Self {
        if cond { self.font_bold() } else { self }
    }
}
