use rune::{col, el, row, text, text_input, Color, Cursor, El, FileDialogOptions, ScrollSpec};
use rune_kit::{Kit, Markdown};

use crate::state::{AppState, EditorMode, SaveStatus};
use crate::theme::CajueiroPalette;
use crate::ui::widgets::{button, error_banner, icon_button, open_notes_mark};

pub fn editor_pane(s: &AppState, pal: &CajueiroPalette, kit: &Kit) -> El {
    let mut pane = col()
        .key("main-pane")
        .grow(1.0)
        .h_full()
        .fill(pal.bg_app)
        .child(editor_header(s, pal, kit))
        .child(el().w_full().h(1.0).fill(pal.border_subtle));

    if let Some(banner) = error_banner(s, pal, kit) {
        pane = pane.child(banner);
    }

    let body = match &s.active_note {
        None => empty_editor_state(s, pal, kit),
        Some(_) => match s.editor_mode {
            EditorMode::Source => source_editor(s, pal, kit),
            EditorMode::Preview => preview_editor(s, pal, kit),
        },
    };

    pane.child(body)
}

fn editor_header(s: &AppState, pal: &CajueiroPalette, kit: &Kit) -> El {
    let breadcrumb = match &s.active_note {
        Some(note) => {
            let parts: Vec<&str> = note.relative_path.split('/').collect();
            let mut formatted = Vec::with_capacity(parts.len());
            for (idx, part) in parts.iter().enumerate() {
                if idx + 1 == parts.len() {
                    formatted.push(part.strip_suffix(".md").unwrap_or(part));
                } else {
                    formatted.push(part);
                }
            }
            formatted.join(" / ")
        }
        None => s.vault_name.clone(),
    };

    let mut header = row()
        .key("editor-header")
        .w_full()
        .h(44.0)
        .px(12.0)
        .gap(8.0)
        .center_y()
        .fill(pal.bg_app)
        .child(icon_button(
            "btn-toggle-sidebar",
            if s.sidebar_open { "<|" } else { "|>" },
            if s.sidebar_open {
                "Collapse sidebar"
            } else {
                "Expand sidebar"
            },
            pal,
            kit,
            |state, _| {
                state.sidebar_open = !state.sidebar_open;
            },
        ))
        .child(
            text(breadcrumb)
                .key("editor-breadcrumb")
                .font(kit.ty.ui_medium)
                .color(pal.text_primary)
                .grow(1.0),
        );

    if s.active_note.is_some() {
        let status_color = match s.save_status {
            SaveStatus::Saved => pal.leaf,
            SaveStatus::Unsaved | SaveStatus::Saving => pal.sun,
            SaveStatus::Error => pal.text_error,
        };

        header = header
            .child(
                row()
                    .key("save-status")
                    .gap(5.0)
                    .center_y()
                    .px(6.0)
                    .child(el().w(7.0).h(7.0).radius(4.0).fill(status_color))
                    .child(
                        text(s.save_status.label())
                            .font(kit.ty.small)
                            .color(pal.text_secondary),
                    ),
            )
            .child(button(
                "btn-attach",
                "Attach file",
                pal,
                kit,
                false,
                false,
                |_, tx| {
                    let options = FileDialogOptions {
                        title: "Attach file".into(),
                        ..Default::default()
                    };
                    tx.open_files(options, |state: &mut AppState, result, tx| match result {
                        Ok(Some(files)) => {
                            state.attach_paths(&files, Some(tx));
                        }
                        Ok(None) => {}
                        Err(e) => state.set_error(e.to_string(), false),
                    });
                },
            ))
            .child(mode_toggle(s.editor_mode, pal, kit));
    }

    header
}

fn mode_toggle(mode: EditorMode, pal: &CajueiroPalette, kit: &Kit) -> El {
    let source_active = mode == EditorMode::Source;
    let preview_active = mode == EditorMode::Preview;

    row()
        .key("editor-mode-toggle")
        .padding(2.0)
        .gap(2.0)
        .radius(6.0)
        .fill(pal.bg_sidebar)
        .border(1.0, pal.border_subtle)
        .child(
            el().key("btn-mode-source")
                .role("button")
                .label("Source")
                .focusable(true)
                .focus_ring(2.0, 0.0, pal.accent)
                .px(10.0)
                .py(4.0)
                .radius(4.0)
                .fill(if source_active {
                    pal.bg_surface
                } else {
                    Color::TRANSPARENT
                })
                .hover(if source_active {
                    pal.bg_surface
                } else {
                    pal.bg_hover
                })
                .cursor(Cursor::Pointer)
                .child(text("Source").font(kit.ty.small).color(if source_active {
                    pal.text_primary
                } else {
                    pal.text_muted
                }))
                .on_press(|state: &mut AppState| {
                    state.set_editor_mode(EditorMode::Source);
                }),
        )
        .child(
            el().key("btn-mode-preview")
                .role("button")
                .label("Preview")
                .focusable(true)
                .focus_ring(2.0, 0.0, pal.accent)
                .px(10.0)
                .py(4.0)
                .radius(4.0)
                .fill(if preview_active {
                    pal.bg_surface
                } else {
                    Color::TRANSPARENT
                })
                .hover(if preview_active {
                    pal.bg_surface
                } else {
                    pal.bg_hover
                })
                .cursor(Cursor::Pointer)
                .child(text("Preview").font(kit.ty.small).color(if preview_active {
                    pal.text_primary
                } else {
                    pal.text_muted
                }))
                .on_press(|state: &mut AppState| {
                    state.set_editor_mode(EditorMode::Preview);
                }),
        )
}

fn empty_editor_state(s: &AppState, pal: &CajueiroPalette, kit: &Kit) -> El {
    col()
        .key("empty-editor")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .center()
        .padding(32.0)
        .gap(12.0)
        .child(open_notes_mark(pal, kit, 40.0))
        .child(
            text(s.vault_name.clone())
                .font(kit.ty.body_medium)
                .color(pal.text_primary),
        )
        .child(
            text("Select a Note from the sidebar or create a new one to start writing.")
                .font(kit.ty.body)
                .color(pal.text_secondary),
        )
        .child(button(
            "btn-empty-new-note",
            "New Note",
            pal,
            kit,
            true,
            false,
            |state, tx| {
                state.start_create_note(None, Some(tx));
            },
        ))
}

fn source_editor(s: &AppState, pal: &CajueiroPalette, kit: &Kit) -> El {
    col()
        .key("editor-source-scroll")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .padding(24.0)
        .child(
            text_input(&s.editor, kit.ty.mono)
                .key("note-editor")
                .label("Note editor")
                .return_inserts_newline(true)
                .w_full()
                .min_h(420.0)
                .padding(16.0)
                .radius(8.0)
                .fill(pal.bg_surface)
                .border(1.0, pal.border_subtle)
                .color(pal.text_primary)
                .caret(pal.accent, kit.selection())
                .on_edit(|state: &mut AppState| &mut state.editor)
                .on_input_change(|state: &mut AppState, tx| {
                    state.on_editor_changed(tx);
                })
                .on_paste_content(|state: &mut AppState, content, tx| {
                    if content.image().is_some() {
                        state.attach_clipboard_image(content, Some(tx));
                    }
                }),
        )
}

fn preview_editor(s: &AppState, _pal: &CajueiroPalette, kit: &Kit) -> El {
    let images = s.loaded_images.clone();
    col()
        .key("editor-preview-scroll")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .padding(28.0)
        .child(
            Markdown::new(s.editor.text.clone())
                .key("note-preview")
                .images(move |src| images.get(src).cloned())
                .on_task(|state: &mut AppState, _block_key, offset, checked| {
                    state.toggle_task_at(offset, checked);
                })
                .build(kit),
        )
}
