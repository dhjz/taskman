use cpui::{IconName, Sizing, TableColumn, Tone, Ui};

use crate::app::TaskManApp;
use crate::format::startup_location_zh;
use crate::theme::Palette;

pub fn render(app: &mut TaskManApp, ui: &mut Ui<'_>, pal: Palette) {
    let waker = ui.waker();
    if !app.startup_loaded && !app.startup_busy {
        app.refresh_startup(waker.clone());
    }

    let items = app.filtered_startup_items();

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
                ui.text(format!("启动项 ({})", items.len()))
                    .text_size(13)
                    .font_bold()
                    .text_color(pal.text_primary)
                    .tabular_nums(true);

                if !app.elevated {
                    ui.text("提示：修改“所有用户 (HKLM)”启动项需要管理员权限")
                        .text_size(12)
                        .text_color(pal.text_tertiary);
                }

                ui.spacer();

                if let Some(sel_idx) = app.startup_selected
                    && let Some(it) = items.get(sel_idx).cloned()
                {
                    let can_toggle = it.blocked.is_none();
                    if can_toggle {
                        let label = if it.enabled { "禁用" } else { "启用" };
                        if ui.button(label).small().clicked() {
                            app.toggle_startup_item(&it.id, !it.enabled, waker.clone());
                        }
                    }
                    if let Some(path) = it.path.as_deref()
                        && ui
                            .button("打开文件位置")
                            .icon(IconName::FolderOpen)
                            .ghost()
                            .small()
                            .clicked()
                    {
                        #[cfg(windows)]
                        if let Err(e) = crate::win::open_file_location(path) {
                            app.toast(e, Tone::Warning);
                        }
                    }
                    ui.column().w(1).h(14).bg(pal.divider);
                }

                if ui
                    .button(if app.startup_busy {
                        "扫描中..."
                    } else {
                        "刷新"
                    })
                    .icon(IconName::Refresh)
                    .ghost()
                    .small()
                    .clicked()
                    && !app.startup_busy
                {
                    app.refresh_startup(waker.clone());
                }
            });

        ui.row().w_fill().h(1).bg(pal.divider);

        let columns = [
            TableColumn::new("名称")
                .w(Sizing::Fixed(220.0))
                .sortable()
                .resizable(),
            TableColumn::new("状态").w(86.0).sortable().resizable(),
            TableColumn::new("来源").w(160.0).sortable().resizable(),
            TableColumn::new("发布者").w(160.0).sortable().resizable(),
            TableColumn::new("命令").w(Sizing::FILL).sortable(),
        ];

        let mut icon_map = Vec::with_capacity(items.len());
        for it in &items {
            icon_map.push(app.get_icon(it.icon));
        }

        let mut toggle_req: Option<(String, bool)> = None;
        let prev_sort = app.startup_sort;

        let table_resp = ui
            .table(&columns, items.len())
            .h_fill()
            .row_height(34.0)
            .selected(&mut app.startup_selected)
            .sort(&mut app.startup_sort)
            .column_widths(&mut app.startup_col_widths)
            .show(|row_ui, i| {
                let it = &items[i];
                let icon_opt = icon_map[i].clone();

                row_ui.cell(|ui| {
                    ui.row().gap(6).items_center().children(|ui| {
                        if let Some(bmp) = icon_opt {
                            ui.image(&bmp).w(16).h(16);
                        } else {
                            ui.icon(IconName::Power)
                                .size(14)
                                .text_color(pal.text_tertiary);
                        }
                        ui.text(&it.name).text_size(12).text_color(pal.text_primary);
                        if !it.exists {
                            ui.text("文件缺失").text_size(12).text_color(pal.danger_text);
                        }
                    });
                });

                row_ui.cell(|ui| {
                    let (label, color) = if it.blocked.is_some() {
                        ("受管理", pal.text_tertiary)
                    } else if it.enabled {
                        ("已启用", pal.ok)
                    } else {
                        ("已禁用", pal.text_secondary)
                    };
                    ui.text(label).text_size(12).text_color(color);
                });

                let loc_label = startup_location_zh(it.location);
                row_ui.cell(|ui| {
                    ui.row().gap(4).items_center().children(|ui| {
                        ui.text(loc_label).text_size(12).text_color(pal.text_secondary);
                        if it.machine && !app.elevated {
                            ui.text("🛡").text_size(12);
                        }
                    });
                });

                row_ui
                    .text(it.publisher.as_deref().unwrap_or("—"))
                    .text_size(12)
                    .text_color(pal.text_secondary);

                row_ui
                    .text(&it.command)
                    .text_size(12)
                    .text_color(pal.text_tertiary);
            });

        if let Some(sel_idx) = app.startup_selected
            && let Some(it) = items.get(sel_idx).cloned()
        {
            ui.context_menu(&table_resp.response()).children(|ui| {
                if it.blocked.is_none() {
                    let lbl = if it.enabled { "禁用" } else { "启用" };
                    if ui.menu_item(lbl).icon(IconName::Power).clicked() {
                        toggle_req = Some((it.id.clone(), !it.enabled));
                    }
                }
                if let Some(path) = it.path.as_deref()
                    && ui
                        .menu_item("打开文件位置")
                        .icon(IconName::FolderOpen)
                        .clicked()
                {
                    #[cfg(windows)]
                    if let Err(e) = crate::win::open_file_location(path) {
                        app.toast(e, Tone::Warning);
                    }
                }
                if ui.menu_item("复制命令").icon(IconName::Copy).clicked() {
                    ui.copy_text(&it.command);
                    app.toast("已复制启动命令", Tone::Success);
                }
            });
        }

        if app.startup_sort != prev_sort
            && let Some(s) = app.startup_sort
        {
            app.cfg.startup_sort_col = s.column;
            app.cfg.startup_sort_desc = s.direction == cpui::SortDirection::Descending;
            app.cfg.save();
        }

        if let Some((id, en)) = toggle_req {
            app.toggle_startup_item(&id, en, waker);
        }
        });
    });
}
