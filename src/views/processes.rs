use cpui::{Align, IconName, Sizing, TableColumn, Tone, Ui};

use crate::app::TaskManApp;
use crate::format::{
    disk_bus_zh, fmt_bytes, fmt_link_speed, fmt_mhz, fmt_percent, fmt_percent_int, fmt_rate,
    fmt_rate_short, fmt_temp, fmt_watts, nic_kind_zh,
};
use crate::model::{Page, PerfDevice, ProcessDisplayRow};
use crate::theme::Palette;

use super::detail_panel;

pub fn render(app: &mut TaskManApp, ui: &mut Ui<'_>, pal: Palette) {
    ui.column()
        .w_fill()
        .h_fill()
        .px(16)
        .pb(14)
        .gap(12)
        .children(|ui| {
            // Unified 5-column KPI + inline host-spec cards (aligned per column, 4 rows each)
            render_kpi_strip(app, ui, pal);

            // Full-width process table; right process detail panel appears on demand when a process is selected.
            if app.selected_process().is_some() {
                let mut dw = app.cfg.detail_panel_width as f32;
                ui.resizable(&mut dw)
                    .size_second()
                    .min(250.0)
                    .max(460.0)
                    .min_rest(520.0)
                    .first(|ui| {
                        ui.column()
                            .w_fill()
                            .h_fill()
                            .pr(10)
                            .children(|ui| render_process_pane(app, ui, pal));
                    })
                    .second(|ui| detail_panel::render(app, ui, pal));
                let new_w = dw.round() as u32;
                if new_w != app.cfg.detail_panel_width {
                    app.cfg.detail_panel_width = new_w;
                }
            } else {
                render_process_pane(app, ui, pal);
            }
        });
}

fn render_kpi_strip(app: &mut TaskManApp, ui: &mut Ui<'_>, pal: Palette) {
    let Some(snap) = app.snapshot.clone() else {
        ui.row()
            .w_fill()
            .h(74)
            .px(12)
            .items_center()
            .children(|ui| {
                ui.text("正在初始化系统采集器...")
                    .text_size(13)
                    .text_color(pal.text_tertiary);
            });
        return;
    };

    let sys = &snap.system;
    let hw = &snap.hardware;

    // CPU
    let cpu_pct = fmt_percent_int(sys.cpu);
    let cpu_temp = hw.cpu_sensors.as_ref().and_then(|s| s.history_celsius());
    let cpu_unit = {
        let mut parts = Vec::new();
        parts.push(fmt_mhz(hw.cpu_mhz));
        if let Some(w) = hw.power.package {
            parts.push(fmt_watts(Some(w)));
        }
        if let Some(t) = cpu_temp {
            parts.push(fmt_temp(Some(t)));
        }
        parts.join(" · ")
    };
    let cpu_line3 = format!(
        "{}核 {}线程 · 基准 {}",
        hw.cpu.cores,
        hw.cpu.logical,
        fmt_mhz(Some(hw.cpu.base_mhz))
    );
    let cpu_line4 = if hw.cpu.name.is_empty() {
        "未知处理器".to_string()
    } else {
        hw.cpu.name.clone()
    };

    // Memory
    let mem_pct = if sys.mem_total > 0 {
        sys.mem_used as f32 / sys.mem_total as f32 * 100.0
    } else {
        0.0
    };
    let mem_pct_str = fmt_percent_int(mem_pct);
    let mem_total_str = format!(
        "{:.1} GB",
        sys.mem_total as f64 / (1024.0 * 1024.0 * 1024.0)
    );
    let mem_used_unit = format!(
        "/ {:.1} GB",
        sys.mem_used as f64 / (1024.0 * 1024.0 * 1024.0)
    );
    let mem_line3 = format!(
        "可用 {} · 提交 {}",
        fmt_bytes(sys.mem_available),
        fmt_bytes(sys.commit_used)
    );
    let mem_line4 = {
        let mut parts = Vec::new();
        parts.push(hw.memory.kind.as_deref().unwrap_or("RAM").to_string());
        if let Some(sp) = hw.memory.speed {
            parts.push(format!("{sp} MT/s"));
        }
        if hw.memory.slots_total > 0 {
            parts.push(format!(
                "插槽 {}/{}",
                hw.memory.slots_used, hw.memory.slots_total
            ));
        }
        parts.join(" · ")
    };

    // Disk (aggregate rate + primary disk metadata)
    let disk_read: u64 = hw.disks.iter().map(|d| d.read.unwrap_or(0)).sum();
    let disk_write: u64 = hw.disks.iter().map(|d| d.write.unwrap_or(0)).sum();
    let disk_active = hw
        .disks
        .iter()
        .filter_map(|d| d.active)
        .reduce(f32::max)
        .unwrap_or(0.0);
    let primary_disk = hw.disks.first();
    let disk_badge = primary_disk.map(|d| fmt_bytes(d.info.size));
    let disk_line3 = {
        let mut parts = vec![format!("活动 {}", fmt_percent_int(disk_active))];
        if let Some(d) = primary_disk {
            if let Some(t) = d.temperature {
                parts.push(fmt_temp(Some(t)));
            }
            parts.push(disk_bus_zh(d.info.bus, d.info.ssd).to_string());
        }
        parts.join(" · ")
    };
    let disk_line4 = primary_disk
        .map(|d| {
            if d.info.model.is_empty() {
                format!("磁盘 {}", d.info.index)
            } else {
                d.info.model.clone()
            }
        })
        .unwrap_or_else(|| "未检测到磁盘".into());

    // Network (aggregate rate + primary active NIC metadata)
    let net_rx: u64 = hw.nics.iter().map(|n| n.rx).sum();
    let net_tx: u64 = hw.nics.iter().map(|n| n.tx).sum();
    let primary_nic = hw
        .nics
        .iter()
        .max_by_key(|n| n.rx.saturating_add(n.tx))
        .or_else(|| hw.nics.first());
    let net_badge = primary_nic.map(|n| fmt_link_speed(n.info.link_speed));
    let net_line3 = format!("收 {} · 发 {}", fmt_rate(net_rx), fmt_rate(net_tx));
    let net_line4 = primary_nic
        .map(|n| {
            let name = if n.info.description.is_empty() {
                &n.info.name
            } else {
                &n.info.description
            };
            format!("{} · {}", nic_kind_zh(n.info.kind), name)
        })
        .unwrap_or_else(|| "未检测到网卡".into());

    // GPU
    let primary_gpu = hw.gpus.iter().max_by(|a, b| a.util.total_cmp(&b.util));
    let (gpu_badge, gpu_val, gpu_line3, gpu_line4) = if let Some(g) = primary_gpu {
        let used = format!("已用 {}", fmt_bytes(g.dedicated_used));
        let mut parts = vec![format!("显存 {}", fmt_bytes(g.info.dedicated_total))];
        if let Some(t) = g.temperature {
            parts.push(fmt_temp(Some(t)));
        }
        if let Some(w) = g.board_power {
            parts.push(fmt_watts(Some(w)));
        }
        (
            Some(used),
            fmt_percent_int(g.util),
            parts.join(" · "),
            g.info.name.clone(),
        )
    } else {
        (None, "—".into(), "—".into(), "未检测到 GPU".into())
    };

    let show_line4 = !app.cfg.kpi_compact;

    ui.row()
        .w_fill()
        .rounded(12)
        .bg(pal.card_bg)
        .border(1.0, pal.border_soft)
        .children(|ui| {
            if kpi_card(
                ui,
                pal,
                pal.cpu,
                "CPU",
                None,
                &cpu_pct,
                &cpu_unit,
                &cpu_line3,
                show_line4.then_some(cpu_line4.as_str()),
            ) {
                app.page = Page::Performance;
                app.perf_device = PerfDevice::Cpu;
            }
            kpi_divider(ui, pal);
            if kpi_card(
                ui,
                pal,
                pal.mem,
                "内存",
                Some(&mem_total_str),
                &mem_pct_str,
                &mem_used_unit,
                &mem_line3,
                show_line4.then_some(mem_line4.as_str()),
            ) {
                app.page = Page::Performance;
                app.perf_device = PerfDevice::Memory;
            }
            kpi_divider(ui, pal);
            if kpi_card(
                ui,
                pal,
                pal.disk,
                "磁盘",
                disk_badge.as_deref(),
                &fmt_rate_short(disk_write),
                &format!("读: {}", fmt_rate_short(disk_read)),
                &disk_line3,
                show_line4.then_some(disk_line4.as_str()),
            ) {
                app.page = Page::Performance;
                app.perf_device = PerfDevice::Disk(0);
            }
            kpi_divider(ui, pal);
            if kpi_card(
                ui,
                pal,
                pal.net,
                "网络",
                net_badge.as_deref(),
                &fmt_rate(net_rx.saturating_add(net_tx)),
                "",
                &net_line3,
                show_line4.then_some(net_line4.as_str()),
            ) {
                app.page = Page::Performance;
                app.perf_device = PerfDevice::Nic(0);
            }
            kpi_divider(ui, pal);
            if kpi_card(
                ui,
                pal,
                pal.gpu,
                "GPU",
                gpu_badge.as_deref(),
                &gpu_val,
                "",
                &gpu_line3,
                show_line4.then_some(gpu_line4.as_str()),
            ) {
                app.page = Page::Performance;
                app.perf_device = PerfDevice::Gpu(0);
            }
        });
}

fn kpi_divider(ui: &mut Ui<'_>, pal: Palette) {
    ui.column().w(1).h_fill().py(10).children(|ui| {
        ui.column().w(1).h_fill().bg(pal.divider);
    });
}

#[allow(clippy::too_many_arguments)]
fn kpi_card(
    ui: &mut Ui<'_>,
    pal: Palette,
    dot_color: cpui::Color,
    title: &str,
    badge_right: Option<&str>,
    big_val: &str,
    unit: &str,
    line3: &str,
    line4: Option<&str>,
) -> bool {
    let (_, resp) = ui
        .column()
        .w_fill()
        .min_w(0)
        .px(14)
        .py(11)
        .gap(4)
        .rounded(10)
        .hover(|s| s.bg(pal.subtle_bg))
        .children_with_response(|ui| {
            // Line 1: dot + label + optional right badge (mem % / disk total / net link speed / gpu used)
            ui.row().w_fill().gap(6).items_center().children(|ui| {
                ui.row().w(7).h(7).rounded(4).bg(dot_color);
                ui.text(title)
                    .text_size(12)
                    .font_bold()
                    .text_color(pal.text_secondary);
                if let Some(badge) = badge_right {
                    ui.spacer();
                    ui.text(badge)
                        .text_size(12)
                        .font_bold()
                        .text_color(pal.text_primary)
                        .tabular_nums(true);
                }
            });
            // Line 2: big primary metric + inline secondary short stats
            ui.row().w_fill().gap(6).items_end().children(|ui| {
                ui.text(big_val)
                    .text_size(20)
                    .font_bold()
                    .text_color(pal.text_primary)
                    .tabular_nums(true);
                if !unit.is_empty() {
                    ui.text(unit)
                        .text_size(12)
                        .text_color(pal.text_tertiary)
                        .tabular_nums(true)
                        .truncate();
                }
            });
            // Line 3: secondary compact metrics (no hover tooltip)
            ui.text(line3)
                .text_size(12)
                .text_color(pal.text_secondary)
                .tabular_nums(true)
                .truncate();
            // Line 4 (optional, hidden in KPI compact mode): hardware model/spec name (ellipsis + tooltip)
            if let Some(l4) = line4 {
                ui.text(l4)
                    .text_size(12)
                    .text_color(pal.text_tertiary)
                    .truncate()
                    .tooltip(l4);
            }
        });
    resp.clicked()
}

fn render_process_pane(app: &mut TaskManApp, ui: &mut Ui<'_>, pal: Palette) {
    let rows = app.ensure_process_rows();

    let proc_count = app
        .snapshot
        .as_ref()
        .map(|s| s.processes.len())
        .unwrap_or(0);

    ui.column()
        .w_fill()
        .h_fill()
        .min_h(0)
        .rounded(12)
        .bg(pal.card_bg)
        .border(1.0, pal.border_soft)
        .children(|ui| {
            ui.row()
                .w_fill()
                .h(40)
                .px(14)
                .gap(8)
                .items_center()
                .children(|ui| {
                    ui.text(format!("全部进程 ({proc_count})"))
                        .text_size(13)
                        .font_bold()
                        .text_color(pal.text_primary)
                        .tabular_nums(true);

                ui.spacer();

                if ui
                    .button(if app.cfg.group_processes {
                        "分组视图"
                    } else {
                        "平铺视图"
                    })
                    .icon(IconName::Layers)
                    .ghost()
                    .small()
                    .tooltip("切换分组 / 平铺显示")
                    .clicked()
                {
                    app.cfg.group_processes = !app.cfg.group_processes;
                    app.cfg.save();
                }

                if app.cfg.group_processes
                    && !app.expanded_groups.is_empty()
                    && ui
                        .button("全部折叠")
                        .ghost()
                        .small()
                        .tooltip("折叠所有已展开的进程组")
                        .clicked()
                {
                    app.expanded_groups.clear();
                    app.mark_rows_dirty();
                }

                if let Some(sel_proc) = app.selected_process() {
                    ui.column().w(1).h(14).bg(pal.divider);
                    if ui
                        .button(if sel_proc.efficiency {
                            "退出效率模式"
                        } else {
                            "效率模式"
                        })
                        .ghost()
                        .small()
                        .clicked()
                    {
                        app.set_efficiency(&sel_proc, !sel_proc.efficiency);
                    }
                    if ui.button("结束进程树").ghost().small().clicked() {
                        app.request_kill(&sel_proc, true);
                    }
                    if ui.button("结束任务").danger().small().clicked() {
                        app.request_kill(&sel_proc, false);
                    }
                }
            });

        ui.row().w_fill().h(1).bg(pal.divider);

        let mut icon_map: Vec<Option<cpui::Bitmap>> = Vec::with_capacity(rows.len());
        for r in &rows {
            let id = match r {
                ProcessDisplayRow::SectionHeader { .. } => None,
                ProcessDisplayRow::GroupParent { representative, .. } => representative.icon,
                ProcessDisplayRow::Process { row, .. } => row.icon,
            };
            icon_map.push(app.get_icon(id));
        }

        let mem_total = app
            .snapshot
            .as_ref()
            .map(|s| s.system.mem_total.max(1))
            .unwrap_or(1);

        let columns = [
            TableColumn::new("名称")
                .w(Sizing::Fixed(270.0))
                .sortable()
                .resizable(),
            TableColumn::new("CPU")
                .w(78.0)
                .align(Align::End)
                .sortable()
                .resizable(),
            TableColumn::new("内存")
                .w(96.0)
                .align(Align::End)
                .sortable()
                .resizable(),
            TableColumn::new("磁盘")
                .w(98.0)
                .align(Align::End)
                .sortable()
                .resizable(),
            TableColumn::new("网络")
                .w(98.0)
                .align(Align::End)
                .sortable()
                .resizable(),
            TableColumn::new("GPU")
                .w(74.0)
                .align(Align::End)
                .sortable()
                .resizable(),
            TableColumn::new("PID")
                .w(76.0)
                .align(Align::End)
                .sortable()
                .resizable(),
        ];

        let mut clicked_group: Option<String> = None;
        let prev_sel = app.selected_proc_row;
        let prev_sort = app.proc_sort;

        let table_resp = ui
            .table(&columns, rows.len())
            .h_fill()
            .row_height(36.0)
            .selected(&mut app.selected_proc_row)
            .sort(&mut app.proc_sort)
            .column_widths(&mut app.proc_col_widths)
            .show(|row_ui, i| match &rows[i] {
                ProcessDisplayRow::SectionHeader {
                    kind,
                    count,
                    cpu,
                    mem,
                    disk,
                    net,
                    gpu,
                } => {
                    row_ui.cell(|ui| {
                        ui.row().gap(6).items_center().children(|ui| {
                            ui.text(kind.label()).text_size(13).font_bold().text_color(pal.accent_text);
                            ui.text(format!("({count})"))
                                .text_size(13)
                                .text_color(pal.text_tertiary)
                                .tabular_nums(true);
                        });
                    });
                    row_ui
                        .text(fmt_percent(*cpu))
                        .text_size(13)
                        .text_color(pal.text_secondary)
                        .tabular_nums(true);
                    row_ui
                        .text(fmt_bytes(*mem))
                        .text_size(13)
                        .text_color(pal.text_secondary)
                        .tabular_nums(true);
                    row_ui
                        .text(fmt_rate(*disk))
                        .text_size(13)
                        .text_color(pal.text_secondary)
                        .tabular_nums(true);
                    row_ui
                        .text(fmt_rate(*net))
                        .text_size(13)
                        .text_color(pal.text_secondary)
                        .tabular_nums(true);
                    row_ui
                        .text(fmt_percent(*gpu))
                        .text_size(13)
                        .text_color(pal.text_secondary)
                        .tabular_nums(true);
                    row_ui.text("").text_size(13);
                }
                ProcessDisplayRow::GroupParent {
                    group_key,
                    display_name,
                    count,
                    expanded,
                    cpu,
                    mem,
                    disk_read,
                    disk_write,
                    net,
                    gpu,
                    any_efficiency,
                    any_suspended,
                    ..
                } => {
                    let key_clone = group_key.clone();
                    let icon_opt = icon_map[i].clone();
                    let disk_sum = disk_read.saturating_add(*disk_write);
                    row_ui.cell(|ui| {
                        ui.row().gap(6).items_center().children(|ui| {
                            // Only the expand/collapse chevron captures clicks so the rest of the row
                            // receives native table hover & click-to-select (opens process detail panel).
                            let (_, chev_r) = ui
                                .row()
                                .w(18)
                                .h(22)
                                .rounded(4)
                                .items_center()
                                .justify_center()
                                .hover(|s| s.bg(pal.subtle_bg))
                                .children_with_response(|ui| {
                                    ui.text(if *expanded { "▾" } else { "▸" })
                                        .text_size(13)
                                        .text_color(pal.text_tertiary);
                                });
                            if chev_r.clicked() {
                                clicked_group = Some(key_clone);
                            }
                            if let Some(bmp) = icon_opt {
                                ui.image(&bmp).w(16).h(16);
                            } else {
                                ui.icon(IconName::Layers)
                                    .size(14)
                                    .text_color(pal.text_tertiary);
                            }
                            ui.text(display_name).text_size(13).text_color(pal.text_primary);
                            ui.text(format!("({count})"))
                                .text_size(13)
                                .text_color(pal.text_tertiary)
                                .tabular_nums(true);
                            if *any_efficiency {
                                ui.text("🍃").text_size(13);
                            }
                            if *any_suspended {
                                ui.text("已暂停").text_size(13).text_color(pal.warn_text);
                            }
                        });
                    });
                    heat_cell(row_ui, &fmt_percent(*cpu), *cpu / 50.0, pal);
                    heat_cell(
                        row_ui,
                        &fmt_bytes(*mem),
                        (*mem as f64 / mem_total as f64 * 3.0) as f32,
                        pal,
                    );
                    heat_cell(
                        row_ui,
                        &fmt_rate(disk_sum),
                        disk_sum as f32 / (50.0 * 1024.0 * 1024.0),
                        pal,
                    );
                    heat_cell(
                        row_ui,
                        &fmt_rate(*net),
                        *net as f32 / (10.0 * 1024.0 * 1024.0),
                        pal,
                    );
                    heat_cell(row_ui, &fmt_percent(*gpu), *gpu / 50.0, pal);
                    row_ui.text("").text_size(13);
                }
                ProcessDisplayRow::Process { row: p, indent } => {
                    let icon_opt = icon_map[i].clone();
                    let display = p
                        .description
                        .as_deref()
                        .filter(|s| !s.is_empty())
                        .unwrap_or(&p.name);
                    let disk_sum = p
                        .disk_read
                        .unwrap_or(p.io_read)
                        .saturating_add(p.disk_write.unwrap_or(p.io_write));
                    let net_sum = p.net_received.saturating_add(p.net_sent);

                    row_ui.cell(|ui| {
                        ui.row()
                            .pl(if *indent { 26.0 } else { 14.0 })
                            .gap(6)
                            .items_center()
                            .children(|ui| {
                                if let Some(bmp) = icon_opt {
                                    ui.image(&bmp).w(15).h(15);
                                } else {
                                    ui.icon(IconName::Cpu)
                                        .size(13)
                                        .text_color(pal.text_tertiary);
                                }
                                ui.text(display).text_size(13).text_color(pal.text_primary);
                                if p.efficiency {
                                    ui.text("🍃").text_size(13);
                                }
                                if p.suspended {
                                    ui.text("已暂停").text_size(13).text_color(pal.warn_text);
                                }
                            });
                    });
                    heat_cell(row_ui, &fmt_percent(p.cpu), p.cpu / 50.0, pal);
                    heat_cell(
                        row_ui,
                        &fmt_bytes(p.private_ws),
                        (p.private_ws as f64 / mem_total as f64 * 3.0) as f32,
                        pal,
                    );
                    heat_cell(
                        row_ui,
                        &fmt_rate(disk_sum),
                        disk_sum as f32 / (50.0 * 1024.0 * 1024.0),
                        pal,
                    );
                    heat_cell(
                        row_ui,
                        &fmt_rate(net_sum),
                        net_sum as f32 / (10.0 * 1024.0 * 1024.0),
                        pal,
                    );
                    heat_cell(row_ui, &fmt_percent(p.gpu), p.gpu / 50.0, pal);
                    row_ui
                        .text(p.pid.to_string())
                        .text_size(13)
                        .text_color(pal.text_secondary)
                        .tabular_nums(true);
                }
            });

        if app.proc_sort != prev_sort {
            if let Some(s) = app.proc_sort {
                app.cfg.proc_sort_col = s.column;
                app.cfg.proc_sort_desc = s.direction == cpui::SortDirection::Descending;
                app.cfg.save();
            }
            app.mark_rows_dirty();
        }

        if let Some(key) = clicked_group {
            if !app.expanded_groups.insert(key.clone()) {
                app.expanded_groups.remove(&key);
            }
            app.mark_rows_dirty();
        }

        if app.selected_proc_row != prev_sel {
            match app.selected_proc_row.and_then(|idx| rows.get(idx)) {
                Some(ProcessDisplayRow::Process { row, .. }) => {
                    app.selected_pid = Some(row.pid);
                    app.selected_group_key = None;
                }
                Some(ProcessDisplayRow::GroupParent {
                    representative,
                    group_key,
                    ..
                }) => {
                    app.selected_pid = Some(representative.pid);
                    app.selected_group_key = Some(group_key.clone());
                }
                _ => {
                    app.selected_pid = None;
                    app.selected_group_key = None;
                }
            }
        }

        if let Some(sel_idx) = app.selected_proc_row {
            let target_proc = match rows.get(sel_idx) {
                Some(ProcessDisplayRow::Process { row, .. }) => Some(row.clone()),
                Some(ProcessDisplayRow::GroupParent { representative, .. }) => {
                    Some(representative.clone())
                }
                _ => None,
            };
            if let Some(p) = target_proc {
                ui.context_menu(&table_resp.response()).children(|ui| {
                    if ui.menu_item("结束任务").icon(IconName::Stop).clicked() {
                        app.request_kill(&p, false);
                    }
                    if ui.menu_item("结束进程树").icon(IconName::Trash).clicked() {
                        app.request_kill(&p, true);
                    }
                    ui.separator();
                    let eff_label = if p.efficiency {
                        "关闭效率模式"
                    } else {
                        "开启效率模式"
                    };
                    if ui.menu_item(eff_label).icon(IconName::Zap).clicked() {
                        app.set_efficiency(&p, !p.efficiency);
                    }
                    ui.separator();
                    if let Some(path) = p.path.as_deref() {
                        if ui
                            .menu_item("打开文件位置")
                            .icon(IconName::FolderOpen)
                            .clicked()
                        {
                            #[cfg(windows)]
                            if let Err(e) = crate::win::open_file_location(path) {
                                app.toast(e, Tone::Warning);
                            }
                        }
                        if ui.menu_item("属性").icon(IconName::Info).clicked() {
                            #[cfg(windows)]
                            if let Err(e) = crate::win::show_file_properties(path) {
                                app.toast(e, Tone::Warning);
                            }
                        }
                        if ui.menu_item("复制路径").icon(IconName::Copy).clicked() {
                            ui.copy_text(path);
                            app.toast("已复制进程路径", Tone::Success);
                        }
                    }
                    if ui.menu_item("复制 PID").icon(IconName::Copy).clicked() {
                        ui.copy_text(p.pid.to_string());
                        app.toast(format!("已复制 PID：{}", p.pid), Tone::Success);
                    }
                    if app.has_live_parent(&p)
                        && ui
                            .menu_item(format!("定位父进程 (PID {})", p.ppid))
                            .icon(IconName::Search)
                            .clicked()
                    {
                        app.jump_to_parent_process(&p);
                    }
                });
            }
        }
    });
}

fn heat_cell(row_ui: &mut cpui::TableRow<'_, '_>, text: &str, ratio: f32, pal: Palette) {
    let bg = pal.heat_bg(ratio);
    row_ui.cell(|ui| {
        let mut r = ui
            .row()
            .w_fill()
            .h_fill()
            .px(6)
            .justify_end()
            .items_center();
        if let Some(c) = bg {
            r = r.bg(c);
        }
        r.children(|ui| {
            ui.text(text)
                .text_size(13)
                .text_color(pal.text_primary)
                .tabular_nums(true);
        });
    });
}
