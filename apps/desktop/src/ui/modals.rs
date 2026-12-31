use open_notes_core::index::TagTreeNode;
use open_notes_core::vault::EntryKind;
use rune::{col, el, row, text, text_input, Color, Cursor, El, Icon, ScrollSpec, Tx};
use rune_kit::Kit;

use crate::config::{AppFontFamily, ThemeId, FONT_SIZE_PRESETS, INTERFACE_SCALE_PRESETS};
use crate::shortcuts::{FILE_TREE_SHORTCUTS, GLOBAL_SHORTCUTS};
use crate::state::{ActiveModal, AppState, SettingsDropdown, SettingsTab};
use crate::theme::{c, CajueiroPalette, ThemeMeta, ALL_ACCENTS, ALL_THEMES};
use crate::ui::icons::{
    svg_icon, CHECK, CHEVRON_DOWN, CLOSE, CLOUD, CODE, FOLDER, INFO, KEYBOARD, PALETTE, PUZZLE,
    SETTINGS,
};
use crate::ui::widgets::{
    button, danger_button, icon_button, modal_overlay, toggle_switch, wide_modal_overlay,
};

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

pub fn render_active_modal(
    s: &AppState,
    resolved_theme_id: ThemeId,
    pal: &CajueiroPalette,
    kit: &Kit,
) -> Option<El> {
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
        ActiveModal::Settings {
            tab,
            attachments_input,
            error,
        } => Some(render_settings_modal(
            s,
            *tab,
            attachments_input,
            error.as_deref(),
            resolved_theme_id,
            pal,
            kit,
        )),
        ActiveModal::SyncComingSoon => {
            let card = col()
                .gap(14.0)
                .w_full()
                .child(
                    row()
                        .gap(10.0)
                        .center_y()
                        .child(
                            el().w(34.0)
                                .h(34.0)
                                .radius(8.0)
                                .fill(pal.accent_subtle)
                                .center()
                                .child(svg_icon(&CLOUD, 18.0, pal.accent)),
                        )
                        .child(
                            text("Sync — Under construction")
                                .font(kit.ty.body_medium)
                                .color(pal.text_primary),
                        ),
                )
                .child(
                    text("Two-way cross-device Vault Sync with conflict resolution is not available yet. Your Notes remain stored locally on disk inside your Vault.")
                        .font(kit.ty.body)
                        .color(pal.text_secondary),
                )
                .child(
                    row()
                        .w_full()
                        .child(el().grow(1.0))
                        .child(button(
                            "btn-sync-modal-close",
                            "Close",
                            pal,
                            kit,
                            true,
                            false,
                            |state, _| {
                                state.active_modal = ActiveModal::None;
                            },
                        )),
                );

            Some(modal_overlay("modal-sync-coming-soon", pal, card))
        }
        ActiveModal::ShortcutsHelp => {
            let card = col()
                .gap(14.0)
                .w_full()
                .child(
                    text("Keyboard Shortcuts")
                        .font(kit.ty.body_medium)
                        .color(pal.text_primary),
                )
                .child(shortcut_section(
                    "File Tree (Vim & Arrows)",
                    FILE_TREE_SHORTCUTS,
                    pal,
                    kit,
                ))
                .child(el().w_full().h(1.0).fill(pal.border_subtle))
                .child(shortcut_section(
                    "Global & Editor",
                    GLOBAL_SHORTCUTS,
                    pal,
                    kit,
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

            let mut card = col()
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
                        .placeholder(
                            "Search notes by title, path, content, or #tag…",
                            pal.text_muted,
                        )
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
                );

            let flat_tags = collect_flat_tags(&s.vault_tags, 16);
            if !flat_tags.is_empty() {
                let mut chips = row().key("qs-tag-filters").gap(6.0).flex_wrap().w_full();
                for (full_tag, count) in flat_tags {
                    let active = query_has_tag(&query.text, &full_tag);
                    let tag_for_click = full_tag.clone();
                    chips = chips.child(
                        el().key(format!("qs-tag-chip-{full_tag}"))
                            .role("button")
                            .label(format!("Filter by #{full_tag}"))
                            .focusable(true)
                            .focus_ring(2.0, 0.0, pal.accent)
                            .px(8.0)
                            .py(3.0)
                            .radius(12.0)
                            .fill(if active {
                                pal.accent_subtle
                            } else {
                                pal.bg_code
                            })
                            .border(
                                1.0,
                                if active {
                                    pal.accent
                                } else {
                                    pal.border_subtle
                                },
                            )
                            .hover(if active {
                                pal.accent_subtle
                            } else {
                                pal.bg_hover
                            })
                            .cursor(Cursor::Pointer)
                            .child(
                                text(format!("#{full_tag} ({count})"))
                                    .font(kit.ty.small)
                                    .color(if active {
                                        pal.accent
                                    } else {
                                        pal.text_secondary
                                    }),
                            )
                            .on_press(move |state: &mut AppState, tx: &mut Tx| {
                                state.toggle_quick_switcher_tag(&tag_for_click, Some(tx));
                            }),
                    );
                }
                card = card.child(chips);
            }

            card = card.child(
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

fn shortcut_section(title: &str, items: &[(&str, &str)], pal: &CajueiroPalette, kit: &Kit) -> El {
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
                    el().min_w(130.0)
                        .px(7.0)
                        .py(3.0)
                        .radius(5.0)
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
}

fn tab_icon(tab: SettingsTab) -> &'static Icon {
    match tab {
        SettingsTab::General => &SETTINGS,
        SettingsTab::Appearance => &PALETTE,
        SettingsTab::Editor => &CODE,
        SettingsTab::VaultsAndSync => &FOLDER,
        SettingsTab::MarkdownAndKeybindings => &KEYBOARD,
        SettingsTab::PluginsAndCore => &PUZZLE,
        SettingsTab::About => &INFO,
    }
}

#[allow(clippy::too_many_arguments)]
fn render_settings_modal(
    s: &AppState,
    active_tab: SettingsTab,
    attachments_input: &rune::TextEdit,
    error: Option<&str>,
    resolved_theme_id: ThemeId,
    pal: &CajueiroPalette,
    kit: &Kit,
) -> El {
    let header = row()
        .w_full()
        .px(20.0)
        .py(14.0)
        .center_y()
        .fill(pal.bg_surface)
        .child(
            text("Settings")
                .key("settings-header-title")
                .font(kit.ty.body_medium)
                .color(pal.text_primary)
                .grow(1.0),
        )
        .child(icon_button(
            "btn-settings-close",
            &CLOSE,
            "Close Settings",
            pal,
            |state, _| {
                state.active_modal = ActiveModal::None;
                state.settings_dropdown_open = None;
            },
        ));

    let mut nav = col()
        .w(218.0)
        .h_full()
        .padding(12.0)
        .gap(4.0)
        .fill(pal.bg_sidebar);

    for tab in SettingsTab::ALL {
        let is_active = *tab == active_tab;
        let tab_copy = *tab;
        let btn = row()
            .key(format!("settings-tab-{}", tab.key_slug()))
            .role("tab")
            .label(tab.label())
            .focusable(true)
            .focus_ring(2.0, 0.0, pal.accent)
            .w_full()
            .px(10.0)
            .py(8.0)
            .gap(8.0)
            .center_y()
            .radius(7.0)
            .fill(if is_active {
                pal.accent_subtle
            } else {
                Color::TRANSPARENT
            })
            .hover(if is_active {
                pal.accent_subtle
            } else {
                pal.bg_hover
            })
            .cursor(Cursor::Pointer)
            .child(svg_icon(
                tab_icon(*tab),
                15.0,
                if is_active {
                    pal.accent
                } else {
                    pal.text_secondary
                },
            ))
            .child(
                text(tab.label())
                    .font(if is_active {
                        kit.ty.ui_medium
                    } else {
                        kit.ty.small
                    })
                    .color(if is_active {
                        pal.accent
                    } else {
                        pal.text_primary
                    }),
            )
            .on_press(move |state: &mut AppState| {
                state.settings_dropdown_open = None;
                if let ActiveModal::Settings { tab, .. } = &mut state.active_modal {
                    *tab = tab_copy;
                }
            });
        nav = nav.child(btn);
    }

    let content = el()
        .key(format!("settings-panel-{}", active_tab.key_slug()))
        .w_full()
        .child(match active_tab {
            SettingsTab::General => settings_general_panel(s, pal, kit),
            SettingsTab::Appearance => settings_appearance_panel(s, resolved_theme_id, pal, kit),
            SettingsTab::Editor => settings_editor_panel(pal, kit),
            SettingsTab::VaultsAndSync => {
                settings_vaults_panel(s, attachments_input, error, pal, kit)
            }
            SettingsTab::MarkdownAndKeybindings => settings_keybindings_panel(pal, kit),
            SettingsTab::PluginsAndCore => settings_plugins_panel(pal, kit),
            SettingsTab::About => settings_about_panel(pal, kit),
        });

    let version_footer = format!("open-notes v{} · Local Vault", env!("CARGO_PKG_VERSION"));
    let footer = row()
        .w_full()
        .px(20.0)
        .py(12.0)
        .gap(10.0)
        .center_y()
        .fill(pal.bg_sidebar)
        .child(
            text(version_footer)
                .font(kit.ty.small)
                .color(pal.text_muted)
                .grow(1.0),
        )
        .child(button(
            "btn-settings-reset",
            "Reset to Defaults",
            pal,
            kit,
            false,
            false,
            |state, tx| {
                state.reset_appearance_defaults(Some(tx));
            },
        ))
        .child(button(
            "btn-settings-done",
            "Done",
            pal,
            kit,
            true,
            false,
            |state, _| {
                state.active_modal = ActiveModal::None;
                state.settings_dropdown_open = None;
            },
        ));

    let mut shell = col()
        .w_full()
        .h_full()
        .child(header)
        .child(el().w_full().h(1.0).fill(pal.border_subtle))
        .child(
            row()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .child(nav)
                .child(el().w(1.0).h_full().fill(pal.border_subtle))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .h_full()
                        .min_h(0.0)
                        .scroll(ScrollSpec::default())
                        .padding(22.0)
                        .fill(pal.bg_surface)
                        .child(content),
                ),
        )
        .child(el().w_full().h(1.0).fill(pal.border_subtle))
        .child(footer);

    if s.settings_dropdown_open.is_some() {
        shell = shell.on_press(|state: &mut AppState| {
            state.settings_dropdown_open = None;
        });
    }

    wide_modal_overlay("modal-settings", pal, shell)
}

fn settings_appearance_panel(
    s: &AppState,
    resolved_theme_id: ThemeId,
    pal: &CajueiroPalette,
    kit: &Kit,
) -> El {
    // 3x2 grid of theme cards
    let mut grid = col().w_full().gap(10.0);
    for pair in ALL_THEMES.chunks(3) {
        let mut r = row().w_full().gap(10.0);
        for meta in pair {
            let active = meta.id == resolved_theme_id;
            r = r.child(theme_card(meta, active, pal, kit));
        }
        grid = grid.child(r);
    }

    // Accent color chips
    let mut accents = row().w_full().gap(8.0).flex_wrap();
    for meta in ALL_ACCENTS {
        let active = meta.id == s.preferences.accent_color;
        let id = meta.id;
        accents = accents.child(
            row()
                .key(format!("accent-chip-{}", id.key_slug()))
                .role("button")
                .label(meta.label)
                .focusable(true)
                .focus_ring(2.0, 0.0, pal.accent)
                .px(10.0)
                .py(6.0)
                .gap(7.0)
                .center_y()
                .radius(16.0)
                .fill(if active {
                    pal.accent_subtle
                } else {
                    pal.bg_app
                })
                .border(
                    1.0,
                    if active {
                        pal.accent
                    } else {
                        pal.border_strong
                    },
                )
                .hover(pal.bg_hover)
                .cursor(Cursor::Pointer)
                .child(
                    el().w(10.0)
                        .h(10.0)
                        .radius(5.0)
                        .fill(c(meta.swatch))
                        .border(1.0, pal.border_strong),
                )
                .child(text(meta.label).font(kit.ty.small).color(pal.text_primary))
                .on_press(move |state: &mut AppState| {
                    state.set_accent_color(id);
                }),
        );
    }

    // Typography & Sizing dropdowns
    let font_family_dd = settings_dropdown(
        "dropdown-font-family",
        "Font Family",
        s.preferences.font_family.label(),
        SettingsDropdown::FontFamily,
        s.settings_dropdown_open == Some(SettingsDropdown::FontFamily),
        pal,
        kit,
        vec![
            (
                "opt-font-inter".to_string(),
                AppFontFamily::Inter.label().to_string(),
                s.preferences.font_family == AppFontFamily::Inter,
                Box::new(|state: &mut AppState| state.set_font_family(AppFontFamily::Inter)),
            ),
            (
                "opt-font-mono".to_string(),
                AppFontFamily::SystemMono.label().to_string(),
                s.preferences.font_family == AppFontFamily::SystemMono,
                Box::new(|state: &mut AppState| state.set_font_family(AppFontFamily::SystemMono)),
            ),
        ],
    );

    let font_size_label = if s.preferences.font_size == 14 {
        "14px (Default)".to_string()
    } else {
        format!("{}px", s.preferences.font_size)
    };
    let font_size_opts = FONT_SIZE_PRESETS
        .iter()
        .map(|&sz| {
            let label = if sz == 14 {
                "14px (Default)".to_string()
            } else {
                format!("{sz}px")
            };
            (
                format!("opt-font-size-{sz}"),
                label,
                s.preferences.font_size == sz,
                Box::new(move |state: &mut AppState| state.set_font_size(sz))
                    as Box<dyn Fn(&mut AppState) + 'static>,
            )
        })
        .collect();
    let font_size_dd = settings_dropdown(
        "dropdown-font-size",
        "Font Size",
        &font_size_label,
        SettingsDropdown::FontSize,
        s.settings_dropdown_open == Some(SettingsDropdown::FontSize),
        pal,
        kit,
        font_size_opts,
    );

    let scale_label = match s.preferences.interface_scale {
        90 => "Compact (90%)".to_string(),
        100 => "Normal (100%)".to_string(),
        115 => "Spacious (115%)".to_string(),
        other => format!("Custom ({other}%)"),
    };
    let scale_opts = INTERFACE_SCALE_PRESETS
        .iter()
        .map(|&sc| {
            let label = match sc {
                90 => "Compact (90%)".to_string(),
                100 => "Normal (100%)".to_string(),
                _ => "Spacious (115%)".to_string(),
            };
            (
                format!("opt-scale-{sc}"),
                label,
                s.preferences.interface_scale == sc,
                Box::new(move |state: &mut AppState| state.set_interface_scale(sc))
                    as Box<dyn Fn(&mut AppState) + 'static>,
            )
        })
        .collect();
    let scale_dd = settings_dropdown(
        "dropdown-interface-scale",
        "Interface Scale",
        &scale_label,
        SettingsDropdown::InterfaceScale,
        s.settings_dropdown_open == Some(SettingsDropdown::InterfaceScale),
        pal,
        kit,
        scale_opts,
    );

    let prefs_row = row()
        .w_full()
        .gap(20.0)
        .center_y()
        .child(
            row()
                .grow(1.0)
                .gap(10.0)
                .center_y()
                .child(
                    text("Display file breadcrumbs at top")
                        .font(kit.ty.small)
                        .color(pal.text_primary)
                        .grow(1.0),
                )
                .child(toggle_switch(
                    "toggle-breadcrumbs",
                    "Display file breadcrumbs at top",
                    s.preferences.show_breadcrumbs,
                    pal,
                    |state, _| {
                        state.set_show_breadcrumbs(!state.preferences.show_breadcrumbs);
                    },
                )),
        )
        .child(
            row()
                .grow(1.0)
                .gap(10.0)
                .center_y()
                .child(
                    text("Sync theme with system OS appearance")
                        .font(kit.ty.small)
                        .color(pal.text_primary)
                        .grow(1.0),
                )
                .child(toggle_switch(
                    "toggle-sync-os",
                    "Sync theme with system OS appearance",
                    s.preferences.sync_theme_with_os,
                    pal,
                    |state, tx| {
                        state.set_sync_theme_with_os(
                            !state.preferences.sync_theme_with_os,
                            Some(tx),
                        );
                    },
                )),
        );

    col()
        .w_full()
        .gap(16.0)
        .child(
            col()
                .gap(3.0)
                .child(
                    text("Appearance & Themes")
                        .font(kit.ty.body_medium)
                        .color(pal.text_primary),
                )
                .child(
                    text("Customize the interface, typography, and visual theme of open-notes.")
                        .font(kit.ty.small)
                        .color(pal.text_muted),
                ),
        )
        .child(
            col()
                .gap(8.0)
                .child(
                    text("Active Theme")
                        .font(kit.ty.ui_medium)
                        .color(pal.text_primary),
                )
                .child(grid),
        )
        .child(
            col()
                .gap(8.0)
                .child(
                    text("Accent Color")
                        .font(kit.ty.ui_medium)
                        .color(pal.text_primary),
                )
                .child(accents),
        )
        .child(
            col()
                .gap(8.0)
                .child(
                    text("Typography & Sizing")
                        .font(kit.ty.ui_medium)
                        .color(pal.text_primary),
                )
                .child(
                    row()
                        .w_full()
                        .gap(10.0)
                        .child(font_family_dd)
                        .child(font_size_dd)
                        .child(scale_dd),
                ),
        )
        .child(
            col()
                .gap(8.0)
                .child(
                    text("Editor UI Preferences")
                        .font(kit.ty.ui_medium)
                        .color(pal.text_primary),
                )
                .child(prefs_row),
        )
}

fn theme_card(meta: &ThemeMeta, active: bool, pal: &CajueiroPalette, kit: &Kit) -> El {
    let id = meta.id;
    let preview_pal = CajueiroPalette::for_theme(id);
    let mini_window = col()
        .w(46.0)
        .h(34.0)
        .radius(5.0)
        .fill(preview_pal.bg_app)
        .border(1.0, preview_pal.border_strong)
        .padding(4.0)
        .gap(3.0)
        .child(
            row()
                .gap(2.0)
                .child(el().w(3.5).h(3.5).radius(2.0).fill(c("#E56B55")))
                .child(el().w(3.5).h(3.5).radius(2.0).fill(c("#E5B54D")))
                .child(el().w(3.5).h(3.5).radius(2.0).fill(c("#5AA86F"))),
        )
        .child(
            el().w(26.0)
                .h(3.5)
                .radius(1.5)
                .fill(preview_pal.text_primary),
        )
        .child(el().w(34.0).h(2.5).radius(1.0).fill(preview_pal.accent))
        .child(
            el().w(22.0)
                .h(2.5)
                .radius(1.0)
                .fill(preview_pal.border_strong),
        );

    let swatches = row()
        .gap(6.0)
        .center_y()
        .child(
            row()
                .gap(3.0)
                .center_y()
                .child(
                    el().w(8.0)
                        .h(8.0)
                        .radius(4.0)
                        .fill(c(meta.swatches[0]))
                        .border(1.0, pal.border_strong),
                )
                .child(
                    text(meta.swatches[0])
                        .font(kit.ty.small)
                        .color(pal.text_muted),
                ),
        )
        .child(
            el().w(8.0)
                .h(8.0)
                .radius(4.0)
                .fill(c(meta.swatches[1]))
                .border(1.0, pal.border_strong),
        )
        .child(
            el().w(8.0)
                .h(8.0)
                .radius(4.0)
                .fill(c(meta.swatches[2]))
                .border(1.0, pal.border_strong),
        );

    col()
        .key(format!("theme-card-{}", id.key_slug()))
        .role("button")
        .label(meta.name)
        .focusable(true)
        .focus_ring(2.0, 0.0, pal.accent)
        .grow(1.0)
        .min_w(0.0)
        .padding(10.0)
        .gap(8.0)
        .radius(10.0)
        .clip_rounded(10.0)
        .fill(if active { pal.bg_app } else { pal.bg_sidebar })
        .border(
            if active { 1.5 } else { 1.0 },
            if active {
                pal.accent
            } else {
                pal.border_subtle
            },
        )
        .hover(pal.bg_hover)
        .cursor(Cursor::Pointer)
        .child(
            row().w_full().min_w(0.0).gap(8.0).child(mini_window).child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(3.0)
                    .child(
                        row()
                            .w_full()
                            .min_w(0.0)
                            .gap(4.0)
                            .center_y()
                            .child(
                                text(meta.name)
                                    .font(kit.ty.ui_medium)
                                    .color(pal.text_primary)
                                    .wrap()
                                    .grow(1.0)
                                    .min_w(0.0),
                            )
                            .child(if active {
                                el().w(16.0)
                                    .h(16.0)
                                    .radius(8.0)
                                    .fill(pal.accent)
                                    .center()
                                    .child(svg_icon(&CHECK, 10.0, pal.text_on_accent))
                            } else {
                                el().w(16.0).h(16.0)
                            }),
                    )
                    .child(
                        text(meta.description)
                            .font(kit.ty.small)
                            .color(pal.text_muted)
                            .wrap()
                            .w_full(),
                    ),
            ),
        )
        .child(swatches)
        .on_press(move |state: &mut AppState, tx: &mut Tx| {
            state.select_theme(id, Some(tx));
        })
}

type DropdownOption = (String, String, bool, Box<dyn Fn(&mut AppState) + 'static>);

#[allow(clippy::too_many_arguments)]
fn settings_dropdown(
    key: &'static str,
    label: &'static str,
    current_value: &str,
    kind: SettingsDropdown,
    open: bool,
    pal: &CajueiroPalette,
    kit: &Kit,
    options: Vec<DropdownOption>,
) -> El {
    let mut col_el = col()
        .grow(1.0)
        .min_w(0.0)
        .gap(5.0)
        .child(text(label).font(kit.ty.small).color(pal.text_secondary))
        .child(
            row()
                .key(key)
                .role("button")
                .label(format!("{label}: {current_value}"))
                .focusable(true)
                .focus_ring(2.0, 0.0, pal.accent)
                .w_full()
                .px(10.0)
                .py(7.0)
                .gap(6.0)
                .center_y()
                .radius(7.0)
                .fill(pal.bg_app)
                .border(1.0, if open { pal.accent } else { pal.border_strong })
                .hover(pal.bg_hover)
                .cursor(Cursor::Pointer)
                .child(
                    text(current_value.to_string())
                        .font(kit.ty.small)
                        .color(pal.text_primary)
                        .grow(1.0),
                )
                .child(svg_icon(&CHEVRON_DOWN, 13.0, pal.text_muted))
                .on_press(move |state: &mut AppState| {
                    state.settings_dropdown_open = if state.settings_dropdown_open == Some(kind) {
                        None
                    } else {
                        Some(kind)
                    };
                }),
        );

    if open {
        let mut menu = col()
            .key(format!("{key}-menu"))
            .role("menu")
            .w_full()
            .padding(4.0)
            .gap(2.0)
            .radius(7.0)
            .fill(pal.bg_surface)
            .border(1.0, pal.border_strong);
        for (opt_key, opt_label, selected, on_select) in options {
            menu = menu.child(
                row()
                    .key(opt_key)
                    .role("menuitem")
                    .label(opt_label.clone())
                    .focusable(true)
                    .w_full()
                    .px(8.0)
                    .py(5.0)
                    .radius(5.0)
                    .fill(if selected {
                        pal.accent_subtle
                    } else {
                        Color::TRANSPARENT
                    })
                    .hover(pal.bg_hover)
                    .cursor(Cursor::Pointer)
                    .child(
                        text(opt_label)
                            .font(kit.ty.small)
                            .color(pal.text_primary)
                            .grow(1.0),
                    )
                    .on_press(move |state: &mut AppState| {
                        on_select(state);
                    }),
            );
        }
        col_el = col_el.child(el().pin(Some(0.0), Some(56.0), Some(0.0), None).child(menu));
    }

    col_el
}

fn settings_general_panel(s: &AppState, pal: &CajueiroPalette, kit: &Kit) -> El {
    let vault_summary = if s.vault.is_some() {
        format!("Active Vault: {} ({})", s.vault_name, s.vault_path)
    } else {
        "No Vault is currently open.".to_string()
    };

    col()
        .w_full()
        .gap(14.0)
        .child(
            text("General")
                .font(kit.ty.body_medium)
                .color(pal.text_primary),
        )
        .child(
            text("Open Notes is local-first: your Notes live as plain Markdown files inside a Vault on your disk and automatically reopen the last active Vault at startup.")
                .font(kit.ty.body)
                .color(pal.text_secondary),
        )
        .child(
            col()
                .w_full()
                .padding(14.0)
                .gap(8.0)
                .radius(9.0)
                .fill(pal.bg_sidebar)
                .border(1.0, pal.border_subtle)
                .child(text(vault_summary).font(kit.ty.small).color(pal.text_primary))
                .child(button(
                    "btn-general-open-vaults",
                    "Configure Vaults & Sync",
                    pal,
                    kit,
                    false,
                    false,
                    |state, _| {
                        if let ActiveModal::Settings { tab, .. } = &mut state.active_modal {
                            *tab = SettingsTab::VaultsAndSync;
                        }
                    },
                )),
        )
}

fn settings_editor_panel(pal: &CajueiroPalette, kit: &Kit) -> El {
    col()
        .w_full()
        .gap(14.0)
        .child(
            text("Editor")
                .font(kit.ty.body_medium)
                .color(pal.text_primary),
        )
        .child(
            col()
                .w_full()
                .padding(14.0)
                .gap(8.0)
                .radius(9.0)
                .fill(pal.bg_sidebar)
                .border(1.0, pal.border_subtle)
                .child(
                    text("Modes: Source, Split (live 50/50 side-by-side), and Preview.")
                        .font(kit.ty.small)
                        .color(pal.text_primary),
                )
                .child(
                    text("Autosave: debounced 500ms after edits, with instant save via Save button or Ctrl/Cmd+S.")
                        .font(kit.ty.small)
                        .color(pal.text_secondary),
                )
                .child(
                    text("Typography, font size, and interface scale are configured under Appearance & Themes.")
                        .font(kit.ty.small)
                        .color(pal.text_muted),
                ),
        )
}

fn settings_vaults_panel(
    s: &AppState,
    attachments_input: &rune::TextEdit,
    error: Option<&str>,
    pal: &CajueiroPalette,
    kit: &Kit,
) -> El {
    let mut attachments_card = col()
        .w_full()
        .padding(14.0)
        .gap(10.0)
        .radius(9.0)
        .fill(pal.bg_sidebar)
        .border(1.0, pal.border_subtle)
        .child(
            text("Attachments folder")
                .font(kit.ty.ui_medium)
                .color(pal.text_primary),
        );

    if s.vault.is_some() {
        attachments_card = attachments_card
            .child(
                text_input(attachments_input, kit.ty.mono)
                    .key("input-attachments-folder")
                    .label("Attachments folder")
                    .single_line()
                    .w_full()
                    .px(10.0)
                    .py(8.0)
                    .radius(6.0)
                    .fill(pal.bg_surface)
                    .border(1.0, pal.border_strong)
                    .color(pal.text_primary)
                    .caret(pal.accent, kit.selection())
                    .on_edit_opt(|state: &mut AppState| match &mut state.active_modal {
                        ActiveModal::Settings {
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
            attachments_card = attachments_card.child(
                text(err.to_string())
                    .key("settings-error")
                    .role("alert")
                    .font(kit.ty.small)
                    .color(pal.text_error),
            );
        }
        attachments_card =
            attachments_card.child(row().w_full().child(el().grow(1.0)).child(button(
                "btn-settings-save",
                "Save",
                pal,
                kit,
                true,
                false,
                |state, _| {
                    state.save_vault_settings();
                },
            )));
    } else {
        attachments_card = attachments_card.child(
            text("Open a Vault to configure its Attachments folder.")
                .font(kit.ty.small)
                .color(pal.text_muted),
        );
    }

    let sync_card = col()
        .w_full()
        .padding(14.0)
        .gap(8.0)
        .radius(9.0)
        .fill(pal.bg_sidebar)
        .border(1.0, pal.border_subtle)
        .child(
            row()
                .gap(8.0)
                .center_y()
                .child(svg_icon(&CLOUD, 16.0, pal.text_secondary))
                .child(
                    text("Cross-device Sync")
                        .font(kit.ty.ui_medium)
                        .color(pal.text_primary),
                ),
        )
        .child(
            text("Two-way cross-device Vault Sync with conflict resolution is under construction.")
                .font(kit.ty.small)
                .color(pal.text_secondary),
        )
        .child(row().w_full().child(button(
            "btn-settings-sync-status",
            "View Sync status",
            pal,
            kit,
            false,
            false,
            |state, _| {
                state.open_sync_notice();
            },
        )));

    col()
        .w_full()
        .gap(16.0)
        .child(
            col()
                .gap(3.0)
                .child(
                    text("Vaults & Sync")
                        .font(kit.ty.body_medium)
                        .color(pal.text_primary),
                )
                .child(
                    text("Manage Vault storage rules and check Sync availability.")
                        .font(kit.ty.small)
                        .color(pal.text_muted),
                ),
        )
        .child(attachments_card)
        .child(sync_card)
}

fn settings_keybindings_panel(pal: &CajueiroPalette, kit: &Kit) -> El {
    col()
        .w_full()
        .gap(14.0)
        .child(
            text("Markdown & Keybindings")
                .font(kit.ty.body_medium)
                .color(pal.text_primary),
        )
        .child(shortcut_section(
            "File Tree (Vim & Arrows)",
            FILE_TREE_SHORTCUTS,
            pal,
            kit,
        ))
        .child(el().w_full().h(1.0).fill(pal.border_subtle))
        .child(shortcut_section(
            "Global & Editor",
            GLOBAL_SHORTCUTS,
            pal,
            kit,
        ))
}

fn settings_plugins_panel(pal: &CajueiroPalette, kit: &Kit) -> El {
    col()
        .w_full()
        .gap(14.0)
        .child(
            text("Plugins & Core")
                .font(kit.ty.body_medium)
                .color(pal.text_primary),
        )
        .child(
            col()
                .w_full()
                .padding(14.0)
                .gap(8.0)
                .radius(9.0)
                .fill(pal.bg_sidebar)
                .border(1.0, pal.border_subtle)
                .child(
                    text(
                        "Core engine: open-notes-core (local Markdown Vault & SQLite FTS5 Index).",
                    )
                    .font(kit.ty.small)
                    .color(pal.text_primary),
                )
                .child(
                    text("Capability-gated Plugins are planned for a future release (ADR-0006).")
                        .font(kit.ty.small)
                        .color(pal.text_secondary),
                ),
        )
}

fn settings_about_panel(pal: &CajueiroPalette, kit: &Kit) -> El {
    let version = format!("open-notes v{}", env!("CARGO_PKG_VERSION"));
    col()
        .w_full()
        .gap(14.0)
        .child(
            text("About")
                .font(kit.ty.body_medium)
                .color(pal.text_primary),
        )
        .child(
            col()
                .w_full()
                .padding(14.0)
                .gap(8.0)
                .radius(9.0)
                .fill(pal.bg_sidebar)
                .border(1.0, pal.border_subtle)
                .child(text(version).font(kit.ty.ui_medium).color(pal.text_primary))
                .child(
                    text("Local-first plain Markdown desktop application built in Rust with native GPU rendering (Rune).")
                        .font(kit.ty.small)
                        .color(pal.text_secondary),
                )
                .child(
                    text("Storage: local filesystem Vault + rebuildable local Index.")
                        .font(kit.ty.small)
                        .color(pal.text_muted),
                ),
        )
}

fn collect_flat_tags(nodes: &[TagTreeNode], limit: usize) -> Vec<(String, usize)> {
    let mut out = Vec::new();
    fn visit(nodes: &[TagTreeNode], out: &mut Vec<(String, usize)>, limit: usize) {
        for node in nodes {
            if out.len() >= limit {
                return;
            }
            out.push((node.full_tag.clone(), node.note_count));
            visit(&node.children, out, limit);
        }
    }
    visit(nodes, &mut out, limit);
    out
}

fn query_has_tag(query: &str, full_tag: &str) -> bool {
    query.split_whitespace().any(|tok| {
        tok.strip_prefix('#')
            .or_else(|| (tok.len() > 4 && tok[..4].eq_ignore_ascii_case("tag:")).then(|| &tok[4..]))
            .is_some_and(|t| t.eq_ignore_ascii_case(full_tag))
    })
}
