use cpui::{IconName, Ui};

use crate::app::TaskManApp;
use crate::format::{fmt_bytes, fmt_percent_int, fmt_rate, fmt_uptime};
use crate::theme::Palette;

pub fn render(app: &mut TaskManApp, ui: &mut Ui<'_>, pal: Palette) {
    ui.row()
        .w_fill()
        .h(34)
        .px(12)
        .gap(10)
        .items_center()
        .bg(pal.header_bg)
        .children(|ui| {
            ui.text(format!("v{}", env!("CARGO_PKG_VERSION")))
                .text_size(12)
                .text_color(pal.text_tertiary)
                .tabular_nums(true);

            if let Some(snap) = &app.snapshot {
                let s = &snap.system;
                let mem_pct = if s.mem_total > 0 {
                    s.mem_used as f32 / s.mem_total as f32 * 100.0
                } else {
                    0.0
                };
                let net_rx: u64 = snap.hardware.nics.iter().map(|n| n.rx).sum();

                sep(ui, pal);
                stat_colored(ui, pal.cpu, "CPU", &fmt_percent_int(s.cpu), pal);
                stat_colored(ui, pal.mem, "内存", &fmt_percent_int(mem_pct), pal);
                stat_colored(ui, pal.net, "↓", &fmt_rate(net_rx), pal);
                sep(ui, pal);
                stat_pair(ui, pal, "进程", &s.process_count.to_string());
                stat_pair(ui, pal, "线程", &s.thread_count.to_string());
                stat_pair(ui, pal, "句柄", &s.handle_count.to_string());
                sep(ui, pal);
                stat_pair(ui, pal, "缓存", &fmt_bytes(s.cached));
                stat_pair(ui, pal, "分页池", &fmt_bytes(s.kernel_paged));
                sep(ui, pal);
                stat_pair(ui, pal, "已运行", &fmt_uptime(s.uptime_ms));
            } else {
                ui.text("正在采集系统数据...")
                    .text_size(12)
                    .text_color(pal.text_tertiary);
            }

            ui.spacer();

            // Refresh cadence control
            ui.row().gap(4).items_center().children(|ui| {
                if ui
                    .button(if app.paused { "继续" } else { "暂停" })
                    .icon(if app.paused {
                        IconName::Play
                    } else {
                        IconName::Pause
                    })
                    .icon_only()
                    .ghost()
                    .small()
                    .tooltip(if app.paused { "恢复实时刷新" } else { "暂停刷新" })
                    .clicked()
                {
                    app.toggle_paused();
                }

                let label = if app.paused {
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
                if ui
                    .button(label)
                    .ghost()
                    .small()
                    .tooltip("点击切换刷新间隔 (0.5s / 1s / 2s / 5s)")
                    .clicked()
                {
                    let next = match app.cfg.refresh_ms {
                        500 => 1000,
                        1000 => 2000,
                        2000 => 5000,
                        _ => 500,
                    };
                    app.set_refresh_ms(next);
                }
            });

            sep(ui, pal);

            // Privilege badge (click standard user badge to relaunch elevated)
            if app.elevated {
                ui.row()
                    .gap(4)
                    .px(7)
                    .py(2)
                    .rounded(5)
                    .bg(pal.ok_soft)
                    .items_center()
                    .children(|ui| {
                        ui.icon(IconName::ShieldCheck).size(12).text_color(pal.ok_text);
                        ui.text("管理员").text_size(12).text_color(pal.ok_text);
                    });
            } else {
                let (_, resp) = ui
                    .row()
                    .gap(4)
                    .px(7)
                    .py(2)
                    .rounded(5)
                    .bg(pal.subtle_bg)
                    .hover(|s| s.bg(pal.accent_soft))
                    .items_center()
                    .children_with_response(|ui| {
                        ui.icon(IconName::ShieldCheck)
                            .size(12)
                            .text_color(pal.text_secondary);
                        ui.text("标准权限 · 点击提权")
                            .text_size(12)
                            .text_color(pal.text_secondary);
                    });
                if resp.clicked() {
                    app.trigger_relaunch_admin();
                }
            }
        });
}

fn stat_pair(ui: &mut Ui<'_>, pal: Palette, k: &str, v: &str) {
    ui.row().gap(4).items_center().children(|ui| {
        ui.text(k).text_size(12).text_color(pal.text_tertiary);
        ui.text(v)
            .text_size(12)
            .text_color(pal.text_secondary)
            .tabular_nums(true);
    });
}

fn stat_colored(ui: &mut Ui<'_>, color: cpui::Color, k: &str, v: &str, pal: Palette) {
    ui.row().gap(4).items_center().children(|ui| {
        ui.text(k).text_size(12).text_color(color).font_bold();
        ui.text(v)
            .text_size(12)
            .text_color(pal.text_primary)
            .tabular_nums(true);
    });
}

fn sep(ui: &mut Ui<'_>, pal: Palette) {
    ui.column().w(1).h(12).bg(pal.divider);
}
