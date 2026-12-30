use cpui::{IconName, Tone, Ui};

use crate::app::TaskManApp;
use crate::config::ThemeMode;
use crate::theme::Palette;

pub fn render(app: &mut TaskManApp, ui: &mut Ui<'_>, pal: Palette) {
    ui.scroll()
        .w_fill()
        .h_fill()
        .px(20)
        .pb(20)
        .bg(pal.canvas_bg)
        .children(|ui| {
            ui.column()
                .w_fill()
                .items_center()
                .gap(14)
                .children(|ui| {
                    // Appearance & refresh
            section_card(ui, pal, "外观与刷新", |ui| {
                row_item(
                    ui,
                    pal,
                    "界面主题",
                    "全局零动画（motion = 0.0），切换立即生效",
                    |ui| {
                        for (mode, label) in [
                            (ThemeMode::System, "跟随系统"),
                            (ThemeMode::Light, "浅色"),
                            (ThemeMode::Dark, "深色"),
                        ] {
                            let active = app.cfg.theme == mode;
                            if active {
                                if ui.button(label).primary().small().clicked() {
                                    app.set_theme(mode);
                                }
                            } else if ui.button(label).ghost().small().clicked() {
                                app.set_theme(mode);
                            }
                        }
                    },
                );

                ui.row().w_fill().h(1).bg(pal.divider);

                row_item(ui, pal, "默认刷新频率", "隐藏到托盘时自动暂停界面重绘", |ui| {
                    for (ms, label) in [
                        (500u64, "0.5s"),
                        (1000, "1s"),
                        (2000, "2s"),
                        (5000, "5s"),
                    ] {
                        let active = app.cfg.refresh_ms == ms;
                        if active {
                            if ui.button(label).primary().small().clicked() {
                                app.set_refresh_ms(ms);
                            }
                        } else if ui.button(label).ghost().small().clicked() {
                            app.set_refresh_ms(ms);
                        }
                    }
                });

                ui.row().w_fill().h(1).bg(pal.divider);

                let prev_tray = app.cfg.close_to_tray;
                row_item(
                    ui,
                    pal,
                    "关闭窗口时最小化到托盘",
                    "保持全局快捷键与快速唤醒可用；右键托盘图标可彻底退出",
                    |ui| {
                        ui.switch(&mut app.cfg.close_to_tray, "");
                    },
                );
                if app.cfg.close_to_tray != prev_tray {
                    app.cfg.save();
                }

                ui.row().w_fill().h(1).bg(pal.divider);

                let prev_show = app.cfg.show_on_startup;
                row_item(
                    ui,
                    pal,
                    "启动时显示主窗口",
                    "关闭后直接运行将静默启动到系统托盘（可通过托盘或全局快捷键唤醒）",
                    |ui| {
                        ui.switch(&mut app.cfg.show_on_startup, "");
                    },
                );
                if app.cfg.show_on_startup != prev_show {
                    app.cfg.save();
                }

                ui.row().w_fill().h(1).bg(pal.divider);

                let prev_confirm = app.cfg.confirm_kill;
                row_item(
                    ui,
                    pal,
                    "结束进程前二次确认",
                    "避免误操作关闭未保存的应用",
                    |ui| {
                        ui.switch(&mut app.cfg.confirm_kill, "");
                    },
                );
                if app.cfg.confirm_kill != prev_confirm {
                    app.cfg.save();
                }

                ui.row().w_fill().h(1).bg(pal.divider);

                let prev_compact = app.cfg.kpi_compact;
                row_item(
                    ui,
                    pal,
                    "KPI 面板简洁模式",
                    "开启后隐藏 KPI 卡片第 4 行硬件型号信息（默认开启）",
                    |ui| {
                        ui.switch(&mut app.cfg.kpi_compact, "");
                    },
                );
                if app.cfg.kpi_compact != prev_compact {
                    app.cfg.save();
                }
            });

            // System integration: autostart, IFEO replace & custom global hotkey
            section_card(ui, pal, "系统集成与快捷键", |ui| {
                let mut autostart_val = app.autostart;
                row_item(
                    ui,
                    pal,
                    "开机自动启动",
                    "登录 Windows 时自动在托盘后台启动（HKCU Run，无需管理员权限）",
                    |ui| {
                        ui.switch(&mut autostart_val, "");
                    },
                );
                if autostart_val != app.autostart {
                    app.toggle_autostart(autostart_val);
                }

                ui.row().w_fill().h(1).bg(pal.divider);

                let mut replace_val = app.taskmgr_replaced;
                ui.column().w_fill().gap(4).children(|ui| {
                    ui.checkbox(
                        &mut replace_val,
                        "接管 Ctrl+Shift+Esc，替代 Windows 系统原生任务管理器 (IFEO)",
                    );
                    ui.text("通过写入 HKLM\\...\\Image File Execution Options\\taskmgr.exe 实现，切换时将请求单次管理员授权。取消勾选后立即恢复系统原生任务管理器。")
                        .text_size(12)
                        .text_color(pal.text_tertiary);
                });
                if replace_val != app.taskmgr_replaced {
                    app.toggle_taskmgr_replace(replace_val);
                }

                ui.row().w_fill().h(1).bg(pal.divider);

                ui.column().w_fill().gap(6).children(|ui| {
                    ui.text("自定义全局唤醒快捷键")
                        .text_size(13)
                        .font_bold()
                        .text_color(pal.text_primary);
                    ui.text("按下快捷键可一键切换显示 / 隐藏窗口；支持 Ctrl / Alt / Shift / Win + 字母 / 数字 / F1-F12（如 Ctrl+Alt+T、Ctrl+Shift+F9），留空则禁用。")
                        .text_size(12)
                        .text_color(pal.text_tertiary);
                    ui.row().gap(8).items_center().children(|ui| {
                        ui.text_input(&mut app.hotkey_draft)
                            .placeholder("例如：Ctrl+Alt+T")
                            .w(240);
                        if ui.button("应用").primary().small().clicked() {
                            app.apply_hotkey_draft();
                        }
                        if !app.hotkey_draft.is_empty()
                            && ui.button("清除").ghost().small().clicked()
                        {
                            app.hotkey_draft.clear();
                            app.apply_hotkey_draft();
                        }
                    });
                    if let Some(err) = &app.hotkey_error {
                        ui.text(err).text_size(12).text_color(pal.danger_text);
                    }
                });
            });

            #[cfg(all(windows, feature = "plugin-taskbar"))]
            render_taskbar_plugin_card(app, ui, pal);

            // Privileges & system shortcuts
            section_card(ui, pal, "权限与系统工具", |ui| {
                row_item(
                    ui,
                    pal,
                    if app.elevated {
                        "当前权限：管理员"
                    } else {
                        "当前权限：标准权限（普通用户）"
                    },
                    if app.elevated {
                        "已解锁完整进程操作、每进程磁盘/网络统计及 HKLM 启动项管理"
                    } else {
                        "部分系统进程操作、每进程网络流量、HKLM 启动项需要管理员权限"
                    },
                    |ui| {
                        if !app.elevated
                            && ui
                                .button("以管理员身份重启")
                                .icon(IconName::ShieldCheck)
                                .primary()
                                .small()
                                .clicked()
                        {
                            app.trigger_relaunch_admin();
                        }
                    },
                );

                ui.row().w_fill().h(1).bg(pal.divider);

                row_item(
                    ui,
                    pal,
                    "Windows 系统服务",
                    "TaskMan 不内置服务管理，点击直接打开系统自带 services.msc",
                    |ui| {
                        if ui.button("打开 services.msc").ghost().small().clicked() {
                            #[cfg(windows)]
                            crate::win::open_services_msc();
                            app.toast("已启动系统服务管理器", Tone::Neutral);
                        }
                    },
                );
            });

            // About & updates
            section_card(ui, pal, "关于与更新", |ui| {
                row_item(
                    ui,
                    pal,
                    "软件更新",
                    &format!("当前版本：v{}", crate::updater::current_version()),
                    |ui| {
                        if ui
                            .button("检查更新")
                            .primary()
                            .small()
                            .clicked()
                        {
                            app.start_check_update();
                        }
                    },
                );

                ui.row().w_fill().h(1).bg(pal.divider);

                row_item(
                    ui,
                    pal,
                    "更新镜像",
                    "用于加速 GitHub Release 检查与下载，留空为直连 GitHub",
                    |ui| {
                        let cur = app.cfg.update_mirror.trim().to_string();
                        let in_presets = crate::updater::MIRROR_PRESETS
                            .iter()
                            .any(|(u, _)| *u == cur);
                        let mut selected = if in_presets {
                            cur.clone()
                        } else {
                            "__custom__".into()
                        };
                        let mut opts: Vec<(String, &'static str)> = crate::updater::MIRROR_PRESETS
                            .iter()
                            .map(|(u, label)| ((*u).to_string(), *label))
                            .collect();
                        if !in_presets {
                            opts.push(("__custom__".into(), "自定义"));
                        }
                        let mut changed = false;
                        if ui.select(&mut selected, &opts).small().changed()
                            && selected != "__custom__"
                        {
                            app.cfg.update_mirror = selected;
                            changed = true;
                        }
                        if ui
                            .text_input(&mut app.cfg.update_mirror)
                            .placeholder("https://...")
                            .w(180)
                            .changed()
                        {
                            changed = true;
                        }
                        if changed {
                            app.cfg.save();
                        }
                    },
                );

                ui.row().w_fill().h(1).bg(pal.divider);

                ui.text(format!("TaskMan v{}", env!("CARGO_PKG_VERSION")))
                    .text_size(13)
                    .font_bold()
                    .text_color(pal.text_primary);
                ui.text("原生纯 CPU 渲染 Windows 任务管理器，界面基于 CPUI 0.4.3 构建。")
                    .text_size(12)
                    .text_color(pal.text_secondary);
                ui.text("后端数据采集与视图逻辑模块原样复用自 Ray-lea/Argus (v0.9.2, commit fe40cfc07918d2ac4351ac3c384fc4f2dafc2396)，遵循 AGPL-3.0-or-later 协议。")
                    .text_size(12)
                    .text_color(pal.text_tertiary);
                ui.text("TaskMan 仓库：https://github.com/dhjz/taskman")
                    .text_size(12)
                    .font_bold()
                    .text_color(pal.accent_text);
                ui.text("上游模块：https://github.com/Ray-lea/Argus")
                    .text_size(12)
                    .text_color(pal.text_tertiary);
            });
                });
        });
}

#[cfg(all(windows, feature = "plugin-taskbar"))]
fn render_taskbar_plugin_card(app: &mut TaskManApp, ui: &mut Ui<'_>, pal: Palette) {
    use crate::plugins::taskbar::config::{
        ICON_COLOR_PRESETS, TaskbarIcon, TaskbarPosition, parse_hex_color,
    };

    let apply_now = |app: &mut TaskManApp, ok_msg: &str| {
        app.taskbar_cfg.save_to_app(&mut app.cfg);
        crate::plugins::taskbar::reload(app.taskbar_cfg.clone());
        app.toast(ok_msg, Tone::Success);
    };

    section_card(ui, pal, "任务栏快捷菜单", |ui| {
        let prev_enabled = app.taskbar_cfg.enabled;
        row_item(
            ui,
            pal,
            "在任务栏显示快捷菜单按钮",
            "点击弹出与 JumpList 共用的系统快捷菜单；修改实时生效并保存到 data/config.json",
            |ui| {
                ui.switch(&mut app.taskbar_cfg.enabled, "");
            },
        );
        if app.taskbar_cfg.enabled != prev_enabled {
            let msg = if app.taskbar_cfg.enabled {
                "已显示任务栏快捷菜单"
            } else {
                "已隐藏任务栏快捷菜单"
            };
            apply_now(app, msg);
        }

        ui.row().w_fill().h(1).bg(pal.divider);

        let mut picked_pos: Option<TaskbarPosition> = None;
        row_item(
            ui,
            pal,
            "显示位置",
            "支持任务栏左侧、Win11 居中图标左侧、通知区域左侧或自定义 X 坐标",
            |ui| {
                for (pos, label) in [
                    (TaskbarPosition::Left, "左侧"),
                    (TaskbarPosition::Center, "居中左侧"),
                    (TaskbarPosition::Right, "右侧"),
                    (TaskbarPosition::Custom, "自定义"),
                ] {
                    let active = app.taskbar_cfg.position == pos;
                    let clicked = if active {
                        ui.button(label).primary().small().clicked()
                    } else {
                        ui.button(label).ghost().small().clicked()
                    };
                    if clicked && !active {
                        picked_pos = Some(pos);
                    }
                }
            },
        );
        if let Some(pos) = picked_pos {
            app.taskbar_cfg.position = pos;
            if pos == TaskbarPosition::Custom && app.taskbar_cfg.offset_x < 10 {
                app.taskbar_cfg.offset_x = 180;
            }
            apply_now(app, "已更新任务栏快捷菜单位置");
        }

        ui.row().w_fill().h(1).bg(pal.divider);

        let mut selected_icon = app.taskbar_cfg.icon.as_str().to_string();
        let icon_opts: Vec<(String, &'static str)> = TaskbarIcon::ALL
            .iter()
            .map(|(_, val, label)| ((*val).to_string(), *label))
            .collect();
        row_item(
            ui,
            pal,
            "图标样式",
            "实时切换任务栏快捷菜单图标（抗锯齿矢量绘制）",
            |ui| {
                if ui.select(&mut selected_icon, &icon_opts).small().changed() {
                    app.taskbar_cfg.icon = TaskbarIcon::from_str(&selected_icon);
                    apply_now(app, "已切换图标样式");
                }
            },
        );

        ui.row().w_fill().h(1).bg(pal.divider);

        let mut picked_color: Option<&'static str> = None;
        row_item(
            ui,
            pal,
            "图标颜色",
            "可选主题色或跟随任务栏深浅色自动黑白",
            |ui| {
                let cur = app.taskbar_cfg.icon_color.trim().to_ascii_uppercase();
                for &(hex, name) in ICON_COLOR_PRESETS {
                    let active = cur == hex.to_ascii_uppercase();
                    if let Some((r, g, b)) = parse_hex_color(hex) {
                        let c = cpui::Color::hex(
                            ((r as u32) << 16) | ((g as u32) << 8) | (b as u32),
                        );
                        let (_, resp) = ui
                            .row()
                            .w(22)
                            .h(22)
                            .rounded(11)
                            .bg(c)
                            .border(
                                if active { 2.0 } else { 1.0 },
                                if active {
                                    pal.text_primary
                                } else {
                                    pal.border_soft
                                },
                            )
                            .children_with_response(|_| {});
                        if resp.clicked() && !active {
                            picked_color = Some(hex);
                        }
                    } else {
                        let clicked = if active {
                            ui.button(name).primary().small().clicked()
                        } else {
                            ui.button(name).ghost().small().clicked()
                        };
                        if clicked && !active {
                            picked_color = Some(hex);
                        }
                    }
                }
            },
        );
        if let Some(hex) = picked_color {
            app.taskbar_cfg.icon_color = hex.to_string();
            apply_now(app, "已切换图标颜色");
        }

        ui.row().w_fill().h(1).bg(pal.divider);

        let offset_label = if app.taskbar_cfg.position == TaskbarPosition::Custom {
            "自定义 X 坐标 (px)"
        } else {
            "水平偏移 (px)"
        };
        let offset_desc = match app.taskbar_cfg.position {
            TaskbarPosition::Custom => "拖动实时预览距任务栏最左侧的像素位置",
            TaskbarPosition::Left => "拖动实时预览距任务栏最左侧的间距",
            TaskbarPosition::Center => "拖动实时预览距 Win11 居中图标左侧的间距",
            TaskbarPosition::Right => "拖动实时预览距通知区域左侧的间距",
        };
        let (min_off, max_off) = if app.taskbar_cfg.position == TaskbarPosition::Custom {
            (0.0f32, 1920.0f32.max(app.taskbar_cfg.offset_x as f32))
        } else {
            (-200.0f32, 600.0f32.max(app.taskbar_cfg.offset_x as f32))
        };
        let mut off_val = app.taskbar_cfg.offset_x as f32;
        row_item(ui, pal, offset_label, offset_desc, |ui| {
            let changed = ui
                .slider(&mut off_val, min_off..=max_off)
                .step(1.0)
                .w(200)
                .changed();
            ui.text(format!("{} px", off_val.round() as i32))
                .w(54)
                .text_size(12)
                .text_color(pal.text_secondary)
                .tabular_nums(true);
            if changed {
                app.taskbar_cfg.offset_x = off_val.round() as i32;
                app.taskbar_cfg.save_to_app(&mut app.cfg);
                crate::plugins::taskbar::reload(app.taskbar_cfg.clone());
            }
        });

        ui.row().w_fill().h(1).bg(pal.divider);

        let mut next_icon_sz: Option<i32> = None;
        row_item(ui, pal, "图标大小 (px)", "支持直接输入或点按 ± 微调（12–36 px），实时生效", |ui| {
            if ui.button("−").ghost().small().clicked() {
                next_icon_sz = Some((app.taskbar_cfg.icon_size - 1).clamp(12, 36));
            }
            if ui
                .text_input(&mut app.taskbar_icon_size_draft)
                .w(54)
                .changed()
                && let Ok(v) = app.taskbar_icon_size_draft.trim().parse::<i32>()
                && (12..=36).contains(&v)
            {
                next_icon_sz = Some(v);
            }
            if ui.button("+").ghost().small().clicked() {
                next_icon_sz = Some((app.taskbar_cfg.icon_size + 1).clamp(12, 36));
            }
            ui.text("px")
                .text_size(12)
                .text_color(pal.text_tertiary);
        });
        if let Some(sz) = next_icon_sz {
            app.taskbar_cfg.icon_size = sz;
            app.taskbar_icon_size_draft = sz.to_string();
            app.taskbar_cfg.save_to_app(&mut app.cfg);
            crate::plugins::taskbar::reload(app.taskbar_cfg.clone());
        }

        ui.row().w_fill().h(1).bg(pal.divider);

        let mut width_val = app.taskbar_cfg.width as f32;
        row_item(ui, pal, "按钮宽度 (px)", "拖动实时预览任务栏快捷菜单按钮宽度", |ui| {
            let changed = ui
                .slider(&mut width_val, 24.0..=160.0)
                .step(1.0)
                .w(200)
                .changed();
            ui.text(format!("{} px", width_val.round() as i32))
                .w(54)
                .text_size(12)
                .text_color(pal.text_secondary)
                .tabular_nums(true);
            if changed {
                app.taskbar_cfg.width = width_val.round() as i32;
                app.taskbar_cfg.save_to_app(&mut app.cfg);
                crate::plugins::taskbar::reload(app.taskbar_cfg.clone());
            }
        });
    });
}

fn section_card(ui: &mut Ui<'_>, pal: Palette, title: &str, body: impl FnOnce(&mut Ui<'_>)) {
    ui.column()
        .w_fill()
        .max_w(820)
        .p(18)
        .gap(12)
        .rounded(12)
        .bg(pal.card_bg)
        .border(1.0, pal.border_soft)
        .children(|ui| {
            ui.text(title)
                .text_size(13)
                .font_bold()
                .text_color(pal.text_primary);
            body(ui);
        });
}

fn row_item(
    ui: &mut Ui<'_>,
    pal: Palette,
    title: &str,
    desc: &str,
    right: impl FnOnce(&mut Ui<'_>),
) {
    ui.row()
        .w_fill()
        .gap(12)
        .items_center()
        .children(|ui| {
            ui.column().w_fill().gap(2).children(|ui| {
                ui.text(title).text_size(13).text_color(pal.text_primary);
                ui.text(desc).text_size(12).text_color(pal.text_tertiary);
            });
            ui.row().gap(6).items_center().children(right);
        });
}
