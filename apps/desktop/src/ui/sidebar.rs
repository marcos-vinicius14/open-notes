use std::path::PathBuf;

use rune::{col, el, row, text, Color, Cursor, El, FileDialogOptions, ScrollSpec, Tx};
use rune_kit::Kit;

use crate::state::AppState;
use crate::theme::CajueiroPalette;
use crate::ui::file_tree::file_tree;
use crate::ui::widgets::{icon_button, open_notes_mark};

pub fn sidebar(s: &AppState, pal: &CajueiroPalette, kit: &Kit) -> El {
    let switcher_btn = row()
        .key("btn-vault-switcher")
        .role("button")
        .label(format!("Switch Vault: {}", s.vault_name))
        .focusable(true)
        .focus_ring(2.0, 1.0, pal.accent)
        .w_full()
        .px(10.0)
        .py(8.0)
        .gap(8.0)
        .center_y()
        .radius(6.0)
        .fill(if s.vault_switcher_open {
            pal.bg_active
        } else {
            Color::TRANSPARENT
        })
        .hover(pal.bg_hover)
        .cursor(Cursor::Pointer)
        .child(open_notes_mark(pal, kit, 22.0))
        .child(
            text(s.vault_name.clone())
                .key("active-vault-name")
                .font(kit.ty.ui_medium)
                .color(pal.text_primary)
                .grow(1.0),
        )
        .child(text("v").font(kit.ty.small).color(pal.text_muted))
        .on_press(|state: &mut AppState| {
            state.context_menu = None;
            state.vault_switcher_open = !state.vault_switcher_open;
        });

    let mut top = col().w_full().padding(10.0).gap(6.0).child(switcher_btn);

    if s.vault_switcher_open {
        let mut menu = col()
            .key("vault-switcher-menu")
            .role("menu")
            .w_full()
            .padding(6.0)
            .gap(2.0)
            .radius(8.0)
            .fill(pal.bg_surface)
            .border(1.0, pal.border_strong);

        for (idx, entry) in s.recent_vaults.iter().enumerate() {
            let is_active = entry.path == s.vault_path;
            let exists = entry.exists;
            let path_for_open = PathBuf::from(&entry.path);

            let mut item = row()
                .key(format!("switcher-recent-{idx}"))
                .role("menuitem")
                .label(entry.name.clone())
                .w_full()
                .px(8.0)
                .py(6.0)
                .gap(6.0)
                .center_y()
                .radius(5.0)
                .fill(if is_active {
                    pal.bg_active
                } else {
                    Color::TRANSPARENT
                })
                .child(
                    text(if is_active { "*" } else { " " })
                        .font(kit.ty.small)
                        .color(pal.leaf),
                )
                .child(
                    text(entry.name.clone())
                        .font(kit.ty.small)
                        .color(if exists {
                            pal.text_primary
                        } else {
                            pal.text_muted
                        })
                        .grow(1.0),
                );

            if !exists {
                item = item
                    .disabled(true)
                    .child(text("Missing").font(kit.ty.small).color(pal.text_error));
            } else {
                item = item
                    .focusable(true)
                    .focus_ring(2.0, 1.0, pal.accent)
                    .hover(pal.bg_hover)
                    .cursor(Cursor::Pointer)
                    .on_press(move |state: &mut AppState, tx: &mut Tx| {
                        state.open_vault(&path_for_open, Some(tx));
                    });
            }
            menu = menu.child(item);
        }

        menu = menu
            .child(el().w_full().h(1.0).fill(pal.border_subtle))
            .child(
                row()
                    .key("switcher-open-vault")
                    .role("menuitem")
                    .label("Open Vault…")
                    .focusable(true)
                    .focus_ring(2.0, 1.0, pal.accent)
                    .w_full()
                    .px(8.0)
                    .py(6.0)
                    .radius(5.0)
                    .hover(pal.bg_hover)
                    .cursor(Cursor::Pointer)
                    .child(
                        text("Open Vault…")
                            .font(kit.ty.small)
                            .color(pal.text_primary),
                    )
                    .on_press(|state: &mut AppState, tx: &mut Tx| {
                        state.vault_switcher_open = false;
                        let options = FileDialogOptions {
                            title: "Open Vault".into(),
                            ..Default::default()
                        };
                        tx.open_folder(options, |s: &mut AppState, result, tx| match result {
                            Ok(Some(folder)) => {
                                s.open_vault(&folder, Some(tx));
                            }
                            Ok(None) => {}
                            Err(e) => s.set_error(e.to_string(), false),
                        });
                    }),
            )
            .child(
                row()
                    .key("switcher-create-vault")
                    .role("menuitem")
                    .label("Create Vault…")
                    .focusable(true)
                    .focus_ring(2.0, 1.0, pal.accent)
                    .w_full()
                    .px(8.0)
                    .py(6.0)
                    .radius(5.0)
                    .hover(pal.bg_hover)
                    .cursor(Cursor::Pointer)
                    .child(
                        text("Create Vault…")
                            .font(kit.ty.small)
                            .color(pal.text_primary),
                    )
                    .on_press(|state: &mut AppState, tx: &mut Tx| {
                        state.vault_switcher_open = false;
                        let options = FileDialogOptions {
                            title: "Create Vault".into(),
                            ..Default::default()
                        };
                        tx.open_folder(options, |s: &mut AppState, result, tx| match result {
                            Ok(Some(folder)) => {
                                s.create_vault(&folder, Some(tx));
                            }
                            Ok(None) => {}
                            Err(e) => s.set_error(e.to_string(), false),
                        });
                    }),
            );

        top = top.child(menu);
    }

    let tree_header = row()
        .w_full()
        .px(12.0)
        .py(4.0)
        .gap(4.0)
        .center_y()
        .child(
            text("NOTES")
                .font(kit.ty.small)
                .color(pal.text_muted)
                .grow(1.0),
        )
        .child(icon_button(
            "btn-new-note",
            "+",
            "New Note",
            pal,
            kit,
            |state, tx| {
                state.start_create_note(None, Some(tx));
            },
        ))
        .child(icon_button(
            "btn-new-folder",
            "[]+",
            "New Folder",
            pal,
            kit,
            |state, tx| {
                state.start_create_folder(None, Some(tx));
            },
        ));

    let theme_label = format!("Theme: {}", s.theme_preference().label());
    let footer = row()
        .key("sidebar-footer")
        .w_full()
        .px(10.0)
        .py(8.0)
        .gap(6.0)
        .center_y()
        .child(
            el().key("btn-theme")
                .role("button")
                .label(theme_label.clone())
                .focusable(true)
                .focus_ring(2.0, 1.0, pal.accent)
                .px(8.0)
                .py(5.0)
                .radius(5.0)
                .hover(pal.bg_hover)
                .cursor(Cursor::Pointer)
                .grow(1.0)
                .child(
                    text(theme_label)
                        .font(kit.ty.small)
                        .color(pal.text_secondary),
                )
                .on_press(|state: &mut AppState, tx: &mut Tx| {
                    state.cycle_theme(tx);
                }),
        )
        .child(icon_button(
            "btn-vault-settings",
            "S",
            "Vault Settings",
            pal,
            kit,
            |state, _| {
                state.open_vault_settings();
            },
        ))
        .child(icon_button(
            "btn-shortcuts-help",
            "?",
            "Keyboard Shortcuts",
            pal,
            kit,
            |state, _| {
                state.open_shortcuts_help();
            },
        ));

    col()
        .key("vault-sidebar")
        .label("Vault sidebar")
        .w(256.0)
        .h_full()
        .fill(pal.bg_sidebar)
        .child(top)
        .child(el().w_full().h(1.0).fill(pal.border_subtle))
        .child(tree_header)
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(file_tree(s, pal, kit)),
        )
        .child(el().w_full().h(1.0).fill(pal.border_subtle))
        .child(footer)
}
