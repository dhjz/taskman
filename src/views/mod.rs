mod connections;
mod detail_panel;
mod modals;
mod performance;
mod processes;
mod settings;
mod startup;
mod statusbar;
mod topbar;

use cpui::Ui;

use crate::app::TaskManApp;
use crate::model::Page;
use crate::theme::Palette;

pub fn render_root(app: &mut TaskManApp, ui: &mut Ui<'_>, pal: Palette) {
    ui.column()
        .w_fill()
        .h_fill()
        .bg(pal.canvas_bg)
        .children(|ui| {
            topbar::render(app, ui, pal);
            ui.row().w_fill().h(1).bg(pal.divider);

            ui.column()
                .w_fill()
                .h_fill()
                .min_h(0)
                .children(|ui| match app.page {
                    Page::Processes => processes::render(app, ui, pal),
                    Page::Performance => performance::render(app, ui, pal),
                    Page::Startup => startup::render(app, ui, pal),
                    Page::Connections => connections::render(app, ui, pal),
                    Page::Settings => settings::render(app, ui, pal),
                });

            ui.row().w_fill().h(1).bg(pal.divider);
            statusbar::render(app, ui, pal);
        });

    modals::render_all(app, ui, pal);
}
