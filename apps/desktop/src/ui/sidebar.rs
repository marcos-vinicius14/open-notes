use std::path::PathBuf;

use rune::{col, el, row, text, Color, Cursor, El, FileDialogOptions, ScrollSpec, Tx};
use rune_kit::Kit;

use crate::state::{AppState, SettingsTab};
use crate::theme::CajueiroPalette;
use crate::ui::file_tree::file_tree;
use crate::ui::icons::{
    svg_icon, CHEVRON_DOWN, CHEVRON_RIGHT, FOLDER, FOLDER_PLUS, PLUS, SEARCH, SETTINGS,
};
use crate::ui::widgets::icon_button;

fn search_shortcut_hint() -> &'static str {
    if cfg!(target_os = "macos") {
        "⌘K"
    } else {
        "Ctrl+K"
    }
}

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
        .gap(7.0)
        .center_y()
        .radius(8.0)
        .fill(if s.vault_switcher_open {
            pal.bg_active
        } else {
            pal.bg_surface
        })
        .border(1.0, pal.border_strong)
        .hover(pal.bg_hover)
        .cursor(Cursor::Pointer)
        .child(svg_icon(&FOLDER, 15.0, pal.text_secondary))
        .child(text("Vault:").font(kit.ty.small).color(pal.text_secondary))
        .child(
            text(s.vault_name.clone())
                .key("active-vault-name")
                .font(kit.ty.ui_medium)
                .color(pal.text_primary)
                .grow(1.0),
        )
        .child(svg_icon(&CHEVRON_DOWN, 14.0, pal.text_muted))
        .on_press(|state: &mut AppState| {
            state.context_menu = None;
            state.theme_dropdown_open = false;
            state.vault_switcher_open = !state.vault_switcher_open;
        });

    let search_bar = row()
        .key("btn-search-notes")
        .role("button")
        .label("Search notes")
        .focusable(true)
        .focus_ring(2.0, 1.0, pal.accent)
        .w_full()
        .px(10.0)
        .py(7.0)
        .gap(8.0)
        .center_y()
        .radius(8.0)
        .fill(pal.bg_surface)
        .border(1.0, pal.border_subtle)
        .hover(pal.bg_hover)
        .cursor(Cursor::Pointer)
        .child(svg_icon(&SEARCH, 14.0, pal.text_muted))
        .child(
            text(format!("Search notes... ({})", search_shortcut_hint()))
                .font(kit.ty.small)
                .color(pal.text_muted)
                .grow(1.0),
        )
        .on_press(|state: &mut AppState, tx: &mut Tx| {
            state.open_quick_switcher(Some(tx));
        });

    let new_note_btn = row()
        .key("btn-new-note")
        .role("button")
        .label("New Note")
        .focusable(true)
        .focus_ring(2.0, 1.0, pal.accent)
        .w_full()
        .px(10.0)
        .py(8.0)
        .gap(8.0)
        .center_y()
        .radius(8.0)
        .fill(pal.bg_app)
        .border(1.0, pal.accent)
        .hover(pal.accent_subtle)
        .cursor(Cursor::Pointer)
        .child(svg_icon(&PLUS, 14.0, pal.accent))
        .child(
            text("New Note")
                .font(kit.ty.ui_medium)
                .color(pal.text_primary),
        )
        .on_press(|state: &mut AppState, tx: &mut Tx| {
            state.start_create_note(None, Some(tx));
        });

    let mut top = col().w_full().padding(12.0).gap(8.0).child(switcher_btn);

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
                    pal.accent_subtle
                } else {
                    Color::TRANSPARENT
                })
                .child(
                    text(if is_active { "*" } else { " " })
                        .font(kit.ty.small)
                        .color(pal.accent),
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
                        open_vault_dialog(tx);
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

    top = top.child(search_bar).child(new_note_btn);

    let tree_header = row()
        .w_full()
        .px(12.0)
        .py(8.0)
        .gap(4.0)
        .center_y()
        .child(
            row()
                .key("btn-toggle-vault-files")
                .role("button")
                .label("Toggle Vaults and Files")
                .focusable(true)
                .focus_ring(2.0, 0.0, pal.accent)
                .grow(1.0)
                .py(2.0)
                .radius(4.0)
                .center_y()
                .cursor(Cursor::Pointer)
                .child(
                    text("VAULTS & FILES")
                        .font(kit.ty.small)
                        .color(pal.text_muted)
                        .grow(1.0),
                )
                .child(svg_icon(
                    if s.vault_files_expanded {
                        &CHEVRON_DOWN
                    } else {
                        &CHEVRON_RIGHT
                    },
                    13.0,
                    pal.text_muted,
                ))
                .on_press(|state: &mut AppState| {
                    state.vault_files_expanded = !state.vault_files_expanded;
                }),
        )
        .child(icon_button(
            "btn-new-folder",
            &FOLDER_PLUS,
            "New Folder",
            pal,
            |state, tx| {
                state.vault_files_expanded = true;
                state.start_create_folder(None, Some(tx));
            },
        ));

    let footer = col()
        .key("sidebar-footer")
        .w_full()
        .padding(10.0)
        .gap(4.0)
        .child(
            row()
                .key("btn-open-vault")
                .role("button")
                .label("Open Vault")
                .focusable(true)
                .focus_ring(2.0, 1.0, pal.accent)
                .w_full()
                .px(10.0)
                .py(8.0)
                .gap(8.0)
                .center_y()
                .radius(8.0)
                .fill(pal.bg_app)
                .border(1.0, pal.border_strong)
                .hover(pal.bg_hover)
                .cursor(Cursor::Pointer)
                .child(svg_icon(&FOLDER, 15.0, pal.text_secondary))
                .child(
                    text("Open Vault")
                        .font(kit.ty.ui_medium)
                        .color(pal.text_primary),
                )
                .on_press(|state: &mut AppState, tx: &mut Tx| {
                    state.vault_switcher_open = false;
                    open_vault_dialog(tx);
                }),
        )
        .child(
            row()
                .key("btn-settings")
                .role("button")
                .label("Settings")
                .focusable(true)
                .focus_ring(2.0, 1.0, pal.accent)
                .w_full()
                .px(10.0)
                .py(8.0)
                .gap(8.0)
                .center_y()
                .radius(8.0)
                .fill(Color::TRANSPARENT)
                .hover(pal.bg_hover)
                .cursor(Cursor::Pointer)
                .child(svg_icon(&SETTINGS, 15.0, pal.text_secondary))
                .child(
                    text("Settings")
                        .font(kit.ty.ui_medium)
                        .color(pal.text_primary),
                )
                .on_press(|state: &mut AppState| {
                    state.open_settings(SettingsTab::Appearance);
                }),
        );

    let mut body = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default());
    if s.vault_files_expanded {
        body = body.child(file_tree(s, pal, kit));
    }

    col()
        .key("vault-sidebar")
        .label("Vault sidebar")
        .w(260.0)
        .h_full()
        .fill(pal.bg_sidebar)
        .child(top)
        .child(el().w_full().h(1.0).fill(pal.border_subtle))
        .child(tree_header)
        .child(body)
        .child(el().w_full().h(1.0).fill(pal.border_subtle))
        .child(footer)
}

fn open_vault_dialog(tx: &mut Tx) {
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
}
