use cpui::{IconName, Tone, Ui};

use crate::app::TaskManApp;
use crate::theme::Palette;

pub fn render_all(app: &mut TaskManApp, ui: &mut Ui<'_>, pal: Palette) {
    render_run_task(app, ui, pal);
    render_file_lock(app, ui, pal);
    render_confirm_kill(app, ui, pal);
}

fn render_run_task(app: &mut TaskManApp, ui: &mut Ui<'_>, pal: Palette) {
    let mut close_now = false;
    ui.dialog("run_task")
        .title("运行新任务")
        .children(|ui| {
            ui.column().w_fill().gap(12).children(|ui| {
            ui.text("输入程序名、路径或命令（如 cmd、notepad、regedit）")
                .text_size(12)
                .text_color(pal.text_secondary);
            ui.text_input(&mut app.run_task.command)
                .placeholder("例如：powershell.exe")
                .w_fill();
            ui.checkbox(&mut app.run_task.as_admin, "以管理员权限创建此任务");
            ui.row().w_fill().gap(8).items_center().children(|ui| {
                ui.spacer();
                if ui.button("取消").ghost().clicked() {
                    close_now = true;
                }
                if ui.button("运行").icon(IconName::Play).primary().clicked() {
                    #[cfg(windows)]
                    match crate::win::run_new_task(&app.run_task.command, app.run_task.as_admin) {
                        Ok(()) => {
                            app.toast(format!("已启动：{}", app.run_task.command), Tone::Success);
                            app.run_task.command.clear();
                            close_now = true;
                        }
                        Err(e) => app.toast(e, Tone::Danger),
                    }
                }
            });
        });
    });
    if close_now {
        ui.close_dialog("run_task");
    }
}

fn render_file_lock(app: &mut TaskManApp, ui: &mut Ui<'_>, pal: Palette) {
    let waker = ui.waker();
    let mut close_now = false;
    let mut jump_pid: Option<u32> = None;

    ui.dialog("file_lock")
        .title("文件占用解锁 / 句柄查看器")
        .children(|ui| {
            ui.column().w_fill().gap(10).children(|ui| {
                ui.text("选择或粘贴被占用的文件/目录路径，TaskMan 将通过 Restart Manager 查找占用进程。")
                    .text_size(12)
                    .text_color(pal.text_secondary);

                ui.row().w_fill().gap(6).items_center().children(|ui| {
                    ui.text_input(&mut app.file_lock.path_input)
                        .placeholder("例如：D:\\path\\to\\locked.dll")
                        .w_fill();
                    if ui
                        .button("浏览...")
                        .icon(IconName::FolderOpen)
                        .clicked()
                    {
                        #[cfg(windows)]
                        if let Some(p) = crate::win::pick_file_dialog() {
                            app.file_lock.path_input = p;
                        }
                    }
                    if ui
                        .button(if app.file_lock.busy { "检测中..." } else { "检测" })
                        .icon(IconName::Search)
                        .primary()
                        .clicked()
                        && !app.file_lock.busy
                    {
                        app.start_file_lock_check(waker.clone());
                    }
                });

                if let Some(err) = &app.file_lock.error {
                    ui.row()
                        .w_fill()
                        .p(8)
                        .rounded(6)
                        .bg(pal.danger_soft)
                        .children(|ui| {
                            ui.text(err).text_size(12).text_color(pal.danger_text);
                        });
                }

                if let Some(report) = &app.file_lock.report {
                    let lockers = report.lockers.clone();
                    let summary = format!(
                        "已检查 {} 个文件，未检查 {} 个{}",
                        report.files_checked,
                        report.unchecked,
                        if report.truncated { "（目录过大已截断）" } else { "" }
                    );
                    ui.text(summary).text_size(12).text_color(pal.text_tertiary);

                    if lockers.is_empty() {
                        ui.row()
                            .w_fill()
                            .p(16)
                            .rounded(8)
                            .bg(pal.subtle_bg)
                            .items_center()
                            .children(|ui| {
                                ui.text("未发现可见的占用进程（若被受保护进程占用，可尝试以管理员身份重启）")
                                    .text_size(12)
                                    .text_color(pal.text_secondary);
                            });
                    } else {
                        ui.scroll()
                            .w_fill()
                            .max_h(260)
                            .gap(6)
                            .children(|ui| {
                                for locker in lockers {
                                    ui.row()
                                        .w_fill()
                                        .p(8)
                                        .rounded(7)
                                        .bg(pal.subtle_bg)
                                        .gap(8)
                                        .items_center()
                                        .children(|ui| {
                                            ui.column().w_fill().gap(2).children(|ui| {
                                                ui.text(format!(
                                                    "{}  (PID {})",
                                                    locker.app_name, locker.pid
                                                ))
                                                .text_size(12)
                                                .font_bold()
                                                .text_color(pal.text_primary)
                                                .tabular_nums(true);
                                                if let Some(svc) = &locker.service {
                                                    ui.text(format!("服务：{svc}"))
                                                        .text_size(12)
                                                        .text_color(pal.text_secondary);
                                                }
                                            });
                                            if ui.button("定位").small().ghost().clicked() {
                                                jump_pid = Some(locker.pid);
                                                close_now = true;
                                            }
                                            if ui.button("结束").small().danger().clicked() {
                                                match argus_core::actions::terminate(
                                                    locker.pid,
                                                    locker.create_time,
                                                    false,
                                                ) {
                                                    Ok(()) => {
                                                        app.toast(
                                                            format!("已结束占用进程 {}", locker.app_name),
                                                            Tone::Success,
                                                        );
                                                        app.start_file_lock_check(waker.clone());
                                                    }
                                                    Err(e) => app.toast(
                                                        crate::format::fmt_action_error(&e),
                                                        Tone::Danger,
                                                    ),
                                                }
                                            }
                                        });
                                }
                            });
                    }
                }

                ui.row().w_fill().children(|ui| {
                    ui.spacer();
                    if ui.button("关闭").ghost().clicked() {
                        close_now = true;
                    }
                });
            });
        });

    if let Some(pid) = jump_pid {
        app.jump_to_process(pid);
    }
    if close_now {
        ui.close_dialog("file_lock");
    }
}

fn render_confirm_kill(app: &mut TaskManApp, ui: &mut Ui<'_>, pal: Palette) {
    let mut close_now = false;
    let mut confirm_target = None;

    if let Some(target) = app.pending_kill.clone() {
        let title = if target.tree {
            "确认结束进程树"
        } else {
            "确认结束任务"
        };
        ui.dialog("confirm_kill")
            .title(title)
            .children(|ui| {
                ui.column().w_fill().gap(12).children(|ui| {
                let desc = if target.tree {
                    format!(
                        "确定要结束 “{}” (PID {}) 及其所有子进程吗？未保存的数据将会丢失。",
                        target.name, target.pid
                    )
                } else {
                    format!(
                        "确定要结束 “{}” (PID {}) 吗？未保存的数据将会丢失。",
                        target.name, target.pid
                    )
                };
                ui.text(desc).text_size(13).text_color(pal.text_primary);
                ui.row().w_fill().gap(8).children(|ui| {
                    ui.spacer();
                    if ui.button("取消").ghost().clicked() {
                        close_now = true;
                    }
                    if ui.button("结束").danger().clicked() {
                        confirm_target = Some(target.clone());
                        close_now = true;
                    }
                });
            });
        });
    }

    if let Some(t) = confirm_target {
        app.execute_kill(&t);
    }
    if close_now {
        app.pending_kill = None;
        ui.close_dialog("confirm_kill");
    }
}
