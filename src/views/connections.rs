use cpui::{Align, IconName, Sizing, TableColumn, Tone, Ui};

use crate::app::TaskManApp;
use crate::format::tcp_state_zh;
use crate::model::ConnProtoFilter;
use crate::theme::Palette;

pub fn render(app: &mut TaskManApp, ui: &mut Ui<'_>, pal: Palette) {
    if !app.conn_loaded {
        app.refresh_connections();
    }

    let items = app.filtered_connections();

    ui.column()
        .w_fill()
        .h_fill()
        .px(16)
        .pb(14)
        .children(|ui| {
            ui.column()
                .w_fill()
                .h_fill()
                .rounded(12)
                .bg(pal.card_bg)
                .border(1.0, pal.border_soft)
                .children(|ui| {
                    ui.row()
                        .w_fill()
                        .h(42)
                        .px(14)
                        .gap(8)
                        .items_center()
                        .children(|ui| {
                ui.text(format!("网络与端口连接 ({})", items.len()))
                    .text_size(13)
                    .font_bold()
                    .text_color(pal.text_primary)
                    .tabular_nums(true);

                ui.column().w(1).h(14).bg(pal.divider);

                for (filter, label) in [
                    (ConnProtoFilter::All, "全部"),
                    (ConnProtoFilter::Tcp, "TCP"),
                    (ConnProtoFilter::Udp, "UDP"),
                    (ConnProtoFilter::Listen, "监听"),
                ] {
                    let active = app.conn_filter == filter;
                    let (_, r) = ui
                        .row()
                        .px(9)
                        .py(3)
                        .rounded(6)
                        .bg(if active {
                            pal.accent_soft
                        } else {
                            pal.card_bg
                        })
                        .hover(|s| {
                            if active {
                                s.bg(pal.accent_soft)
                            } else {
                                s.bg(pal.subtle_bg)
                            }
                        })
                        .children_with_response(|ui| {
                            ui.text(label).text_size(12).text_color(if active {
                                pal.accent_text
                            } else {
                                pal.text_secondary
                            });
                        });
                    if r.clicked() {
                        app.conn_filter = filter;
                        app.cfg.conn_filter = match filter {
                            ConnProtoFilter::All => "all",
                            ConnProtoFilter::Tcp => "tcp",
                            ConnProtoFilter::Udp => "udp",
                            ConnProtoFilter::Listen => "listen",
                        }
                        .into();
                        app.cfg.save();
                    }
                }

                ui.spacer();

                if let Some(sel_idx) = app.conn_selected
                    && let Some(c) = items.get(sel_idx).cloned()
                    && ui
                        .button("定位进程")
                        .icon(IconName::Search)
                        .ghost()
                        .small()
                        .clicked()
                {
                    app.jump_to_process(c.pid);
                }

                if ui
                    .button("刷新")
                    .icon(IconName::Refresh)
                    .ghost()
                    .small()
                    .clicked()
                {
                    app.refresh_connections();
                    app.toast("已刷新网络连接列表", Tone::Neutral);
                }
            });

        ui.row().w_fill().h(1).bg(pal.divider);

        let columns = [
            TableColumn::new("协议").w(70.0).sortable().resizable(),
            TableColumn::new("本地地址").w(160.0).sortable().resizable(),
            TableColumn::new("本地端口")
                .w(82.0)
                .align(Align::End)
                .sortable()
                .resizable(),
            TableColumn::new("远程地址").w(160.0).sortable().resizable(),
            TableColumn::new("远程端口")
                .w(82.0)
                .align(Align::End)
                .sortable()
                .resizable(),
            TableColumn::new("状态").w(96.0).sortable().resizable(),
            TableColumn::new("PID")
                .w(72.0)
                .align(Align::End)
                .sortable()
                .resizable(),
            TableColumn::new("进程名").w(Sizing::FILL).sortable(),
        ];

        let prev_sort = app.conn_sort;
        let table_resp = ui
            .table(&columns, items.len())
            .h_fill()
            .row_height(36.0)
            .selected(&mut app.conn_selected)
            .sort(&mut app.conn_sort)
            .column_widths(&mut app.conn_col_widths)
            .show(|row_ui, i| {
                let c = &items[i];
                let proto = if c.ipv6 {
                    format!("{}6", c.protocol.to_ascii_uppercase())
                } else {
                    c.protocol.to_ascii_uppercase()
                };
                row_ui.text(proto).text_size(13).text_color(if c.protocol == "tcp" {
                    pal.accent
                } else {
                    pal.net
                });
                row_ui
                    .text(&c.local_address)
                    .text_size(13)
                    .text_color(pal.text_primary)
                    .tabular_nums(true);
                row_ui
                    .text(c.local_port.to_string())
                    .text_size(13)
                    .text_color(pal.text_primary)
                    .tabular_nums(true);
                row_ui
                    .text(c.remote_address.as_deref().unwrap_or("—"))
                    .text_size(13)
                    .text_color(pal.text_secondary)
                    .tabular_nums(true);
                row_ui
                    .text(
                        c.remote_port
                            .map_or_else(|| "—".into(), |p| p.to_string()),
                    )
                    .text_size(13)
                    .text_color(pal.text_secondary)
                    .tabular_nums(true);
                row_ui.text(tcp_state_zh(c.state)).text_size(13).text_color(
                    if c.state == Some("listen") {
                        pal.ok
                    } else {
                        pal.text_secondary
                    },
                );
                row_ui
                    .text(c.pid.to_string())
                    .text_size(13)
                    .text_color(pal.text_secondary)
                    .tabular_nums(true);
                let pname = app
                    .pid_names
                    .get(&c.pid)
                    .map(String::as_str)
                    .unwrap_or("—");
                row_ui
                    .text(pname)
                    .text_size(13)
                    .text_color(pal.text_primary);
            });

        if app.conn_sort != prev_sort
            && let Some(s) = app.conn_sort
        {
            app.cfg.conn_sort_col = s.column;
            app.cfg.conn_sort_desc = s.direction == cpui::SortDirection::Descending;
            app.cfg.save();
        }

        if let Some(sel_idx) = app.conn_selected
            && let Some(c) = items.get(sel_idx).cloned()
        {
            ui.context_menu(&table_resp.response()).children(|ui| {
                if ui.menu_item("定位到进程页").icon(IconName::Search).clicked() {
                    app.jump_to_process(c.pid);
                }
                if ui.menu_item("复制本地地址:端口").icon(IconName::Copy).clicked() {
                    ui.copy_text(format!("{}:{}", c.local_address, c.local_port));
                    app.toast("已复制本地端点", Tone::Success);
                }
                if let (Some(ra), Some(rp)) = (&c.remote_address, c.remote_port)
                    && ui.menu_item("复制远程地址:端口").icon(IconName::Copy).clicked()
                {
                    ui.copy_text(format!("{ra}:{rp}"));
                    app.toast("已复制远程端点", Tone::Success);
                }
                if ui.menu_item("复制 PID").icon(IconName::Copy).clicked() {
                    ui.copy_text(c.pid.to_string());
                    app.toast(format!("已复制 PID：{}", c.pid), Tone::Success);
                }
            });
        }
        });
    });
}
