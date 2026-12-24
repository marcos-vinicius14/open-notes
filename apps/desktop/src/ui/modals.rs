use open_notes_core::vault::EntryKind;
use rune::{col, el, row, text, text_input, Cursor, El, ScrollSpec, Tx};
use rune_kit::Kit;

use crate::state::{ActiveModal, AppState};
use crate::theme::CajueiroPalette;
use crate::ui::widgets::{button, danger_button, modal_overlay};

fn overlay_option_style(
    el: El,
    key: String,
    label: String,
    selected: bool,
    pal: &CajueiroPalette,
) -> El {
    el.key(key)
        .role("option")
        .label(label)
        .focusable(true)
        .focus_ring(2.0, 0.0, pal.accent)
        .w_full()
        .px(10.0)
        .py(7.0)
        .radius(6.0)
        .fill(if selected {
            pal.accent_subtle
        } else {
            pal.bg_app
        })
        .border(
            1.0,
            if selected {
                pal.accent
            } else {
                pal.border_subtle
            },
        )
        .hover(pal.bg_hover)
        .cursor(Cursor::Pointer)
}

pub fn render_active_modal(s: &AppState, pal: &CajueiroPalette, kit: &Kit) -> Option<El> {
    match &s.active_modal {
        ActiveModal::None => None,
        ActiveModal::MoveEntry {
            target_name,
            destinations,
            selected_index,
            error,
            ..
        } => {
            let mut list = col().gap(4.0).w_full();
            if destinations.is_empty() {
                list = list.child(
                    text("No other destination folders available.")
                        .font(kit.ty.small)
                        .color(pal.text_muted),
                );
            } else {
                for (idx, dest) in destinations.iter().enumerate() {
                    let selected = idx == *selected_index;
                    let key = match &dest.folder_path {
                        None => "move-dest-root".to_string(),
                        Some(p) => format!("move-dest-{p}"),
                    };
                    list = list.child(
                        row()
                            .key(key)
                            .role("radio")
                            .label(dest.label.clone())
                            .focusable(true)
                            .focus_ring(2.0, 0.0, pal.accent)
                            .w_full()
                            .px(10.0)
                            .py(7.0)
                            .gap(8.0)
                            .center_y()
                            .radius(6.0)
                            .fill(if selected {
                                pal.accent_subtle
                            } else {
                                pal.bg_app
                            })
                            .border(
                                1.0,
                                if selected {
                                    pal.accent
                                } else {
                                    pal.border_subtle
                                },
                            )
                            .hover(pal.bg_hover)
                            .cursor(Cursor::Pointer)
                            .child(
                                text(if selected { "(o)" } else { "( )" })
                                    .font(kit.ty.mono)
                                    .color(if selected { pal.accent } else { pal.text_muted }),
                            )
                            .child(
                                text(dest.label.clone())
                                    .font(kit.ty.small)
                                    .color(pal.text_primary),
                            )
                            .on_press(move |state: &mut AppState| {
                                if let ActiveModal::MoveEntry { selected_index, .. } =
                                    &mut state.active_modal
                                {
                                    *selected_index = idx;
                                }
                            }),
                    );
                }
            }

            let mut card = col()
                .gap(12.0)
                .w_full()
                .child(
                    text(format!("Move “{target_name}”"))
                        .font(kit.ty.body_medium)
                        .color(pal.text_primary),
                )
                .child(
                    col()
                        .max_h(260.0)
                        .w_full()
                        .scroll(ScrollSpec::default())
                        .child(list),
                );

            if let Some(err) = error {
                card = card.child(
                    text(err.clone())
                        .role("alert")
                        .font(kit.ty.small)
                        .color(pal.text_error),
                );
            }

            card = card.child(
                row()
                    .w_full()
                    .gap(8.0)
                    .child(el().grow(1.0))
                    .child(button(
                        "btn-move-cancel",
                        "Cancel",
                        pal,
                        kit,
                        false,
                        false,
                        |state, _| {
                            state.active_modal = ActiveModal::None;
                        },
                    ))
                    .child(button(
                        "btn-move-confirm",
                        "Move here",
                        pal,
                        kit,
                        true,
                        destinations.is_empty(),
                        |state, tx| {
                            state.confirm_move(Some(tx));
                        },
                    )),
            );

            Some(modal_overlay("modal-move-entry", pal, card))
        }
        ActiveModal::DeleteConfirm {
            target_name,
            kind,
            descendant_count,
            trash_unavailable,
            error,
            ..
        } => {
            let description = match kind {
                EntryKind::Note => {
                    format!("Move “{target_name}” to the OS Trash?")
                }
                EntryKind::Folder if *descendant_count == 0 => {
                    format!("Move empty folder “{target_name}” to the OS Trash?")
                }
                EntryKind::Folder => {
                    format!(
                        "Move folder “{target_name}” and its {descendant_count} item(s) to the OS Trash?"
                    )
                }
            };

            let mut card = col()
                .gap(12.0)
                .w_full()
                .child(
                    text(format!("Delete “{target_name}”?"))
                        .font(kit.ty.body_medium)
                        .color(pal.text_primary),
                )
                .child(
                    text(description)
                        .font(kit.ty.body)
                        .color(pal.text_secondary),
                );

            if let Some(err) = error {
                card = card.child(
                    el().w_full()
                        .padding(10.0)
                        .radius(6.0)
                        .fill(pal.bg_error)
                        .border(1.0, pal.text_error)
                        .child(
                            text(err.clone())
                                .key("delete-error")
                                .role("alert")
                                .font(kit.ty.small)
                                .color(pal.text_error),
                        ),
                );
            }

            let mut actions = row().w_full().gap(8.0).child(el().grow(1.0)).child(button(
                "btn-delete-cancel",
                "Cancel",
                pal,
                kit,
                false,
                false,
                |state, _| {
                    state.active_modal = ActiveModal::None;
                },
            ));

            if *trash_unavailable {
                actions = actions.child(danger_button(
                    "btn-delete-permanent",
                    "Delete permanently",
                    pal,
                    kit,
                    |state, tx| {
                        state.confirm_delete(true, Some(tx));
                    },
                ));
            } else {
                actions = actions.child(danger_button(
                    "btn-delete-trash",
                    "Move to Trash",
                    pal,
                    kit,
                    |state, tx| {
                        state.confirm_delete(false, Some(tx));
                    },
                ));
            }

            card = card.child(actions);
            Some(modal_overlay("modal-delete-confirm", pal, card))
        }
        ActiveModal::VaultSettings {
            attachments_input,
            error,
        } => {
            let mut card = col()
                .gap(12.0)
                .w_full()
                .child(
                    text("Vault Settings")
                        .font(kit.ty.body_medium)
                        .color(pal.text_primary),
                )
                .child(
                    text("Attachments folder")
                        .font(kit.ty.ui_medium)
                        .color(pal.text_primary),
                )
                .child(
                    text_input(attachments_input, kit.ty.mono)
                        .key("input-attachments-folder")
                        .label("Attachments folder")
                        .single_line()
                        .w_full()
                        .px(10.0)
                        .py(8.0)
                        .radius(6.0)
                        .fill(pal.bg_app)
                        .border(1.0, pal.border_strong)
                        .color(pal.text_primary)
                        .caret(pal.accent, kit.selection())
                        .on_edit_opt(|state: &mut AppState| match &mut state.active_modal {
                            ActiveModal::VaultSettings {
                                attachments_input, ..
                            } => Some(attachments_input.as_mut()),
                            _ => None,
                        })
                        .on_submit(|state: &mut AppState, _| {
                            state.save_vault_settings();
                        }),
                )
                .child(
                    text("Changes apply only to newly saved Attachments. This folder is hidden from the file tree.")
                        .font(kit.ty.small)
                        .color(pal.text_muted),
                );

            if let Some(err) = error {
                card = card.child(
                    text(err.clone())
                        .key("settings-error")
                        .role("alert")
                        .font(kit.ty.small)
                        .color(pal.text_error),
                );
            }

            card = card.child(
                row()
                    .w_full()
                    .gap(8.0)
                    .child(el().grow(1.0))
                    .child(button(
                        "btn-settings-cancel",
                        "Cancel",
                        pal,
                        kit,
                        false,
                        false,
                        |state, _| {
                            state.active_modal = ActiveModal::None;
                        },
                    ))
                    .child(button(
                        "btn-settings-save",
                        "Save",
                        pal,
                        kit,
                        true,
                        false,
                        |state, _| {
                            state.save_vault_settings();
                        },
                    )),
            );

            Some(modal_overlay("modal-vault-settings", pal, card))
        }
        ActiveModal::ShortcutsHelp => {
            let section = |title: &str, items: &[(&str, &str)]| -> El {
                let mut col_el = col().gap(6.0).w_full().child(
                    text(title.to_string())
                        .font(kit.ty.ui_medium)
                        .color(pal.text_secondary),
                );
                for (keys, desc) in items {
                    col_el = col_el.child(
                        row()
                            .w_full()
                            .gap(12.0)
                            .center_y()
                            .child(
                                el().min_w(110.0)
                                    .px(6.0)
                                    .py(2.0)
                                    .radius(4.0)
                                    .fill(pal.bg_code)
                                    .child(
                                        text((*keys).to_string())
                                            .font(kit.ty.mono)
                                            .color(pal.text_code),
                                    ),
                            )
                            .child(
                                text((*desc).to_string())
                                    .font(kit.ty.small)
                                    .color(pal.text_primary)
                                    .grow(1.0),
                            ),
                    );
                }
                col_el
            };

            let card = col()
                .gap(14.0)
                .w_full()
                .child(
                    text("Keyboard Shortcuts")
                        .font(kit.ty.body_medium)
                        .color(pal.text_primary),
                )
                .child(section(
                    "File Tree (Vim & Arrows)",
                    &[
                        ("j / Down", "Focus next entry"),
                        ("k / Up", "Focus previous entry"),
                        ("l / Right", "Expand folder or enter first child"),
                        ("h / Left", "Collapse folder or jump to parent"),
                        ("o / Enter / Space", "Open Note or toggle folder"),
                        ("a / A", "New Note / New Folder in target"),
                        ("r", "Rename focused entry"),
                        ("m", "Move focused entry"),
                        ("d", "Delete focused entry"),
                    ],
                ))
                .child(el().w_full().h(1.0).fill(pal.border_subtle))
                .child(section(
                    "Global & Editor",
                    &[
                        ("Ctrl/Cmd + K", "Open Quick Switcher"),
                        ("Ctrl/Cmd + P", "Open Command Palette"),
                        ("Ctrl/Cmd + N", "New Note at Vault root"),
                        ("Ctrl/Cmd + S", "Save active Note now"),
                        ("Ctrl/Cmd + E", "Toggle Source / Preview"),
                        ("Ctrl/Cmd + \\", "Toggle sidebar"),
                        ("Ctrl/Cmd + V", "Paste clipboard image Attachment"),
                        ("?", "Open Keyboard Shortcuts"),
                        ("Escape", "Close modal, menu, or inline input"),
                    ],
                ))
                .child(row().w_full().child(el().grow(1.0)).child(button(
                    "btn-shortcuts-close",
                    "Close",
                    pal,
                    kit,
                    true,
                    false,
                    |state, _| {
                        state.active_modal = ActiveModal::None;
                    },
                )));

            Some(modal_overlay("modal-shortcuts-help", pal, card))
        }
        ActiveModal::QuickSwitcher {
            query,
            results,
            selected_index,
        } => {
            let mut list = col().gap(4.0).w_full();
            if let Some(err) = &s.index_error {
                list = list.child(
                    text(err.clone())
                        .key("quick-switcher-error")
                        .role("alert")
                        .font(kit.ty.small)
                        .color(pal.text_error),
                );
            } else if results.is_empty() {
                list = list.child(
                    text("No matching notes found")
                        .key("quick-switcher-empty")
                        .font(kit.ty.small)
                        .color(pal.text_muted),
                );
            } else {
                for (idx, res) in results.iter().enumerate() {
                    let selected = idx == *selected_index;
                    let rel_path = res.relative_path.clone();
                    let mut item_col = col().gap(2.0).w_full().child(
                        row()
                            .w_full()
                            .gap(8.0)
                            .center_y()
                            .child(
                                text(res.title.clone())
                                    .font(kit.ty.ui_medium)
                                    .color(pal.text_primary),
                            )
                            .child(el().grow(1.0))
                            .child(
                                text(res.relative_path.clone())
                                    .font(kit.ty.mono)
                                    .color(pal.text_muted),
                            ),
                    );
                    if !res.snippet.is_empty() {
                        item_col = item_col.child(
                            text(res.snippet.clone())
                                .font(kit.ty.small)
                                .color(pal.text_secondary),
                        );
                    }
                    list = list.child(
                        overlay_option_style(
                            el().child(item_col),
                            format!("quick-switcher-row-{}", res.relative_path),
                            res.relative_path.clone(),
                            selected,
                            pal,
                        )
                        .on_press(
                            move |state: &mut AppState, tx: &mut Tx| {
                                state.open_quick_switcher_entry(&rel_path, Some(tx));
                            },
                        ),
                    );
                }
            }

            let card = col()
                .gap(12.0)
                .w_full()
                .child(
                    text("Quick Switcher")
                        .font(kit.ty.body_medium)
                        .color(pal.text_primary),
                )
                .child(
                    text_input(query, kit.ty.body)
                        .key("input-quick-switcher")
                        .label("Search notes")
                        .placeholder("Search notes by title, path, or content…", pal.text_muted)
                        .single_line()
                        .w_full()
                        .px(10.0)
                        .py(8.0)
                        .radius(6.0)
                        .fill(pal.bg_app)
                        .border(1.0, pal.border_strong)
                        .color(pal.text_primary)
                        .caret(pal.accent, kit.selection())
                        .on_edit_opt(|state: &mut AppState| match &mut state.active_modal {
                            ActiveModal::QuickSwitcher { query, .. } => Some(query.as_mut()),
                            _ => None,
                        })
                        .on_input_change(|state: &mut AppState, _| {
                            state.update_quick_switcher_query();
                        })
                        .on_submit(|state: &mut AppState, tx| {
                            state.confirm_quick_switcher(Some(tx));
                        }),
                )
                .child(
                    col()
                        .max_h(320.0)
                        .w_full()
                        .scroll(ScrollSpec::default())
                        .child(list),
                );

            Some(modal_overlay("modal-quick-switcher", pal, card))
        }
        ActiveModal::CommandPalette {
            query,
            selected_index,
        } => {
            let commands = s.filtered_palette_commands(&query.text);
            let mut list = col().gap(4.0).w_full();
            if commands.is_empty() {
                list = list.child(
                    text("No matching commands")
                        .key("palette-empty")
                        .font(kit.ty.small)
                        .color(pal.text_muted),
                );
            } else {
                for (idx, def) in commands.iter().enumerate() {
                    let selected = idx == *selected_index;
                    let command = def.command;
                    let mut inner = row().w_full().gap(8.0).center_y().child(
                        text(def.label)
                            .font(kit.ty.ui_medium)
                            .color(pal.text_primary)
                            .grow(1.0),
                    );
                    if let Some(hint) = def.shortcut_hint {
                        inner = inner.child(
                            el().px(6.0)
                                .py(2.0)
                                .radius(4.0)
                                .fill(pal.bg_code)
                                .child(text(hint).font(kit.ty.mono).color(pal.text_code)),
                        );
                    }
                    list = list.child(
                        overlay_option_style(
                            el().child(inner),
                            format!("palette-cmd-{}", def.id),
                            def.label.to_string(),
                            selected,
                            pal,
                        )
                        .on_press(
                            move |state: &mut AppState, tx: &mut Tx| {
                                state.execute_palette_command(command, tx);
                            },
                        ),
                    );
                }
            }

            let card = col()
                .gap(12.0)
                .w_full()
                .child(
                    text("Command Palette")
                        .font(kit.ty.body_medium)
                        .color(pal.text_primary),
                )
                .child(
                    text_input(query, kit.ty.body)
                        .key("input-command-palette")
                        .label("Type a command")
                        .placeholder("Type a command…", pal.text_muted)
                        .single_line()
                        .w_full()
                        .px(10.0)
                        .py(8.0)
                        .radius(6.0)
                        .fill(pal.bg_app)
                        .border(1.0, pal.border_strong)
                        .color(pal.text_primary)
                        .caret(pal.accent, kit.selection())
                        .on_edit_opt(|state: &mut AppState| match &mut state.active_modal {
                            ActiveModal::CommandPalette { query, .. } => Some(query.as_mut()),
                            _ => None,
                        })
                        .on_input_change(|state: &mut AppState, _| {
                            if let ActiveModal::CommandPalette { selected_index, .. } =
                                &mut state.active_modal
                            {
                                *selected_index = 0;
                            }
                        })
                        .on_submit(|state: &mut AppState, tx| {
                            state.confirm_command_palette(tx);
                        }),
                )
                .child(
                    col()
                        .max_h(320.0)
                        .w_full()
                        .scroll(ScrollSpec::default())
                        .child(list),
                );

            Some(modal_overlay("modal-command-palette", pal, card))
        }
    }
}
