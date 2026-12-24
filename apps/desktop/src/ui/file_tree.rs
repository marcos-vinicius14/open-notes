use open_notes_core::vault::EntryKind;
use rune::{col, el, row, text, text_input, Color, Cursor, El, Tx};
use rune_kit::Kit;

use crate::state::{AppState, ContextMenuAction, ContextMenuState, InlineTreeAction};
use crate::theme::CajueiroPalette;
use crate::ui::icons::{svg_icon, CHEVRON_DOWN, CHEVRON_RIGHT, FILE_TEXT, FOLDER, MORE_HORIZONTAL};

pub fn file_tree(s: &AppState, pal: &CajueiroPalette, kit: &Kit) -> El {
    let mut tree = col()
        .key("file-tree")
        .role("tree")
        .label("Vault files")
        .w_full()
        .px(8.0)
        .py(4.0)
        .gap(2.0);

    match &s.inline_action {
        InlineTreeAction::CreateNote {
            parent,
            input,
            error,
        } => {
            tree = tree.child(inline_create_box(
                "New Note",
                parent.as_deref(),
                input,
                error.as_deref(),
                pal,
                kit,
            ));
        }
        InlineTreeAction::CreateFolder {
            parent,
            input,
            error,
        } => {
            tree = tree.child(inline_create_box(
                "New Folder",
                parent.as_deref(),
                input,
                error.as_deref(),
                pal,
                kit,
            ));
        }
        _ => {}
    }

    let focused_path = s.effective_focused_path();
    let rows = s.visible_rows();

    if rows.is_empty() {
        tree = tree.child(
            el().px(10.0).py(12.0).child(
                text("No Notes yet")
                    .font(kit.ty.small)
                    .color(pal.text_muted),
            ),
        );
        return tree;
    }

    for item in rows {
        let is_renaming = matches!(
            &s.inline_action,
            InlineTreeAction::Rename { target_path, .. } if target_path == &item.relative_path
        );

        let indent = 8.0 + (item.depth as f32) * 14.0;

        if is_renaming {
            if let InlineTreeAction::Rename { input, error, .. } = &s.inline_action {
                let mut box_el = col().w_full().pl(indent).pr(4.0).py(2.0).gap(3.0).child(
                    text_input(input, kit.ty.small)
                        .key("inline-tree-input")
                        .label("Rename entry")
                        .single_line()
                        .w_full()
                        .px(8.0)
                        .py(4.0)
                        .radius(5.0)
                        .fill(pal.bg_surface)
                        .border(1.0, pal.accent)
                        .color(pal.text_primary)
                        .caret(pal.accent, kit.selection())
                        .on_edit_opt(|state: &mut AppState| match &mut state.inline_action {
                            InlineTreeAction::Rename { input, .. } => Some(input),
                            _ => None,
                        })
                        .on_submit(|state: &mut AppState, tx| {
                            state.commit_inline_action(Some(tx));
                        }),
                );
                if let Some(err) = error {
                    box_el = box_el.child(
                        text(err.clone())
                            .key("inline-tree-error")
                            .role("alert")
                            .font(kit.ty.small)
                            .color(pal.text_error),
                    );
                }
                tree = tree.child(box_el);
                continue;
            }
        }

        let is_active = s
            .active_note
            .as_ref()
            .is_some_and(|n| n.relative_path == item.relative_path);
        let is_focused = focused_path.as_deref() == Some(item.relative_path.as_str());
        let display_name = match item.kind {
            EntryKind::Note => item
                .relative_path
                .rsplit_once('/')
                .map_or(item.relative_path.as_str(), |(_, n)| n)
                .to_string(),
            EntryKind::Folder => item.name.clone(),
        };

        let rel_for_press = item.relative_path.clone();
        let rel_for_menu = item.relative_path.clone();
        let rel_for_rclick = item.relative_path.clone();
        let kind = item.kind;

        let leading_icon = match kind {
            EntryKind::Folder => row()
                .gap(4.0)
                .center_y()
                .child(svg_icon(
                    if item.expanded {
                        &CHEVRON_DOWN
                    } else {
                        &CHEVRON_RIGHT
                    },
                    12.0,
                    pal.text_muted,
                ))
                .child(svg_icon(&FOLDER, 14.0, pal.text_secondary)),
            EntryKind::Note => row().pl(16.0).center_y().child(svg_icon(
                &FILE_TEXT,
                14.0,
                if is_active {
                    pal.accent
                } else {
                    pal.text_secondary
                },
            )),
        };

        let mut row_el = row()
            .key(format!("tree-row-{}", item.relative_path))
            .role("treeitem")
            .label(display_name.clone())
            .focusable(true)
            .focus_ring(2.0, 0.0, pal.accent)
            .w_full()
            .pl(indent)
            .pr(4.0)
            .py(6.0)
            .gap(7.0)
            .center_y()
            .radius(6.0)
            .fill(if is_active {
                pal.accent_subtle
            } else if is_focused {
                pal.bg_hover
            } else {
                Color::TRANSPARENT
            })
            .hover(if is_active {
                pal.accent_subtle
            } else {
                pal.bg_hover
            })
            .cursor(Cursor::Pointer)
            .child(leading_icon)
            .child(
                text(display_name.clone())
                    .font(if is_active {
                        kit.ty.ui_medium
                    } else {
                        kit.ty.small
                    })
                    .color(if is_active {
                        pal.text_primary
                    } else if kind == EntryKind::Folder {
                        pal.text_secondary
                    } else {
                        pal.text_primary
                    })
                    .grow(1.0),
            )
            .child(
                el().key(format!("tree-menu-btn-{}", item.relative_path))
                    .role("button")
                    .label(format!("Actions for {display_name}"))
                    .px(5.0)
                    .py(3.0)
                    .radius(4.0)
                    .hover(pal.bg_active)
                    .cursor(Cursor::Pointer)
                    .child(svg_icon(&MORE_HORIZONTAL, 13.0, pal.text_muted))
                    .on_press(move |state: &mut AppState| {
                        state.focused_tree_path = Some(rel_for_menu.clone());
                        state.vault_switcher_open = false;
                        state.theme_dropdown_open = false;
                        state.context_menu = Some(ContextMenuState {
                            target_path: rel_for_menu.clone(),
                            kind,
                            selected_index: 0,
                        });
                    }),
            )
            .on_press(move |state: &mut AppState, tx: &mut Tx| {
                state.context_menu = None;
                state.vault_switcher_open = false;
                state.theme_dropdown_open = false;
                match kind {
                    EntryKind::Folder => state.toggle_folder(&rel_for_press),
                    EntryKind::Note => {
                        state.select_note(&rel_for_press, Some(tx));
                    }
                }
            })
            .on_secondary_press(move |state: &mut AppState, _press, _| {
                state.focused_tree_path = Some(rel_for_rclick.clone());
                state.vault_switcher_open = false;
                state.theme_dropdown_open = false;
                state.context_menu = Some(ContextMenuState {
                    target_path: rel_for_rclick.clone(),
                    kind,
                    selected_index: 0,
                });
            });

        if is_active {
            row_el = row_el.border(1.0, pal.accent_subtle);
        }

        tree = tree.child(row_el);

        if let Some(menu) = &s.context_menu {
            if menu.target_path == item.relative_path {
                tree = tree.child(render_context_menu(menu, pal, kit));
            }
        }
    }

    tree
}

fn inline_create_box(
    title: &str,
    parent: Option<&str>,
    input: &rune::TextEdit,
    error: Option<&str>,
    pal: &CajueiroPalette,
    kit: &Kit,
) -> El {
    let header = match parent {
        Some(p) => format!("{title} in {p}/"),
        None => title.to_string(),
    };

    let mut box_el = col()
        .key("inline-create-box")
        .w_full()
        .padding(6.0)
        .gap(4.0)
        .radius(6.0)
        .fill(pal.bg_surface)
        .border(1.0, pal.accent)
        .child(text(header).font(kit.ty.small).color(pal.text_secondary))
        .child(
            text_input(input, kit.ty.small)
                .key("inline-tree-input")
                .label(title.to_string())
                .single_line()
                .w_full()
                .px(8.0)
                .py(4.0)
                .radius(5.0)
                .fill(pal.bg_app)
                .border(1.0, pal.border_strong)
                .color(pal.text_primary)
                .caret(pal.accent, kit.selection())
                .on_edit_opt(|state: &mut AppState| match &mut state.inline_action {
                    InlineTreeAction::CreateNote { input, .. }
                    | InlineTreeAction::CreateFolder { input, .. } => Some(input),
                    _ => None,
                })
                .on_submit(|state: &mut AppState, tx| {
                    state.commit_inline_action(Some(tx));
                }),
        );

    if let Some(err) = error {
        box_el = box_el.child(
            text(err.to_string())
                .key("inline-tree-error")
                .role("alert")
                .font(kit.ty.small)
                .color(pal.text_error),
        );
    }

    box_el
}

fn render_context_menu(menu: &ContextMenuState, pal: &CajueiroPalette, kit: &Kit) -> El {
    let mut box_el = col()
        .key("tree-context-menu")
        .role("menu")
        .w_full()
        .padding(4.0)
        .gap(2.0)
        .radius(6.0)
        .fill(pal.bg_surface)
        .border(1.0, pal.border_strong);

    for (idx, action) in menu.actions().into_iter().enumerate() {
        let (key, label, is_danger) = match action {
            ContextMenuAction::NewNote => ("ctx-new-note", "New Note [a]", false),
            ContextMenuAction::NewFolder => ("ctx-new-folder", "New Folder [A]", false),
            ContextMenuAction::Rename => ("ctx-rename", "Rename [r]", false),
            ContextMenuAction::Move => ("ctx-move", "Move to… [m]", false),
            ContextMenuAction::Delete => ("ctx-delete", "Delete [d]", true),
        };
        let selected = idx == menu.selected_index;
        box_el = box_el.child(
            el().key(key)
                .role("menuitem")
                .label(label)
                .focusable(true)
                .w_full()
                .px(8.0)
                .py(5.0)
                .radius(4.0)
                .fill(if selected {
                    pal.bg_hover
                } else {
                    Color::TRANSPARENT
                })
                .hover(pal.bg_hover)
                .cursor(Cursor::Pointer)
                .child(text(label).font(kit.ty.small).color(if is_danger {
                    pal.text_error
                } else {
                    pal.text_primary
                }))
                .on_press(move |state: &mut AppState, tx: &mut Tx| {
                    state.trigger_context_menu_action(action, Some(tx));
                }),
        );
    }

    box_el
}
