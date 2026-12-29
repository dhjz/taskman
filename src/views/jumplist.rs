use cpui::{IconName, Tone, Ui};

use crate::app::TaskManApp;
use crate::theme::Palette;

#[cfg(windows)]
use crate::jumplist::{self, JumpListDraft};

pub fn render(app: &mut TaskManApp, ui: &mut Ui<'_>, pal: Palette) {
    #[cfg(not(windows))]
    {
        let _ = (app, pal);
        ui.text("任务栏快捷菜单管理仅支持 Windows");
        return;
    }

    #[cfg(windows)]
    render_windows(app, ui, pal);
}

#[cfg(windows)]
fn apply_and_toast(app: &mut TaskManApp, ok_msg: &str) {
    match jumplist::save_and_apply(&app.jumplist.items) {
        Ok(()) => app.toast(ok_msg, Tone::Success),
        Err(e) => app.toast(e, Tone::Danger),
    }
}

#[cfg(windows)]
fn render_windows(app: &mut TaskManApp, ui: &mut Ui<'_>, pal: Palette) {
    if !app.jumplist.loaded {
        app.jumplist.items = jumplist::load_items();
        app.jumplist.loaded = true;
    }

    let mut open_edit = false;
    let mut open_del = false;
    let mut open_restore = false;

    ui.column()
        .w_fill()
        .h_fill()
        .px(16)
        .pb(14)
        .gap(10)
        .children(|ui| {
            ui.row()
                .w_fill()
                .px(12)
                .py(8)
                .gap(8)
                .rounded(10)
                .bg(pal.accent_soft)
                .items_center()
                .children(|ui| {
                    ui.icon(IconName::Info)
                        .size(14)
                        .text_color(pal.accent_text);
                    ui.text("右键任务栏上的 TaskMan 图标即可看到以下入口，修改即时生效（无需重启资源管理器）")
                        .text_size(12)
                        .text_color(pal.accent_text);
                });

            ui.column()
                .w_fill()
                .h_fill()
                .min_h(0)
                .rounded(12)
                .bg(pal.card_bg)
                .border(1.0, pal.border_soft)
                .children(|ui| {
                    let active_count = app.jumplist.items.iter().filter(|x| x.enabled).count();
                    let total_count = app.jumplist.items.len();

                    ui.row()
                        .w_fill()
                        .h(46)
                        .px(14)
                        .gap(8)
                        .items_center()
                        .children(|ui| {
                            ui.text(format!("快捷菜单项（{active_count}/{total_count} 启用）"))
                                .text_size(13)
                                .font_bold()
                                .text_color(pal.text_primary)
                                .tabular_nums(true);
                            ui.spacer();
                            if ui
                                .button("添加条目")
                                .icon(IconName::Plus)
                                .small()
                                .primary()
                                .clicked()
                            {
                                app.jumplist.editing_idx = None;
                                app.jumplist.draft = JumpListDraft::default();
                                open_edit = true;
                            }
                            if ui
                                .button("重新应用")
                                .icon(IconName::Refresh)
                                .small()
                                .ghost()
                                .clicked()
                            {
                                apply_and_toast(app, "已重新注册任务栏快捷菜单");
                            }
                            if ui
                                .button("恢复默认")
                                .icon(IconName::History)
                                .small()
                                .ghost()
                                .clicked()
                            {
                                open_restore = true;
                            }
                        });

                    ui.row().w_fill().h(1).bg(pal.divider);

                    let snapshot = app.jumplist.items.clone();
                    let mut act_move: Option<(usize, i32)> = None;
                    let mut act_toggle: Option<usize> = None;
                    let mut act_edit: Option<usize> = None;
                    let mut act_delete: Option<usize> = None;

                    ui.scroll()
                        .w_fill()
                        .h_fill()
                        .min_h(0)
                        .p(12)
                        .gap(4)
                        .children(|ui| {
                            if snapshot.is_empty() {
                                ui.text("暂无菜单项，点击右上角「添加条目」新增。")
                                    .text_size(13)
                                    .text_color(pal.text_tertiary);
                            }
                            for (idx, item) in snapshot.iter().enumerate() {
                                let sub = if item.args.is_empty() {
                                    item.target.clone()
                                } else {
                                    format!("{} {}", item.target, item.args)
                                };

                                ui.row()
                                    .w_fill()
                                    .px(10)
                                    .py(7)
                                    .gap(8)
                                    .rounded(8)
                                    .bg(pal.subtle_bg.alpha(if item.enabled {
                                        0.45
                                    } else {
                                        0.22
                                    }))
                                    .border(1.0, pal.border_soft.alpha(0.6))
                                    .items_center()
                                    .children(|ui| {
                                        ui.row()
                                            .px(6)
                                            .py(2)
                                            .rounded(4)
                                            .bg(if item.enabled {
                                                pal.ok_soft
                                            } else {
                                                pal.subtle_bg
                                            })
                                            .children(|ui| {
                                                ui.text(if item.enabled { "启用" } else { "禁用" })
                                                    .text_size(11)
                                                    .text_color(if item.enabled {
                                                        pal.ok_text
                                                    } else {
                                                        pal.text_tertiary
                                                    });
                                            });

                                        ui.column()
                                            .w_fill()
                                            .min_w(0)
                                            .gap(2)
                                            .children(|ui| {
                                                ui.row().gap(6).items_center().children(|ui| {
                                                    ui.text(&item.title)
                                                        .text_size(13)
                                                        .font_bold()
                                                        .text_color(if item.enabled {
                                                            pal.text_primary
                                                        } else {
                                                            pal.text_tertiary
                                                        })
                                                        .truncate();
                                                    if item.run_as_admin {
                                                        ui.text("管理员")
                                                            .text_size(11)
                                                            .text_color(pal.warn_text);
                                                    }
                                                });
                                                ui.text(sub)
                                                    .text_size(11)
                                                    .text_color(pal.text_tertiary)
                                                    .truncate();
                                            });

                                        ui.row().gap(4).items_center().children(|ui| {
                                            if idx > 0
                                                && ui.button("↑").small().ghost().clicked()
                                            {
                                                act_move = Some((idx, -1));
                                            }
                                            if idx + 1 < snapshot.len()
                                                && ui.button("↓").small().ghost().clicked()
                                            {
                                                act_move = Some((idx, 1));
                                            }
                                            let t_label = if item.enabled { "禁用" } else { "启用" };
                                            if ui.button(t_label).small().ghost().clicked() {
                                                act_toggle = Some(idx);
                                            }
                                            if ui.button("编辑").small().ghost().clicked() {
                                                act_edit = Some(idx);
                                            }
                                            if ui.button("删除").small().ghost().clicked() {
                                                act_delete = Some(idx);
                                            }
                                        });
                                    });
                            }
                        });

                    if let Some((idx, dir)) = act_move {
                        let target = if dir < 0 { idx - 1 } else { idx + 1 };
                        if target < app.jumplist.items.len() {
                            app.jumplist.items.swap(idx, target);
                            apply_and_toast(app, "已更新顺序");
                        }
                    }
                    if let Some(idx) = act_toggle
                        && let Some(it) = app.jumplist.items.get_mut(idx)
                    {
                        it.enabled = !it.enabled;
                        let msg = if it.enabled {
                            format!("已启用：{}", it.title)
                        } else {
                            format!("已禁用：{}", it.title)
                        };
                        apply_and_toast(app, &msg);
                    }
                    if let Some(idx) = act_edit
                        && let Some(it) = app.jumplist.items.get(idx)
                    {
                        app.jumplist.draft = JumpListDraft {
                            title: it.title.clone(),
                            target: it.target.clone(),
                            args: it.args.clone(),
                            icon_file: it.icon_file.clone(),
                            run_as_admin: it.run_as_admin,
                        };
                        app.jumplist.editing_idx = Some(idx);
                        open_edit = true;
                    }
                    if let Some(idx) = act_delete {
                        app.jumplist.confirm_delete = Some(idx);
                        open_del = true;
                    }
                });
        });

    if open_edit {
        ui.open_dialog("jl_edit");
    }
    if open_del {
        ui.open_dialog("jl_confirm_delete");
    }
    if open_restore {
        ui.open_dialog("jl_confirm_restore");
    }

    render_edit_dialog(app, ui, pal);
    render_delete_dialog(app, ui, pal);
    render_restore_dialog(app, ui, pal);
}

#[cfg(windows)]
fn render_edit_dialog(app: &mut TaskManApp, ui: &mut Ui<'_>, pal: Palette) {
    let is_edit = app.jumplist.editing_idx.is_some();
    let title = if is_edit {
        "编辑快捷菜单项"
    } else {
        "添加快捷菜单项"
    };
    let mut close_now = false;

    ui.dialog("jl_edit").title(title).children(|ui| {
        ui.column().w_fill().gap(10).children(|ui| {
            if !is_edit {
                ui.text("快捷预设（点击一键填入）：")
                    .text_size(12)
                    .text_color(pal.text_tertiary);
                let presets = jumplist::default_items();
                for chunk in presets.chunks(4) {
                    ui.row().w_fill().gap(6).children(|ui| {
                        for p in chunk {
                            if ui.button(&p.title).small().ghost().clicked() {
                                app.jumplist.draft = JumpListDraft {
                                    title: p.title.clone(),
                                    target: p.target.clone(),
                                    args: p.args.clone(),
                                    icon_file: p.icon_file.clone(),
                                    run_as_admin: p.run_as_admin,
                                };
                            }
                        }
                    });
                }
                ui.row().w_fill().h(1).bg(pal.divider);
            }

            ui.row().w_fill().gap(8).items_center().children(|ui| {
                ui.text("显示名称")
                    .w(68)
                    .text_size(12)
                    .text_color(pal.text_secondary);
                ui.text_input(&mut app.jumplist.draft.title)
                    .placeholder("例如：声音设置")
                    .w_fill();
            });

            ui.row().w_fill().gap(8).items_center().children(|ui| {
                ui.text("目标路径")
                    .w(68)
                    .text_size(12)
                    .text_color(pal.text_secondary);
                ui.text_input(&mut app.jumplist.draft.target)
                    .placeholder("例如：control.exe 或程序完整路径")
                    .w_fill();
                if ui
                    .button("浏览")
                    .icon(IconName::FolderOpen)
                    .small()
                    .ghost()
                    .clicked()
                    && let Some(path) = crate::win::pick_file_dialog()
                {
                    app.jumplist.draft.target = path;
                }
            });

            ui.row().w_fill().gap(8).items_center().children(|ui| {
                ui.text("启动参数")
                    .w(68)
                    .text_size(12)
                    .text_color(pal.text_secondary);
                ui.text_input(&mut app.jumplist.draft.args)
                    .placeholder("可选，例如：mmsys.cpl")
                    .w_fill();
            });

            ui.row().w_fill().gap(8).items_center().children(|ui| {
                ui.text("图标路径")
                    .w(68)
                    .text_size(12)
                    .text_color(pal.text_secondary);
                ui.text_input(&mut app.jumplist.draft.icon_file)
                    .placeholder("可选，留空跟随目标程序")
                    .w_fill();
            });

            ui.row().w_fill().pl(76).items_center().children(|ui| {
                ui.checkbox(&mut app.jumplist.draft.run_as_admin, "以管理员身份运行");
            });

            ui.row().w_fill().gap(8).items_center().children(|ui| {
                ui.spacer();
                if ui.button("取消").ghost().clicked() {
                    close_now = true;
                }
                if ui.button("保存").primary().clicked() {
                    let t = app.jumplist.draft.title.trim().to_string();
                    let target = app.jumplist.draft.target.trim().to_string();
                    if t.is_empty() || target.is_empty() {
                        app.toast("请填写显示名称和目标路径", Tone::Warning);
                    } else {
                        let args = app.jumplist.draft.args.trim().to_string();
                        let icon_file = app.jumplist.draft.icon_file.trim().to_string();
                        let run_as_admin = app.jumplist.draft.run_as_admin;
                        if let Some(idx) = app.jumplist.editing_idx {
                            if let Some(it) = app.jumplist.items.get_mut(idx) {
                                it.title = t.clone();
                                it.target = target;
                                it.args = args;
                                it.run_as_admin = run_as_admin;
                                if it.icon_file != icon_file {
                                    it.icon_file = icon_file;
                                    it.icon_index = 0;
                                }
                            }
                        } else {
                            app.jumplist.items.push(jumplist::JumpListItem {
                                title: t.clone(),
                                target,
                                args,
                                icon_file,
                                icon_index: 0,
                                run_as_admin,
                                enabled: true,
                            });
                        }
                        app.jumplist.editing_idx = None;
                        apply_and_toast(app, &format!("已保存并生效：{t}"));
                        close_now = true;
                    }
                }
            });
        });
    });

    if close_now {
        ui.close_dialog("jl_edit");
    }
}

#[cfg(windows)]
fn render_delete_dialog(app: &mut TaskManApp, ui: &mut Ui<'_>, pal: Palette) {
    let mut close_now = false;
    let name = app
        .jumplist
        .confirm_delete
        .and_then(|i| app.jumplist.items.get(i))
        .map(|it| it.title.clone())
        .unwrap_or_default();

    ui.dialog("jl_confirm_delete")
        .title("删除确认")
        .children(|ui| {
            ui.column().w_fill().gap(12).children(|ui| {
                ui.text(format!("确定从任务栏快捷菜单中删除「{name}」吗？"))
                    .text_size(13)
                    .text_color(pal.text_primary);
                ui.row().w_fill().gap(8).items_center().children(|ui| {
                    ui.spacer();
                    if ui.button("取消").ghost().clicked() {
                        app.jumplist.confirm_delete = None;
                        close_now = true;
                    }
                    if ui.button("确认删除").danger().clicked() {
                        if let Some(idx) = app.jumplist.confirm_delete.take()
                            && idx < app.jumplist.items.len()
                        {
                            let removed = app.jumplist.items.remove(idx);
                            apply_and_toast(app, &format!("已删除：{}", removed.title));
                        }
                        close_now = true;
                    }
                });
            });
        });

    if close_now {
        ui.close_dialog("jl_confirm_delete");
    }
}

#[cfg(windows)]
fn render_restore_dialog(app: &mut TaskManApp, ui: &mut Ui<'_>, pal: Palette) {
    let mut close_now = false;
    ui.dialog("jl_confirm_restore")
        .title("恢复默认")
        .children(|ui| {
            ui.column().w_fill().gap(12).children(|ui| {
                ui.text("确定恢复为默认的 10 个系统工具快捷入口吗？")
                    .text_size(13)
                    .text_color(pal.text_primary);
                ui.row().w_fill().gap(8).items_center().children(|ui| {
                    ui.spacer();
                    if ui.button("取消").ghost().clicked() {
                        close_now = true;
                    }
                    if ui.button("确认恢复").danger().clicked() {
                        app.jumplist.items = jumplist::default_items();
                        apply_and_toast(app, "已恢复默认任务栏快捷菜单");
                        close_now = true;
                    }
                });
            });
        });

    if close_now {
        ui.close_dialog("jl_confirm_restore");
    }
}
