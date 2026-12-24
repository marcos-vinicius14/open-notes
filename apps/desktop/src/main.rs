#![forbid(unsafe_code)]

use open_notes_desktop::config::{config_dir, PreferencesStore};
use open_notes_desktop::state::AppState;
use open_notes_desktop::ui;
use rune::{App, AppSpec, Appearance, CloseResponse};

fn main() {
    rune::set_app_id("open-notes");

    let cfg_dir = config_dir();
    let prefs_store = PreferencesStore::in_config_dir(&cfg_dir);
    let initial_prefs = prefs_store.load();
    let initial_scheme = initial_prefs.theme.to_color_scheme();

    let seed = initial_prefs.last_system_dark.map(|dark| Appearance {
        dark: Some(dark),
        reduced_motion: false,
    });
    let keep_store = prefs_store;
    rune::last_appearance(seed, move |appearance| {
        if let Some(dark) = appearance.dark {
            let mut prefs = keep_store.load();
            if prefs.last_system_dark != Some(dark) {
                prefs.last_system_dark = Some(dark);
                let _ = keep_store.save(&prefs);
            }
        }
    });

    let spec = AppSpec::<AppState> {
        setup: Some(|s, waker| s.set_waker(waker)),
        poll: Some(|s, now_s, tx| s.poll(now_s, tx)),
        ..AppSpec::new("Open Notes", (1280.0, 800.0), AppState::new, ui::view)
    };

    App::new(spec)
        .color_scheme(initial_scheme)
        .on_key_capture(open_notes_desktop::shortcuts::handle_key_preview)
        .on_close_request(|s, tx| {
            s.flush_save(Some(tx));
            CloseResponse::Close
        })
        .on_quit(|s, tx| {
            s.flush_save(Some(tx));
        })
        .run();
}
