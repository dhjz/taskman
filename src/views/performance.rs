use cpui::{
    Color, FillRule, Font, GradientShape, ColorStop, LineCap, LineJoin, Path, Rect,
    Sizing, StrokeStyle, Ui,
};

use crate::app::TaskManApp;
use crate::format::{
    disk_bus_zh, fmt_bytes, fmt_bytes_u128, fmt_count, fmt_link_speed, fmt_mhz, fmt_mhz_f32,
    fmt_percent, fmt_percent_int, fmt_rate, fmt_rate_opt, fmt_temp, fmt_uptime_compact, fmt_watts,
    nic_kind_zh,
};
use crate::model::PerfDevice;
use crate::sampler::HISTORY_LEN;
use crate::theme::Palette;

const PERF_CHART_HEIGHT: f32 = 160.0;

pub fn render(app: &mut TaskManApp, ui: &mut Ui<'_>, pal: Palette) {
    let Some(snap) = app.snapshot.clone() else {
        ui.column()
            .w_fill()
            .h_fill()
            .items_center()
            .children(|ui| {
                ui.text("正在采集性能数据...")
                    .text_size(13)
                    .text_color(pal.text_tertiary);
            });
        return;
    };

    ui.row()
        .w_fill()
        .h_fill()
        .px(16)
        .pb(14)
        .gap(12)
        .children(|ui| {
            ui.scroll()
                .w(190)
                .h_fill()
                .p(10)
                .gap(4)
                .rounded(12)
                .bg(pal.card_bg)
                .border(1.0, pal.border_soft)
                .children(|ui| {
                let cpu_sub = format!(
                    "{} · {}",
                    fmt_percent_int(snap.system.cpu),
                    fmt_mhz(snap.hardware.cpu_mhz)
                );
                if nav_item(
                    ui,
                    pal,
                    pal.cpu,
                    app.perf_device == PerfDevice::Cpu,
                    "CPU",
                    &cpu_sub,
                ) {
                    app.perf_device = PerfDevice::Cpu;
                }

                let mem_pct = if snap.system.mem_total > 0 {
                    snap.system.mem_used as f32 / snap.system.mem_total as f32 * 100.0
                } else {
                    0.0
                };
                let mem_sub = format!(
                    "{}/{} ({})",
                    fmt_bytes(snap.system.mem_used),
                    fmt_bytes(snap.system.mem_total),
                    fmt_percent_int(mem_pct)
                );
                if nav_item(
                    ui,
                    pal,
                    pal.mem,
                    app.perf_device == PerfDevice::Memory,
                    "内存",
                    &mem_sub,
                ) {
                    app.perf_device = PerfDevice::Memory;
                }

                for (i, d) in snap.hardware.disks.iter().enumerate() {
                    let title = if d.info.volumes.is_empty() {
                        format!("磁盘 {}", d.info.index)
                    } else {
                        format!("磁盘 {} ({})", d.info.index, d.info.volumes.join(" "))
                    };
                    let sub = format!(
                        "{} · {}",
                        disk_bus_zh(d.info.bus, d.info.ssd),
                        fmt_percent_int(d.active.unwrap_or(0.0))
                    );
                    if nav_item(
                        ui,
                        pal,
                        pal.disk,
                        app.perf_device == PerfDevice::Disk(i),
                        &title,
                        &sub,
                    ) {
                        app.perf_device = PerfDevice::Disk(i);
                    }
                }

                for (i, n) in snap.hardware.nics.iter().enumerate() {
                    let sub = format!("收 {} · 发 {}", fmt_rate(n.rx), fmt_rate(n.tx));
                    if nav_item(
                        ui,
                        pal,
                        pal.net,
                        app.perf_device == PerfDevice::Nic(i),
                        &n.info.name,
                        &sub,
                    ) {
                        app.perf_device = PerfDevice::Nic(i);
                    }
                }

                for (i, g) in snap.hardware.gpus.iter().enumerate() {
                    let title = format!("GPU {i}");
                    let mut sub = fmt_percent_int(g.util);
                    if let Some(t) = g.temperature {
                        sub.push_str(&format!(" ({})", fmt_temp(Some(t))));
                    }
                    if nav_item(
                        ui,
                        pal,
                        pal.gpu,
                        app.perf_device == PerfDevice::Gpu(i),
                        &title,
                        &sub,
                    ) {
                        app.perf_device = PerfDevice::Gpu(i);
                    }
                }
            });

            ui.scroll()
                .w_fill()
                .h_fill()
                .p(18)
                .gap(8)
                .rounded(12)
                .bg(pal.card_bg)
                .border(1.0, pal.border_soft)
                .children(|ui| match app.perf_device {
                    PerfDevice::Cpu => render_cpu(app, ui, pal, &snap),
                    PerfDevice::Memory => render_memory(app, ui, pal, &snap),
                    PerfDevice::Disk(i) => render_disk(app, ui, pal, &snap, i),
                    PerfDevice::Nic(i) => render_nic(app, ui, pal, &snap, i),
                    PerfDevice::Gpu(i) => render_gpu(app, ui, pal, &snap, i),
                });
        });
}

fn render_cpu(app: &TaskManApp, ui: &mut Ui<'_>, pal: Palette, snap: &argus_core::Snapshot) {
    let hw = &snap.hardware;
    let sys = &snap.system;

    header(ui, pal, "CPU", &hw.cpu.name);

    let data: Vec<f32> = app.history.cpu.iter().copied().collect();
    let kernel: Vec<f32> = app.history.cpu_kernel.iter().copied().collect();
    draw_area_chart(
        ui,
        pal,
        pal.cpu,
        &data,
        Some((&kernel, pal.cpu.alpha(0.55))),
        100.0,
        "% 利用率（浅线内核态）",
        "100%",
        PERF_CHART_HEIGHT,
        "总计",
        Some("内核态"),
        fmt_percent,
        &[],
    );

    if !sys.cores.is_empty() {
        ui.column()
            .w_fill()
            .p(10)
            .gap(6)
            .rounded(8)
            .bg(pal.card_bg)
            .border(1.0, pal.border_soft)
            .children(|ui| {
                ui.text(format!("逻辑处理器负载 ({})", sys.cores.len()))
                    .text_size(12)
                    .font_bold()
                    .text_color(pal.text_tertiary);
                ui.flow().w_fill().gap(6).children(|ui| {
                    for (idx, val) in sys.cores.iter().enumerate() {
                        let pct = val.unwrap_or(0.0).clamp(0.0, 100.0);
                        ui.column().w(68).gap(2).children(|ui| {
                            ui.row().w_fill().children(|ui| {
                                ui.text(format!("#{idx}"))
                                    .text_size(12)
                                    .text_color(pal.text_tertiary)
                                    .tabular_nums(true);
                                ui.spacer();
                                ui.text(fmt_percent_int(pct))
                                    .text_size(12)
                                    .text_color(pal.text_secondary)
                                    .tabular_nums(true);
                            });
                            ui.progress((pct / 100.0) as f64).w_fill();
                        });
                    }
                });
            });
    }

    let temp = hw.cpu_sensors.as_ref().and_then(|s| s.history_celsius());
    let volt = hw.cpu_sensors.as_ref().and_then(|s| s.history_voltage());
    let metrics = [
        ("利用率", fmt_percent_int(sys.cpu)),
        ("当前速度", fmt_mhz(hw.cpu_mhz)),
        ("基准速度", fmt_mhz(Some(hw.cpu.base_mhz))),
        ("内核 / 逻辑", format!("{} / {}", hw.cpu.cores, hw.cpu.logical)),
        ("封装温度", fmt_temp(temp)),
        ("封装功耗", fmt_watts(hw.power.package)),
        ("核心功耗", fmt_watts(hw.power.cores)),
        ("电压", volt.map_or("—".into(), |v| format!("{v:.2} V"))),
        ("L1 缓存", fmt_bytes(hw.cpu.l1)),
        ("L2 缓存", fmt_bytes(hw.cpu.l2)),
        ("L3 缓存", fmt_bytes(hw.cpu.l3)),
        (
            "虚拟化",
            if hw.cpu.virtualization {
                "已启用"
            } else {
                "已禁用"
            }
            .into(),
        ),
        (
            "进程 / 线程",
            format!("{} / {}", sys.process_count, sys.thread_count),
        ),
        ("句柄", sys.handle_count.to_string()),
        ("正常运行时间", fmt_uptime_compact(sys.uptime_ms)),
    ];
    spec_grid(ui, pal, &metrics, 4);
}

fn render_memory(app: &TaskManApp, ui: &mut Ui<'_>, pal: Palette, snap: &argus_core::Snapshot) {
    let sys = &snap.system;
    let mem = &snap.hardware.memory;
    let title_right = format!(
        "{} {}",
        fmt_bytes(mem.installed),
        mem.kind.as_deref().unwrap_or("")
    );
    header(ui, pal, "内存", title_right.trim());

    let data: Vec<f32> = app.history.mem_pct.iter().copied().collect();
    let mem_total = sys.mem_total;
    draw_area_chart(
        ui,
        pal,
        pal.mem,
        &data,
        None,
        100.0,
        "内存使用率",
        "100%",
        PERF_CHART_HEIGHT,
        "使用率",
        None,
        move |v| {
            if mem_total > 0 {
                let used = (v as f64 / 100.0 * mem_total as f64) as u64;
                format!("{} ({})", fmt_percent(v), fmt_bytes(used))
            } else {
                fmt_percent(v)
            }
        },
        &[],
    );

    let metrics = [
        ("使用中", fmt_bytes(sys.mem_used)),
        ("可用", fmt_bytes(sys.mem_available)),
        (
            "已提交",
            format!(
                "{} / {}",
                fmt_bytes(sys.commit_used),
                fmt_bytes(sys.commit_limit)
            ),
        ),
        ("已缓存", fmt_bytes(sys.cached)),
        ("分页缓冲池", fmt_bytes(sys.kernel_paged)),
        ("非分页缓冲池", fmt_bytes(sys.kernel_nonpaged)),
        ("速度", mem.speed.map_or("—".into(), |s| format!("{s} MT/s"))),
        (
            "已用插槽",
            if mem.slots_total > 0 {
                format!("{} / {}", mem.slots_used, mem.slots_total)
            } else {
                "—".into()
            },
        ),
        (
            "外形规格",
            mem.form_factor.clone().unwrap_or_else(|| "—".into()),
        ),
    ];
    spec_grid(ui, pal, &metrics, 3);
}

fn render_disk(
    app: &mut TaskManApp,
    ui: &mut Ui<'_>,
    pal: Palette,
    snap: &argus_core::Snapshot,
    idx: usize,
) {
    let Some(d) = snap.hardware.disks.get(idx) else {
        ui.text("未找到该磁盘").text_color(pal.text_tertiary);
        return;
    };
    let disk_index = d.info.index;
    let disk_temp = d.temperature;
    let title = format!("磁盘 {disk_index}");
    header(ui, pal, &title, &d.info.model);

    let data: Vec<f32> = app
        .history
        .disk_active
        .get(idx)
        .map(|q| q.iter().copied().collect())
        .unwrap_or_default();
    let disk_read: Vec<f32> = app
        .history
        .disk_read
        .get(idx)
        .map(|q| q.iter().copied().collect())
        .unwrap_or_default();
    let disk_write: Vec<f32> = app
        .history
        .disk_write
        .get(idx)
        .map(|q| q.iter().copied().collect())
        .unwrap_or_default();
    let max_val = disk_read
        .iter()
        .chain(disk_write.iter())
        .copied()
        .fold(1024.0 * 128.0, f32::max)
        * 1.15;
    draw_area_chart(
        ui,
        pal,
        pal.disk,
        &disk_read,
        Some((&disk_write, pal.cpu)),
        max_val,
        "吞吐量（橙线读取 / 蓝线写入）",
        &fmt_rate(max_val as u64),
        PERF_CHART_HEIGHT,
        "读",
        Some("写"),
        fmt_chart_rate,
        &[(&data, "活动", fmt_percent)],
    );

    let metrics = [
        ("活动时间", fmt_percent_int(d.active.unwrap_or(0.0))),
        ("读取速度", fmt_rate_opt(d.read)),
        ("写入速度", fmt_rate_opt(d.write)),
        (
            "平均响应时间",
            d.response_ms.map_or("—".into(), |ms| format!("{ms:.1} ms")),
        ),
        ("容量", fmt_bytes(d.info.size)),
        ("类型", disk_bus_zh(d.info.bus, d.info.ssd)),
        ("温度", fmt_temp(disk_temp)),
        (
            "卷",
            if d.info.volumes.is_empty() {
                "—".into()
            } else {
                d.info.volumes.join(" ")
            },
        ),
    ];
    spec_grid(ui, pal, &metrics, 3);

    render_disk_smart(app, ui, pal, disk_index, disk_temp);
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SmartHealthLevel {
    Unknown,
    Good,
    Warn,
    Bad,
}

fn evaluate_smart_health(
    details: &argus_core::hardware::disk_details::DiskDetails,
) -> (SmartHealthLevel, Vec<&'static str>) {
    let mut level = SmartHealthLevel::Unknown;
    let mut reasons = Vec::new();
    let bump = |cur: &mut SmartHealthLevel, next: SmartHealthLevel| {
        let rank = |l| match l {
            SmartHealthLevel::Unknown => 0,
            SmartHealthLevel::Good => 1,
            SmartHealthLevel::Warn => 2,
            SmartHealthLevel::Bad => 3,
        };
        if rank(next) > rank(*cur) {
            *cur = next;
        }
    };

    if let Some(sh) = &details.smart_health {
        if sh.predict_failure == Some(true) {
            bump(&mut level, SmartHealthLevel::Bad);
            reasons.push("系统预测该磁盘可能出现故障");
        } else if sh.predict_failure == Some(false) {
            bump(&mut level, SmartHealthLevel::Good);
        }
    }

    if let Some(nh) = &details.nvme_health {
        bump(&mut level, SmartHealthLevel::Good);
        let cw = nh.critical_warning;
        if cw & 0x01 != 0 {
            bump(&mut level, SmartHealthLevel::Warn);
            reasons.push("可用备用空间低于阈值");
        }
        if cw & 0x02 != 0 {
            bump(&mut level, SmartHealthLevel::Warn);
            reasons.push("温度超出安全阈值");
        }
        if cw & 0x04 != 0 {
            bump(&mut level, SmartHealthLevel::Bad);
            reasons.push("可靠性下降（存在严重介质或内部错误）");
        }
        if cw & 0x08 != 0 {
            bump(&mut level, SmartHealthLevel::Bad);
            reasons.push("介质已进入只读模式");
        }
        if cw & 0x10 != 0 {
            bump(&mut level, SmartHealthLevel::Warn);
            reasons.push("易失性内存备份失效");
        }
        if cw & 0x20 != 0 {
            bump(&mut level, SmartHealthLevel::Bad);
            reasons.push("持久内存区域已变为只读");
        }
        if cw & !0x3f != 0 {
            bump(&mut level, SmartHealthLevel::Warn);
            reasons.push("存在未知的关键告警标志");
        }
        if nh.remaining_life_percent <= 10 {
            bump(&mut level, SmartHealthLevel::Warn);
            reasons.push("剩余寿命已低于或等于 10%");
        }
        if nh.media_errors.0 > 0 {
            bump(&mut level, SmartHealthLevel::Warn);
            reasons.push("检测到介质与数据完整性错误");
        }
        if let Some(temp) = nh.temperature.celsius {
            if let Some(crit) = details
                .nvme_identity
                .as_ref()
                .and_then(|id| id.critical_temperature_celsius)
                && temp >= crit
            {
                bump(&mut level, SmartHealthLevel::Bad);
                reasons.push("当前温度达到临界阈值");
            } else if let Some(warn) = details
                .nvme_identity
                .as_ref()
                .and_then(|id| id.warning_temperature_celsius)
                && temp >= warn
            {
                bump(&mut level, SmartHealthLevel::Warn);
                reasons.push("当前温度达到告警阈值");
            }
        }
    }

    if let Some(ah) = &details.ata_health {
        let has_any = ah.remaining_life_percent.is_some()
            || ah.power_on_hours.is_some()
            || ah.host_written_bytes.is_some()
            || ah.host_read_bytes.is_some()
            || ah.reallocated_sectors.is_some()
            || ah.pending_sectors.is_some()
            || ah.offline_uncorrectable.is_some()
            || ah.uncorrectable_errors.is_some();
        if has_any {
            bump(&mut level, SmartHealthLevel::Good);
        }
        if let Some(life) = ah.remaining_life_percent
            && life <= 10
        {
            bump(&mut level, SmartHealthLevel::Warn);
            reasons.push("剩余寿命已低于或等于 10%");
        }
        if ah.uncorrectable_errors.is_some_and(|c| c.0 > 0)
            || ah.offline_uncorrectable.is_some_and(|c| c.0 > 0)
        {
            bump(&mut level, SmartHealthLevel::Warn);
            reasons.push("检测到不可纠正错误");
        }
        if ah.reallocated_sectors.is_some_and(|c| c.0 > 0) {
            bump(&mut level, SmartHealthLevel::Warn);
            reasons.push("存在重映射扇区");
        }
        if ah.pending_sectors.is_some_and(|c| c.0 > 0) {
            bump(&mut level, SmartHealthLevel::Warn);
            reasons.push("存在待映射扇区");
        }
    }

    (level, reasons)
}

fn render_disk_smart(
    app: &mut TaskManApp,
    ui: &mut Ui<'_>,
    pal: Palette,
    disk_index: u32,
    fallback_temp: Option<f32>,
) {
    // On-demand single query per disk when first opened (cached in memory).
    app.request_disk_smart(disk_index, false);

    let busy = app.disk_smart_busy.contains(&disk_index);
    let details = app.disk_smart.get(&disk_index).cloned();

    let mut refresh_clicked = false;
    ui.column().w_fill().gap(4).children(|ui| {
        ui.row().w_fill().h(1).bg(pal.divider);

        ui.row().w_fill().pt(6).items_center().gap(8).children(|ui| {
            ui.text("S.M.A.R.T. / 健康状态")
                .text_size(14)
                .font_bold()
                .text_color(pal.text_primary);

            let (badge_text, badge_fg, badge_bg) = if busy && details.is_none() {
                ("读取中…", pal.text_secondary, pal.subtle_bg)
            } else if let Some(d) = &details {
                let (level, _) = evaluate_smart_health(d);
                match level {
                    SmartHealthLevel::Good => ("良好", pal.ok_text, pal.ok_soft),
                    SmartHealthLevel::Warn => ("警告", pal.warn_text, pal.warn_soft),
                    SmartHealthLevel::Bad => ("严重", pal.danger_text, pal.danger_soft),
                    SmartHealthLevel::Unknown => ("未知", pal.text_secondary, pal.subtle_bg),
                }
            } else {
                ("等待读取", pal.text_secondary, pal.subtle_bg)
            };

            ui.row()
                .px(8)
                .py(2)
                .rounded(6)
                .bg(badge_bg)
                .children(|ui| {
                    ui.text(badge_text)
                        .text_size(12)
                        .font_bold()
                        .text_color(badge_fg);
                });

            ui.spacer();

            let btn_label = if busy { "刷新中…" } else { "刷新" };
            if ui.button(btn_label).clicked() && !busy {
                refresh_clicked = true;
            }
        });

        let Some(d) = &details else {
            ui.text("正在后台读取磁盘 S.M.A.R.T. 健康信息…")
                .text_size(12)
                .text_color(pal.text_tertiary);
            return;
        };

        let (level, reasons) = evaluate_smart_health(d);
        if !reasons.is_empty() {
            let (fg, bg) = match level {
                SmartHealthLevel::Bad => (pal.danger_text, pal.danger_soft),
                SmartHealthLevel::Warn => (pal.warn_text, pal.warn_soft),
                _ => (pal.text_secondary, pal.subtle_bg),
            };
            ui.row()
                .w_fill()
                .px(12)
                .py(8)
                .rounded(8)
                .bg(bg)
                .children(|ui| {
                    ui.text(reasons.join("；")).text_size(12).text_color(fg);
                });
        }

        if !app.elevated && d.needs_smart_supplement() {
            ui.row()
                .w_fill()
                .px(12)
                .py(8)
                .rounded(8)
                .bg(pal.subtle_bg)
                .border(1.0, pal.border_soft)
                .children(|ui| {
                    ui.text("需要管理员权限以查看完整 SATA/ATA SMART 属性")
                        .text_size(12)
                        .text_color(pal.text_secondary);
                });
        }

        let nh = d.nvme_health.as_ref();
        let ah = d.ata_health.as_ref();
        let sh = d.smart_health.as_ref();

        let life_str = if let Some(nh) = nh {
            match nh.available_spare_percent {
                Some(spare) => format!("{}%（备用 {}%）", nh.remaining_life_percent, spare),
                None => format!("{}%", nh.remaining_life_percent),
            }
        } else if let Some(ah) = ah
            && let Some(life) = ah.remaining_life_percent
        {
            match ah.available_spare_percent {
                Some(spare) => format!("{life}%（备用 {spare}%）"),
                None => format!("{life}%"),
            }
        } else {
            "—".into()
        };

        let smart_temp = nh
            .and_then(|h| h.temperature.celsius)
            .or_else(|| ah.and_then(|h| h.temperature_celsius))
            .or_else(|| sh.and_then(|h| h.temperature_celsius))
            .or(fallback_temp);

        let power_on_str = nh
            .map(|h| h.power_on_hours.0)
            .or_else(|| ah.and_then(|h| h.power_on_hours.as_ref().map(|c| c.0)))
            .map_or("—".into(), |hours| format!("{} 小时", fmt_count(hours)));

        let read_total_str = nh
            .and_then(|h| h.host_read_bytes.as_ref().map(|c| c.0))
            .or_else(|| ah.and_then(|h| h.host_read_bytes.as_ref().map(|c| c.0)))
            .map_or("—".into(), fmt_bytes_u128);

        let write_total_str = nh
            .and_then(|h| h.host_written_bytes.as_ref().map(|c| c.0))
            .or_else(|| ah.and_then(|h| h.host_written_bytes.as_ref().map(|c| c.0)))
            .map_or("—".into(), fmt_bytes_u128);

        let error_str = if let Some(nh) = nh {
            fmt_count(nh.media_errors.0)
        } else if let Some(ah) = ah {
            let mut parts = Vec::new();
            if let Some(c) = &ah.uncorrectable_errors {
                parts.push(format!("不可纠正 {}", fmt_count(c.0)));
            }
            if let Some(c) = &ah.reallocated_sectors {
                parts.push(format!("重映射 {}", fmt_count(c.0)));
            }
            if let Some(c) = &ah.pending_sectors {
                parts.push(format!("待映射 {}", fmt_count(c.0)));
            }
            if let Some(c) = &ah.offline_uncorrectable {
                parts.push(format!("脱机 {}", fmt_count(c.0)));
            }
            if parts.is_empty() {
                "—".into()
            } else {
                parts.join(" · ")
            }
        } else {
            "—".into()
        };

        let mut smart_metrics = vec![
            ("剩余寿命", life_str),
            ("温度", fmt_temp(smart_temp)),
            ("通电时长", power_on_str),
            ("累计读取", read_total_str),
            ("累计写入", write_total_str),
            ("错误计数", error_str),
        ];

        if let Some(unsafe_off) = nh
            .map(|h| h.unsafe_shutdowns.0)
            .or_else(|| ah.and_then(|h| h.unsafe_shutdowns.as_ref().map(|c| c.0)))
        {
            smart_metrics.push(("异常断电", fmt_count(unsafe_off)));
        }

        spec_grid(ui, pal, &smart_metrics, 3);
    });

    if refresh_clicked {
        app.request_disk_smart(disk_index, true);
    }
}

fn render_nic(
    app: &TaskManApp,
    ui: &mut Ui<'_>,
    pal: Palette,
    snap: &argus_core::Snapshot,
    idx: usize,
) {
    let Some(n) = snap.hardware.nics.get(idx) else {
        ui.text("未找到该网卡").text_color(pal.text_tertiary);
        return;
    };
    header(ui, pal, &n.info.name, &n.info.description);

    let rx: Vec<f32> = app
        .history
        .net_rx
        .get(idx)
        .map(|q| q.iter().copied().collect())
        .unwrap_or_default();
    let tx: Vec<f32> = app
        .history
        .net_tx
        .get(idx)
        .map(|q| q.iter().copied().collect())
        .unwrap_or_default();
    let max_val = rx
        .iter()
        .chain(tx.iter())
        .copied()
        .fold(1024.0 * 128.0, f32::max)
        * 1.15;
    draw_area_chart(
        ui,
        pal,
        pal.net,
        &rx,
        Some((&tx, pal.net.alpha(0.55))),
        max_val,
        "吞吐量（实线接收 / 浅线发送）",
        &fmt_rate(max_val as u64),
        PERF_CHART_HEIGHT,
        "接收",
        Some("发送"),
        fmt_chart_rate,
        &[],
    );

    let metrics = [
        ("接收速率", fmt_rate(n.rx)),
        ("发送速率", fmt_rate(n.tx)),
        ("类型", nic_kind_zh(n.info.kind).into()),
        ("链接速度", fmt_link_speed(n.info.link_speed)),
        (
            "IPv4 地址",
            if n.info.ipv4.is_empty() {
                "—".into()
            } else {
                n.info.ipv4.join(", ")
            },
        ),
        (
            "IPv6 地址",
            if n.info.ipv6.is_empty() {
                "—".into()
            } else {
                n.info.ipv6.join(", ")
            },
        ),
        ("MAC 地址", n.info.mac.clone().unwrap_or_else(|| "—".into())),
    ];
    spec_grid(ui, pal, &metrics, 3);
}

fn render_gpu(
    app: &TaskManApp,
    ui: &mut Ui<'_>,
    pal: Palette,
    snap: &argus_core::Snapshot,
    idx: usize,
) {
    let Some(g) = snap.hardware.gpus.get(idx) else {
        ui.text("未找到该 GPU").text_color(pal.text_tertiary);
        return;
    };
    let title = format!("GPU {idx}");
    header(ui, pal, &title, &g.info.name);

    let data: Vec<f32> = app
        .history
        .gpu_util
        .get(idx)
        .map(|q| q.iter().copied().collect())
        .unwrap_or_default();
    draw_area_chart(
        ui,
        pal,
        pal.gpu,
        &data,
        None,
        100.0,
        "% 利用率",
        "100%",
        PERF_CHART_HEIGHT,
        "利用率",
        None,
        fmt_percent,
        &[],
    );

    let metrics = [
        ("利用率", fmt_percent_int(g.util)),
        (
            "专用显存",
            format!(
                "{} / {}",
                fmt_bytes(g.dedicated_used),
                fmt_bytes(g.info.dedicated_total)
            ),
        ),
        (
            "共享显存",
            format!(
                "{} / {}",
                fmt_bytes(g.shared_used),
                fmt_bytes(g.info.shared_total)
            ),
        ),
        ("温度", fmt_temp(g.temperature)),
        ("功耗", fmt_watts(g.board_power)),
        ("核心频率", fmt_mhz_f32(g.clock_mhz)),
        ("最大频率", fmt_mhz_f32(g.clock_max_mhz)),
        ("显存频率", fmt_mhz_f32(g.memory_clock_mhz)),
        (
            "风扇转速",
            g.fan_rpm.map_or("—".into(), |r| format!("{r} RPM")),
        ),
        (
            "驱动版本",
            g.info.driver_version.clone().unwrap_or_else(|| "—".into()),
        ),
    ];
    spec_grid(ui, pal, &metrics, 3);
}

fn header(ui: &mut Ui<'_>, pal: Palette, left: &str, right: &str) {
    ui.row().w_fill().items_end().children(|ui| {
        ui.text(left).text_size(22).font_bold().text_color(pal.text_primary);
        ui.spacer();
        if !right.is_empty() {
            let (_, resp) = ui
                .row()
                .px(8)
                .py(3)
                .gap(5)
                .rounded(6)
                .items_center()
                .hover(|s| s.bg(pal.subtle_bg))
                .children_with_response(|ui| {
                    ui.text(right)
                        .text_size(13)
                        .text_color(pal.text_secondary)
                        .tooltip("点击复制");
                    ui.icon(cpui::IconName::Copy)
                        .size(12)
                        .text_color(pal.text_tertiary);
                });
            if resp.clicked() {
                ui.copy_text(right);
                ui.toast(format!("已复制：{right}")).tone(cpui::Tone::Success);
            }
        }
    });
}

fn nav_item(
    ui: &mut Ui<'_>,
    pal: Palette,
    dot: Color,
    active: bool,
    title: &str,
    sub: &str,
) -> bool {
    let (_, resp) = ui
        .column()
        .w_fill()
        .px(10)
        .py(8)
        .gap(2)
        .rounded(8)
        .bg(if active {
            pal.accent_soft
        } else {
            pal.card_bg.alpha(0.0)
        })
        .hover(|s| {
            if active {
                s.bg(pal.accent_soft)
            } else {
                s.bg(pal.subtle_bg)
            }
        })
        .children_with_response(|ui| {
            ui.row().gap(6).items_center().children(|ui| {
                ui.row().w(8).h(8).rounded(4).bg(dot);
                ui.text(title)
                    .text_size(12)
                    .font_bold()
                    .text_color(if active {
                        pal.accent_text
                    } else {
                        pal.text_primary
                    });
            });
            ui.text(sub)
                .text_size(12)
                .text_color(pal.text_secondary)
                .tabular_nums(true);
        });
    resp.clicked()
}

fn spec_grid(ui: &mut Ui<'_>, pal: Palette, items: &[(&str, String)], cols: usize) {
    let cols = cols.max(1);
    ui.column().w_fill().children(|ui| {
        for (ri, chunk) in items.chunks(cols).enumerate() {
            if ri > 0 {
                ui.row().w_fill().h(1).bg(pal.divider);
            }
            ui.row().w_fill().gap(20).py(7).children(|ui| {
                for (k, v) in chunk {
                    let copyable = matches!(
                        *k,
                        "IPv4 地址" | "IPv6 地址" | "MAC 地址"
                    ) && !v.is_empty()
                        && v != "—";
                    if copyable {
                        let (_, resp) = ui
                            .column()
                            .w_fill()
                            .min_w(0)
                            .px(4)
                            .py(2)
                            .mx(-4)
                            .gap(2)
                            .rounded(5)
                            .hover(|s| s.bg(pal.subtle_bg))
                            .children_with_response(|ui| {
                                ui.row().w_fill().gap(4).items_center().children(|ui| {
                                    ui.text(*k).text_size(12).text_color(pal.text_tertiary);
                                    ui.icon(cpui::IconName::Copy)
                                        .size(10)
                                        .text_color(pal.text_tertiary);
                                });
                                ui.text(v)
                                    .text_size(14)
                                    .font_bold()
                                    .text_color(pal.text_primary)
                                    .tabular_nums(true)
                                    .truncate()
                                    .tooltip("点击复制");
                            });
                        if resp.clicked() {
                            ui.copy_text(v);
                            ui.toast(format!("已复制：{v}")).tone(cpui::Tone::Success);
                        }
                    } else {
                        ui.column()
                            .w_fill()
                            .min_w(0)
                            .py(2)
                            .gap(2)
                            .children(|ui| {
                                ui.text(*k).text_size(12).text_color(pal.text_tertiary);
                                ui.text(v)
                                    .text_size(14)
                                    .font_bold()
                                    .text_color(pal.text_primary)
                                    .tabular_nums(true)
                                    .truncate();
                            });
                    }
                }
                // Fill trailing empty slots so the last row aligns with earlier rows
                for _ in chunk.len()..cols {
                    ui.column().w_fill().min_w(0);
                }
            });
        }
    });
}

fn fmt_chart_rate(v: f32) -> String {
    if v < 1.0 {
        "0 B/s".into()
    } else {
        fmt_rate(v as u64)
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_area_chart(
    ui: &mut Ui<'_>,
    pal: Palette,
    color: Color,
    series: &[f32],
    secondary: Option<(&[f32], Color)>,
    max_y: f32,
    left_label: &str,
    right_label: &str,
    height: f32,
    primary_label: &str,
    secondary_label: Option<&str>,
    fmt_val: impl Fn(f32) -> String + 'static,
    extras: &[(&[f32], &str, fn(f32) -> String)],
) {
    let primary_owned = series.to_vec();
    let secondary_owned = secondary.map(|(s, c)| (s.to_vec(), c));
    let extras_owned: Vec<(Vec<f32>, String, fn(f32) -> String)> = extras
        .iter()
        .map(|(vals, label, f)| (vals.to_vec(), (*label).to_string(), *f))
        .collect();
    let left_s = left_label.to_string();
    let right_s = right_label.to_string();
    let p_label = primary_label.to_string();
    let s_label = secondary_label.map(|s| s.to_string());
    let pointer = ui.pointer();

    ui.canvas(Sizing::FILL, height)
        .track_pointer()
        .paint(move |p| {
            let (w, h) = p.size();
            if w < 40.0 || h < 40.0 {
                return;
            }
            p.rounded(Rect::new(0.0, 0.0, w, h), 8.0, pal.card_bg);

            let pad_x = 12.0;
            let pad_top = 22.0;
            let pad_bot = 20.0;
            let plot_w = (w - pad_x * 2.0).max(1.0);
            let plot_h = (h - pad_top - pad_bot).max(1.0);
            let safe_max = max_y.max(1.0);

            p.text(Font::ui(12.0), (pad_x, 5.0), &left_s, pal.text_tertiary);
            let rw = p.measure(Font::ui(12.0), &right_s);
            p.text(Font::ui(12.0), (w - pad_x - rw, 5.0), &right_s, pal.text_tertiary);
            p.text(Font::ui(12.0), (pad_x, h - 15.0), "60 秒", pal.text_tertiary);
            p.text(Font::ui(12.0), (w - pad_x - 10.0, h - 15.0), "0", pal.text_tertiary);

            for i in 0..=4 {
                let y = pad_top + plot_h * (i as f32 / 4.0);
                p.line((pad_x, y), (w - pad_x, y), 1.0, pal.divider.alpha(0.65));
            }
            for i in 0..=6 {
                let x = pad_x + plot_w * (i as f32 / 6.0);
                p.line(
                    (x, pad_top),
                    (x, pad_top + plot_h),
                    1.0,
                    pal.divider.alpha(0.35),
                );
            }

            let mut draw_line = |vals: &[f32], stroke_color: Color, fill: bool, stroke_w: f32| {
                if vals.len() < 2 {
                    return;
                }
                let total_slots = (HISTORY_LEN - 1) as f32;
                let start_offset = (HISTORY_LEN.saturating_sub(vals.len())) as f32;
                let mut line_path = Path::new();
                let mut area_path = Path::new();
                let base_y = pad_top + plot_h;
                let mut first_x = pad_x;
                let mut last_x = pad_x;

                for (i, &val) in vals.iter().enumerate() {
                    let x = pad_x + ((start_offset + i as f32) / total_slots) * plot_w;
                    let ratio = (val / safe_max).clamp(0.0, 1.0);
                    let y = pad_top + (1.0 - ratio) * plot_h;
                    if i == 0 {
                        first_x = x;
                        line_path.move_to(x, y);
                        area_path.move_to(x, base_y);
                        area_path.line_to(x, y);
                    } else {
                        line_path.line_to(x, y);
                        area_path.line_to(x, y);
                    }
                    last_x = x;
                }
                if fill {
                    area_path.line_to(last_x, base_y);
                    area_path.line_to(first_x, base_y);
                    area_path.close();
                    let stops = [
                        ColorStop::new(stroke_color.alpha(0.28), 0.0),
                        ColorStop::new(stroke_color.alpha(0.03), 1.0),
                    ];
                    p.fill_path_gradient(
                        &area_path,
                        FillRule::NonZero,
                        GradientShape::Linear(90.0),
                        &stops,
                        Rect::new(pad_x, pad_top, plot_w, plot_h),
                    );
                }
                p.stroke_path(
                    &line_path,
                    StrokeStyle::new(stroke_w)
                        .cap(LineCap::Round)
                        .join(LineJoin::Round),
                    stroke_color,
                );
            };

            if let Some((sec, sec_color)) = &secondary_owned {
                draw_line(sec, *sec_color, false, 1.8);
            }
            draw_line(&primary_owned, color, true, 2.0);

            let resp = p.response();
            if resp.hovered()
                && primary_owned.len() >= 2
                && let Some((px, py)) = pointer
            {
                let rect = resp.rect();
                let lx = px - rect.x;
                let ly = py - rect.y;
                if lx >= 0.0 && lx <= w && ly >= 0.0 && ly <= h {
                    let total_slots = (HISTORY_LEN - 1) as f32;
                    let start_slot = HISTORY_LEN.saturating_sub(primary_owned.len());
                    let raw_slot = ((lx - pad_x) / plot_w * total_slots).round();
                    let slot = raw_slot.clamp(start_slot as f32, total_slots) as usize;
                    let idx = slot - start_slot;
                    let hx = pad_x + (slot as f32 / total_slots) * plot_w;
                    let pval = primary_owned[idx];
                    let hy = pad_top + (1.0 - (pval / safe_max).clamp(0.0, 1.0)) * plot_h;

                    p.line(
                        (hx, pad_top),
                        (hx, pad_top + plot_h),
                        1.0,
                        pal.text_tertiary.alpha(0.55),
                    );

                    let sec_val = secondary_owned.as_ref().and_then(|(sec, sec_color)| {
                        let sec_start = HISTORY_LEN.saturating_sub(sec.len());
                        slot.checked_sub(sec_start)
                            .and_then(|si| sec.get(si).copied())
                            .map(|v| (v, *sec_color))
                    });
                    if let Some((sv, sec_color)) = sec_val {
                        let sy = pad_top + (1.0 - (sv / safe_max).clamp(0.0, 1.0)) * plot_h;
                        p.rounded(Rect::new(hx - 3.0, sy - 3.0, 6.0, 6.0), 3.0, pal.card_bg);
                        p.circle((hx, sy), 3.0, 1.5, sec_color);
                    }
                    p.rounded(Rect::new(hx - 3.5, hy - 3.5, 7.0, 7.0), 3.5, pal.card_bg);
                    p.circle((hx, hy), 3.5, 2.0, color);

                    let ago = (HISTORY_LEN - 1).saturating_sub(slot);
                    let time_str = if ago == 0 {
                        "当前".to_string()
                    } else {
                        format!("{ago} 秒前")
                    };
                    let mut tip = if let (Some(sl), Some((sv, _))) = (&s_label, sec_val) {
                        format!("{p_label} {} · {sl} {}", fmt_val(pval), fmt_val(sv))
                    } else {
                        format!("{p_label} {}", fmt_val(pval))
                    };
                    for (evals, elabel, efmt) in &extras_owned {
                        let extra_start = HISTORY_LEN.saturating_sub(evals.len());
                        if let Some(ev) =
                            slot.checked_sub(extra_start).and_then(|ei| evals.get(ei).copied())
                        {
                            tip.push_str(&format!(" · {elabel} {}", efmt(ev)));
                        }
                    }
                    tip.push_str(&format!(" ({time_str})"));
                    let font = Font::ui(11.5);
                    let tw = p.measure(font, &tip);
                    let box_w = tw + 14.0;
                    let box_h = 22.0;
                    let tx = if hx + 10.0 + box_w <= w - pad_x {
                        hx + 10.0
                    } else {
                        (hx - 10.0 - box_w).max(pad_x)
                    };
                    let ty = (hy - box_h * 0.5).clamp(pad_top, pad_top + plot_h - box_h);
                    p.rounded(
                        Rect::new(tx - 1.0, ty - 1.0, box_w + 2.0, box_h + 2.0),
                        6.0,
                        pal.border_soft,
                    );
                    p.rounded(Rect::new(tx, ty, box_w, box_h), 5.0, pal.card_bg);
                    p.text(font, (tx + 7.0, ty + 4.0), &tip, pal.text_primary);
                }
            }
        });
}
