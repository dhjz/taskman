#![windows_subsystem = "windows"]

mod app;
mod config;
mod format;
#[cfg(windows)]
mod jumplist;
mod model;
mod plugins;
mod sampler;
mod theme;
mod updater;
mod views;
#[cfg(windows)]
mod win;

use cpui::{Bitmap, Locale, Options};

pub const APP_ICON_PNG: &[u8] = include_bytes!("../assets/app-64.png");

fn main() -> Result<(), cpui::Error> {
    let args: Vec<String> = std::env::args().skip(1).collect();

    // Elevated helper mode used when toggling IFEO taskmgr.exe replacement from a standard user.
    #[cfg(windows)]
    if args.len() == 2 && args[0] == "--taskmgr-replace" {
        let enable = args[1] == "on";
        let _ = win::apply_taskmgr_replace_direct(enable);
        return Ok(());
    }

    // When relaunching elevated, briefly wait for the previous instance to release the mutex.
    let elevated_handoff = args.iter().any(|a| a == "--elevated-handoff");
    #[cfg(windows)]
    {
        if elevated_handoff {
            let mut claimed = false;
            for _ in 0..30 {
                if win::claim_single_instance() {
                    claimed = true;
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            if !claimed {
                return Ok(());
            }
        } else if !win::claim_single_instance() {
            return Ok(());
        }
    }

    let cfg = config::AppConfig::load();
    let initial_appearance = cfg.theme.to_appearance();
    let start_hidden = args.iter().any(|a| a == "--hidden") || !cfg.show_on_startup;
    let init_w = cfg.win_w;
    let init_h = cfg.win_h;
    let app = app::TaskManApp::new(cfg, start_hidden);

    let mut options = Options::new("TaskMan")
        .size(init_w, init_h)
        .min_size(880, 560)
        .centered()
        .decorations(false)
        .appearance(initial_appearance)
        .themes(theme::light_theme(), theme::dark_theme())
        .locale(Locale::zh_cn())
        .app_id("io.taskman.cpui");

    if let Ok(bmp) = Bitmap::from_png(APP_ICON_PNG) {
        options = options.icon(bmp);
    }

    #[cfg(windows)]
    std::thread::spawn(jumplist::register);

    cpui::run(options, app)
}
