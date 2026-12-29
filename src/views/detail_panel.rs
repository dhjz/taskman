use cpui::{IconName, Tone, Ui};

use crate::app::TaskManApp;
use crate::format::{fmt_bytes, fmt_percent, fmt_rate, fmt_signature};
use crate::theme::Palette;

pub fn render(app: &mut TaskManApp, ui: &mut Ui<'_>, pal: Palette) {
    let Some(p) = app.selected_process() else {
        return;
    };
    ui.scroll()
        .w_fill()
        .h_fill()
        .p(14)
        .gap(12)
        .rounded(12)
        .bg(pal.card_bg)
        .border(1.0, pal.border_soft)
        .children(|ui| {
            render_process_detail(app, ui, pal, &p);
        });
}

fn render_process_detail(
    app: &mut TaskManApp,
    ui: &mut Ui<'_>,
    pal: Palette,
    p: &argus_core::ProcessRow,
) {
    let icon_bmp = app.get_icon(p.icon);
    let display = p
        .description
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or(&p.name);

    ui.row()
        .w_fill()
        .gap(8)
        .items_center()
        .children(|ui| {
            if let Some(bmp) = icon_bmp {
                ui.image(&bmp).w(28).h(28);
            } else {
                ui.icon(IconName::Cpu).size(24).text_color(pal.accent);
            }
            ui.column().w_fill().min_w(0).gap(2).children(|ui| {
                ui.text(display)
                    .text_size(14)
                    .font_bold()
                    .text_color(pal.text_primary);
                ui.text(format!("{} · PID {}", p.name, p.pid))
                    .text_size(12)
                    .text_color(pal.text_tertiary)
                    .tabular_nums(true);
            });
            if ui
                .button("取消选择")
                .icon(IconName::Close)
                .icon_only()
                .ghost()
                .small()
                .tooltip("关闭进程详情")
                .clicked()
            {
                app.selected_pid = None;
                app.selected_proc_row = None;
                app.selected_group_key = None;
            }
        });

    // Executable path pinned at top (no scrolling needed), with copy & file actions.
    if let Some(path) = p.path.as_deref() {
        let file_name = std::path::Path::new(path)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(&p.name);
        ui.column()
            .w_fill()
            .p(8)
            .gap(6)
            .rounded(8)
            .bg(pal.subtle_bg)
            .children(|ui| {
                ui.text(path)
                    .text_size(12)
                    .text_color(pal.text_secondary)
                    .tooltip(path);
                ui.flow().w_fill().gap(4).children(|ui| {
                    if ui
                        .button("复制路径")
                        .icon(IconName::Copy)
                        .small()
                        .ghost()
                        .clicked()
                    {
                        ui.copy_text(path);
                        app.toast("已复制可执行文件路径", Tone::Success);
                    }
                    if ui
                        .button("复制文件名")
                        .icon(IconName::Copy)
                        .small()
                        .ghost()
                        .clicked()
                    {
                        ui.copy_text(file_name);
                        app.toast(format!("已复制文件名：{file_name}"), Tone::Success);
                    }
                    if ui
                        .button("打开位置")
                        .icon(IconName::FolderOpen)
                        .small()
                        .ghost()
                        .clicked()
                    {
                        #[cfg(windows)]
                        if let Err(e) = crate::win::open_file_location(path) {
                            app.toast(e, Tone::Warning);
                        }
                    }
                    if ui.button("属性").small().ghost().clicked() {
                        #[cfg(windows)]
                        if let Err(e) = crate::win::show_file_properties(path) {
                            app.toast(e, Tone::Warning);
                        }
                    }
                });
            });
    }

    ui.row().w_fill().gap(6).children(|ui| {
        if ui.button("结束任务").danger().small().clicked() {
            app.request_kill(p, false);
        }
        if ui.button("结束树").ghost().small().clicked() {
            app.request_kill(p, true);
        }
        if ui
            .button(if p.efficiency {
                "退出效率"
            } else {
                "效率模式"
            })
            .ghost()
            .small()
            .clicked()
        {
            app.set_efficiency(p, !p.efficiency);
        }
    });

    // If a grouped app row is selected, show live child processes with real-time CPU & Memory.
    let group_members = app.selected_group_members();
    if group_members.len() > 1
        && let Some(gkey) = app.selected_group_key.clone()
    {
        let total_cpu: f32 = group_members.iter().map(|m| m.cpu).sum();
        let total_mem: u64 = group_members.iter().map(|m| m.private_ws).sum();
        let total_disk: u64 = group_members
            .iter()
            .map(|m| m.disk_read.unwrap_or(m.io_read) + m.disk_write.unwrap_or(m.io_write))
            .sum();
        let total_net: u64 = group_members
            .iter()
            .map(|m| m.net_received + m.net_sent)
            .sum();
        let expanded = app.expanded_groups.contains(&gkey);

        info_card(
            ui,
            pal,
            &format!("子进程汇总 ({} 个)", group_members.len()),
            |ui| {
                kv(ui, pal, "总 CPU", &fmt_percent(total_cpu));
                kv(ui, pal, "总内存", &fmt_bytes(total_mem));
                kv(ui, pal, "总磁盘", &fmt_rate(total_disk));
                kv(ui, pal, "总网络", &fmt_rate(total_net));
                ui.row().w_fill().pt(4).children(|ui| {
                    if ui
                        .button(if expanded {
                            "在列表中折叠子进程"
                        } else {
                            "在列表中展开子进程"
                        })
                        .small()
                        .ghost()
                        .clicked()
                    {
                        if expanded {
                            app.expanded_groups.remove(&gkey);
                        } else {
                            app.expanded_groups.insert(gkey.clone());
                        }
                        app.mark_rows_dirty();
                    }
                });
            },
        );

        let mut picked_child: Option<u32> = None;
        info_card(ui, pal, "子进程实时占用", |ui| {
            for m in &group_members {
                let is_curr = m.pid == p.pid;
                let cname = m
                    .description
                    .as_deref()
                    .filter(|s| !s.is_empty())
                    .unwrap_or(&m.name);
                let (_, resp) = ui
                    .row()
                    .w_fill()
                    .px(6)
                    .py(4)
                    .gap(6)
                    .rounded(6)
                    .bg(if is_curr {
                        pal.accent_soft
                    } else {
                        pal.card_bg
                    })
                    .hover(|s| s.bg(pal.subtle_bg))
                    .items_center()
                    .children_with_response(|ui| {
                        ui.column().w_fill().gap(1).children(|ui| {
                            ui.row().gap(4).items_center().children(|ui| {
                                ui.text(cname)
                                    .text_size(13)
                                    .text_color(pal.text_primary)
                                    .truncate();
                                if m.efficiency {
                                    ui.text("🍃").text_size(13);
                                }
                            });
                            ui.text(format!("PID {}", m.pid))
                                .text_size(13)
                                .text_color(pal.text_tertiary)
                                .tabular_nums(true);
                        });
                        ui.column().items_end().gap(1).children(|ui| {
                            ui.text(fmt_percent(m.cpu))
                                .text_size(13)
                                .text_color(pal.text_primary)
                                .tabular_nums(true);
                            ui.text(fmt_bytes(m.private_ws))
                                .text_size(13)
                                .text_color(pal.text_secondary)
                                .tabular_nums(true);
                        });
                    });
                if resp.clicked() {
                    picked_child = Some(m.pid);
                }
            }
        });
        if let Some(cpid) = picked_child {
            app.selected_pid = Some(cpid);
        }
    }

    info_card(ui, pal, "实时资源", |ui| {
        kv(ui, pal, "CPU", &fmt_percent(p.cpu));
        kv(ui, pal, "专用工作集", &fmt_bytes(p.private_ws));
        kv(ui, pal, "总工作集", &fmt_bytes(p.working_set));
        kv(ui, pal, "提交大小", &fmt_bytes(p.commit));
        kv(
            ui,
            pal,
            "磁盘 读/写",
            &format!(
                "{} / {}",
                fmt_rate(p.disk_read.unwrap_or(p.io_read)),
                fmt_rate(p.disk_write.unwrap_or(p.io_write))
            ),
        );
        kv(
            ui,
            pal,
            "网络 收/发",
            &format!("{} / {}", fmt_rate(p.net_received), fmt_rate(p.net_sent)),
        );
        kv(ui, pal, "GPU", &fmt_percent(p.gpu));
        kv(
            ui,
            pal,
            "线程 / 句柄",
            &format!("{} / {}", p.threads, p.handles),
        );
    });

    info_card(ui, pal, "进程信息", |ui| {
        let parent_alive = app.has_live_parent(p);
        let mut jump_parent = false;
        ui.row().w_fill().items_center().children(|ui| {
            ui.text("PID / 父 PID")
                .text_size(13)
                .text_color(pal.text_secondary);
            ui.spacer();
            ui.text(format!("{} / ", p.pid))
                .text_size(13)
                .text_color(pal.text_primary)
                .tabular_nums(true);
            if parent_alive {
                let (_, resp) = ui
                    .row()
                    .px(4)
                    .py(1)
                    .rounded(4)
                    .hover(|s| s.bg(pal.subtle_bg))
                    .children_with_response(|ui| {
                        ui.text(p.ppid.to_string())
                            .text_size(13)
                            .text_color(pal.accent_text)
                            .tabular_nums(true);
                    });
                if resp.clicked() {
                    jump_parent = true;
                }
            } else if p.ppid == 0 {
                ui.text("0")
                    .text_size(13)
                    .text_color(pal.text_primary)
                    .tabular_nums(true);
            } else {
                ui.text(format!("{} (已退出)", p.ppid))
                    .text_size(13)
                    .text_color(pal.text_tertiary)
                    .tabular_nums(true);
            }
        });
        if jump_parent {
            app.jump_to_parent_process(p);
        }
        kv(ui, pal, "会话 ID", &p.session_id.to_string());
        kv(ui, pal, "基础优先级", &p.base_priority.to_string());
        kv(ui, pal, "数字签名", fmt_signature(p.signature.as_deref()));
        if let Some(c) = p.company.as_deref().filter(|s| !s.is_empty()) {
            kv(ui, pal, "发布者", c);
        }
        if let Some(v) = p.version.as_deref().filter(|s| !s.is_empty()) {
            kv(ui, pal, "版本", v);
        }
    });
}

fn info_card(ui: &mut Ui<'_>, pal: Palette, title: &str, body: impl FnOnce(&mut Ui<'_>)) {
    ui.column()
        .w_fill()
        .pt(8)
        .gap(5)
        .children(|ui| {
            ui.row().w_fill().h(1).bg(pal.divider);
            ui.text(title)
                .mt(4)
                .text_size(12)
                .font_bold()
                .text_color(pal.text_tertiary);
            body(ui);
        });
}

fn kv(ui: &mut Ui<'_>, pal: Palette, k: &str, v: &str) {
    ui.row().w_fill().items_center().children(|ui| {
        ui.text(k).text_size(13).text_color(pal.text_secondary);
        ui.spacer();
        ui.text(v)
            .text_size(13)
            .text_color(pal.text_primary)
            .tabular_nums(true);
    });
}
