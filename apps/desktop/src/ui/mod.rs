pub mod editor;
pub mod file_tree;
pub mod icons;
pub mod inspector;
pub mod modals;
pub mod sidebar;
pub mod status_bar;
pub mod welcome;
pub mod widgets;

use rune::{col, el, row, Cx, El};

use crate::state::AppState;
use crate::theme::build_theme_for_prefs;

pub fn view(s: &AppState, cx: &mut Cx<AppState>) -> El {
    cx.zoom(s.zoom_factor());

    let system_dark = cx.system_dark();
    let (resolved_theme_id, pal, kit, md_style) =
        build_theme_for_prefs(&s.preferences, system_dark);

    let base = if s.vault.is_none() {
        welcome::welcome_screen(s, &pal, &kit)
    } else {
        let mut main_row = row().w_full().grow(1.0).min_h(0.0).fill(pal.bg_app);

        if s.sidebar_open {
            main_row = main_row
                .child(sidebar::sidebar(s, &pal, &kit))
                .child(el().w(1.0).h_full().fill(pal.border_subtle));
        }

        main_row = main_row.child(editor::editor_pane(
            s,
            resolved_theme_id,
            &pal,
            &kit,
            &md_style,
        ));

        if s.preferences.inspector_open {
            main_row = main_row
                .child(el().w(1.0).h_full().fill(pal.border_subtle))
                .child(inspector::inspector_panel(s, &pal, &kit));
        }

        col()
            .key("app-shell")
            .w_full()
            .h_full()
            .fill(pal.bg_app)
            .child(main_row)
            .child(el().w_full().h(1.0).fill(pal.border_subtle))
            .child(status_bar::status_bar(s, resolved_theme_id, &pal, &kit))
    };

    let mut layer = Vec::new();
    if s.theme_dropdown_open {
        layer.push(editor::render_theme_popover(
            resolved_theme_id,
            s.active_note.is_some(),
            &pal,
            &kit,
        ));
    }
    if let Some(modal) = modals::render_active_modal(s, resolved_theme_id, &pal, &kit) {
        layer.push(modal);
    }

    rune_kit::root(base, layer)
        .key("root")
        .w_full()
        .h_full()
        .on_drop_files(|state: &mut AppState, files, tx| {
            state.attach_paths(files, Some(tx));
        })
}
