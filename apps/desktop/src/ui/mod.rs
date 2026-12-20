pub mod editor;
pub mod file_tree;
pub mod modals;
pub mod sidebar;
pub mod welcome;
pub mod widgets;

use rune::{el, row, Cx, El};

use crate::shortcuts::handle_key_preview;
use crate::state::AppState;
use crate::theme::{build_theme, resolve_is_dark};

pub fn view(s: &AppState, cx: &mut Cx<AppState>) -> El {
    let system_dark = cx.system_dark();
    let is_dark = resolve_is_dark(s.theme_preference(), system_dark);
    let (pal, kit) = build_theme(is_dark);

    let base = if s.vault.is_none() {
        welcome::welcome_screen(s, &pal, &kit)
    } else {
        let mut shell = row().key("app-shell").w_full().h_full().fill(pal.bg_app);

        if s.sidebar_open {
            shell = shell
                .child(sidebar::sidebar(s, &pal, &kit))
                .child(el().w(1.0).h_full().fill(pal.border_subtle));
        }

        shell.child(editor::editor_pane(s, &pal, &kit))
    };

    let mut layer = Vec::new();
    if let Some(modal) = modals::render_active_modal(s, &pal, &kit) {
        layer.push(modal);
    }

    rune_kit::root(base, layer)
        .key("root")
        .w_full()
        .h_full()
        .on_key_preview(handle_key_preview)
        .on_drop_files(|state: &mut AppState, files, tx| {
            state.attach_paths(files, Some(tx));
        })
}
