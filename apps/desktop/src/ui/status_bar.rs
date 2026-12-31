use rune::{el, row, text, Cursor, El};
use rune_kit::Kit;

use crate::markdown_utils::count_words;
use crate::state::{AppState, EditorMode};
use crate::theme::{theme_meta, CajueiroPalette};
use crate::ui::icons::{svg_icon, CLOUD, MINUS, PLUS};

pub fn status_bar(
    s: &AppState,
    resolved_theme_id: crate::config::ThemeId,
    pal: &CajueiroPalette,
    kit: &Kit,
) -> El {
    let meta = theme_meta(resolved_theme_id);
    let summary = match &s.active_note {
        Some(note) => {
            let file_name = note
                .relative_path
                .rsplit_once('/')
                .map_or(note.relative_path.as_str(), |(_, n)| n);
            let words = count_words(&s.editor.text);
            let word_label = if words == 1 { "word" } else { "words" };
            format!(
                "Loaded {file_name} · {words} {word_label} · Markdown · Theme: {}",
                meta.name
            )
        }
        None => format!("Markdown · Theme: {}", meta.name),
    };

    let sync_btn = row()
        .key("btn-sync-status")
        .role("button")
        .label("Sync: Coming soon")
        .focusable(true)
        .focus_ring(2.0, 0.0, pal.accent)
        .px(10.0)
        .h_full()
        .gap(6.0)
        .center_y()
        .hover(pal.bg_hover)
        .cursor(Cursor::Pointer)
        .child(svg_icon(&CLOUD, 13.0, pal.text_muted))
        .child(
            text("Sync: Coming soon")
                .font(kit.ty.small)
                .color(pal.text_secondary),
        )
        .on_press(|state: &mut AppState| {
            state.open_sync_notice();
        });

    let left_segment = row()
        .w(260.0)
        .h_full()
        .center_y()
        .child(sync_btn)
        .child(el().grow(1.0));

    let zoom_label = format!("{}%", s.preferences.interface_scale);
    let zoom_controls = row()
        .gap(4.0)
        .center_y()
        .pr(10.0)
        .child(
            el().key("btn-zoom-out")
                .role("button")
                .label("Zoom out")
                .focusable(true)
                .focus_ring(2.0, 0.0, pal.accent)
                .px(5.0)
                .py(2.0)
                .radius(4.0)
                .hover(pal.bg_hover)
                .cursor(Cursor::Pointer)
                .child(svg_icon(&MINUS, 12.0, pal.text_secondary))
                .on_press(|state: &mut AppState| {
                    state.step_zoom(-10);
                }),
        )
        .child(
            text(zoom_label)
                .key("zoom-label")
                .font(kit.ty.small)
                .color(pal.text_secondary),
        )
        .child(
            el().key("btn-zoom-in")
                .role("button")
                .label("Zoom in")
                .focusable(true)
                .focus_ring(2.0, 0.0, pal.accent)
                .px(5.0)
                .py(2.0)
                .radius(4.0)
                .hover(pal.bg_hover)
                .cursor(Cursor::Pointer)
                .child(svg_icon(&PLUS, 12.0, pal.text_secondary))
                .on_press(|state: &mut AppState| {
                    state.step_zoom(10);
                }),
        );

    let mut center_row = row()
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .px(14.0)
        .gap(12.0)
        .center_y()
        .child(
            text(summary)
                .key("status-summary")
                .font(kit.ty.small)
                .color(pal.text_muted)
                .grow(1.0),
        );

    if let Some(notice) = &s.status_notice {
        center_row = center_row.child(
            text(notice.clone())
                .key("status-notice")
                .font(kit.ty.small)
                .color(pal.leaf),
        );
    }

    if s.active_note.is_some() && s.editor_mode == EditorMode::Source {
        center_row = center_row.child(
            el().key("btn-source-mode-badge")
                .role("button")
                .label("Source Mode — click to return to Live Preview")
                .focusable(true)
                .focus_ring(2.0, 0.0, pal.accent)
                .px(8.0)
                .py(2.0)
                .radius(5.0)
                .fill(pal.accent_subtle)
                .border(1.0, pal.accent)
                .hover(pal.bg_hover)
                .cursor(Cursor::Pointer)
                .child(text("Source").font(kit.ty.small).color(pal.accent))
                .on_press(|state: &mut AppState| {
                    state.set_editor_mode(EditorMode::LivePreview);
                }),
        );
    }

    center_row = center_row.child(zoom_controls);

    row()
        .key("status-bar")
        .w_full()
        .h(30.0)
        .center_y()
        .fill(pal.bg_sidebar)
        .child(left_segment)
        .child(el().w(1.0).h_full().fill(pal.border_subtle))
        .child(center_row)
}
