use open_notes_core::vault::EntryKind;
use rune::{Key, KeyEvent, Tx};

use crate::state::{parent_of, ActiveModal, AppState, EditorMode, InlineTreeAction};

pub const FILE_TREE_SHORTCUTS: &[(&str, &str)] = &[
    ("j / Down", "Focus next entry"),
    ("k / Up", "Focus previous entry"),
    ("l / Right", "Expand folder or enter first child"),
    ("h / Left", "Collapse folder or jump to parent"),
    ("o / Enter / Space", "Open Note or toggle folder"),
    ("a / A", "New Note / New Folder in target"),
    ("r", "Rename focused entry"),
    ("m", "Move focused entry"),
    ("d", "Delete focused entry"),
];

pub const GLOBAL_SHORTCUTS: &[(&str, &str)] = &[
    ("Ctrl/Cmd + K", "Open Quick Switcher"),
    ("Ctrl/Cmd + P", "Open Command Palette"),
    ("Ctrl/Cmd + N", "New Note at Vault root"),
    ("Ctrl/Cmd + S", "Save active Note now"),
    ("Ctrl/Cmd + E", "Toggle Source / Preview"),
    ("Ctrl/Cmd + \\", "Toggle sidebar"),
    ("Ctrl/Cmd + Shift + B", "Toggle Backlinks panel"),
    ("Ctrl/Cmd + Enter", "Follow Link at Cursor"),
    ("Ctrl/Cmd + V", "Paste clipboard image Attachment"),
    ("?", "Open Keyboard Shortcuts"),
    ("Escape", "Close modal, menu, or inline input"),
];

pub fn handle_key_preview(s: &mut AppState, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if matches!(ev.key, Key::Escape) {
        return s.dismiss_overlay_with_focus(Some(tx));
    }

    if ev.is_command('k') && s.vault.is_some() {
        s.toggle_quick_switcher(Some(tx));
        return true;
    }

    if ev.is_command('p') {
        s.toggle_command_palette(Some(tx));
        return true;
    }

    if matches!(
        s.active_modal,
        ActiveModal::QuickSwitcher { .. } | ActiveModal::CommandPalette { .. }
    ) {
        match &ev.key {
            Key::Down => {
                s.move_overlay_selection(1);
                return true;
            }
            Key::Up => {
                s.move_overlay_selection(-1);
                return true;
            }
            Key::Enter => {
                if matches!(s.active_modal, ActiveModal::QuickSwitcher { .. }) {
                    s.confirm_quick_switcher(Some(tx));
                } else {
                    s.confirm_command_palette(tx);
                }
                return true;
            }
            _ => {}
        }
    }

    if ev.is_command('s') {
        s.flush_save(Some(tx));
        return true;
    }

    if ev.is_command('e') && s.active_note.is_some() && matches!(s.active_modal, ActiveModal::None)
    {
        s.toggle_editor_mode();
        return true;
    }

    if ev.is_command('\\') && s.vault.is_some() && matches!(s.active_modal, ActiveModal::None) {
        s.sidebar_open = !s.sidebar_open;
        return true;
    }

    if ev.is_command('b')
        && ev.mods.shift
        && s.vault.is_some()
        && matches!(s.active_modal, ActiveModal::None)
    {
        s.toggle_inspector();
        return true;
    }

    if matches!(ev.key, Key::Enter)
        && (ev.mods.ctrl || ev.mods.cmd)
        && !ev.mods.alt
        && s.active_note.is_some()
        && matches!(s.editor_mode, EditorMode::Source | EditorMode::Split)
        && matches!(s.active_modal, ActiveModal::None)
        && matches!(s.inline_action, InlineTreeAction::None)
    {
        s.follow_link_at_cursor(Some(tx));
        return true;
    }

    if ev.is_command('n') && s.vault.is_some() && matches!(s.active_modal, ActiveModal::None) {
        s.start_create_note(None, Some(tx));
        return true;
    }

    if ev.is_command('v')
        && s.active_note.is_some()
        && matches!(s.editor_mode, EditorMode::Source | EditorMode::Split)
        && matches!(s.active_modal, ActiveModal::None)
    {
        tx.read_clipboard(|state: &mut AppState, content, tx| {
            state.attach_clipboard_image(content, Some(tx));
        });
        return false;
    }

    if let Some(menu) = &mut s.context_menu {
        let actions = menu.actions();
        let len = actions.len();
        if len == 0 {
            return false;
        }
        match &ev.key {
            Key::Down => {
                menu.selected_index = (menu.selected_index + 1) % len;
                return true;
            }
            Key::Up => {
                menu.selected_index = (menu.selected_index + len - 1) % len;
                return true;
            }
            Key::Text(t) if t == "j" && !has_modifier(ev) => {
                menu.selected_index = (menu.selected_index + 1) % len;
                return true;
            }
            Key::Text(t) if t == "k" && !has_modifier(ev) => {
                menu.selected_index = (menu.selected_index + len - 1) % len;
                return true;
            }
            Key::Enter => {
                let chosen = actions[menu.selected_index];
                s.trigger_context_menu_action(chosen, Some(tx));
                return true;
            }
            Key::Text(t) if t == " " && !has_modifier(ev) => {
                let chosen = actions[menu.selected_index];
                s.trigger_context_menu_action(chosen, Some(tx));
                return true;
            }
            _ => {}
        }
    }

    // Never intercept typing when a modal or inline input is open, or when a text field is focused.
    if !matches!(s.active_modal, ActiveModal::None)
        || !matches!(s.inline_action, InlineTreeAction::None)
        || s.theme_dropdown_open
        || s.vault_switcher_open
        || tx.text_focused()
    {
        return false;
    }

    if has_modifier(ev) {
        return false;
    }

    if matches!(&ev.key, Key::Text(t) if t == "?") {
        s.open_shortcuts_help();
        return true;
    }

    if s.vault.is_none() || !s.sidebar_open {
        return false;
    }

    handle_tree_key(s, ev, tx)
}

fn handle_tree_key(s: &mut AppState, ev: &KeyEvent, tx: &mut Tx) -> bool {
    let rows = s.visible_rows();
    if rows.is_empty() {
        match &ev.key {
            Key::Text(t) if t == "a" => {
                s.start_create_note(None, Some(tx));
                return true;
            }
            Key::Text(t) if t == "A" => {
                s.start_create_folder(None, Some(tx));
                return true;
            }
            _ => return false,
        }
    }

    let focused_path = s
        .effective_focused_path()
        .unwrap_or_else(|| rows[0].relative_path.clone());
    let current_idx = rows
        .iter()
        .position(|r| r.relative_path == focused_path)
        .unwrap_or(0);
    let current = &rows[current_idx];

    match &ev.key {
        Key::Down => {
            let next = (current_idx + 1).min(rows.len() - 1);
            focus_row(s, &rows[next].relative_path, tx);
            true
        }
        Key::Text(t) if t == "j" => {
            let next = (current_idx + 1).min(rows.len() - 1);
            focus_row(s, &rows[next].relative_path, tx);
            true
        }
        Key::Up => {
            let prev = current_idx.saturating_sub(1);
            focus_row(s, &rows[prev].relative_path, tx);
            true
        }
        Key::Text(t) if t == "k" => {
            let prev = current_idx.saturating_sub(1);
            focus_row(s, &rows[prev].relative_path, tx);
            true
        }
        Key::Right => handle_expand_or_descend(s, current_idx, &rows, tx),
        Key::Text(t) if t == "l" => handle_expand_or_descend(s, current_idx, &rows, tx),
        Key::Left => handle_collapse_or_parent(s, current_idx, &rows, tx),
        Key::Text(t) if t == "h" => handle_collapse_or_parent(s, current_idx, &rows, tx),
        Key::Enter => activate_row(s, current, tx),
        Key::Text(t) if t == "o" || t == " " => activate_row(s, current, tx),
        Key::Text(t) if t == "a" => {
            let parent = if current.kind == EntryKind::Folder {
                Some(current.relative_path.clone())
            } else {
                parent_of(&current.relative_path)
            };
            s.start_create_note(parent, Some(tx));
            true
        }
        Key::Text(t) if t == "A" => {
            let parent = if current.kind == EntryKind::Folder {
                Some(current.relative_path.clone())
            } else {
                parent_of(&current.relative_path)
            };
            s.start_create_folder(parent, Some(tx));
            true
        }
        Key::Text(t) if t == "r" => {
            let target = current.relative_path.clone();
            s.start_rename(&target, Some(tx));
            true
        }
        Key::Text(t) if t == "m" => {
            let target = current.relative_path.clone();
            s.open_move_modal(&target);
            true
        }
        Key::Text(t) if t == "d" => {
            let target = current.relative_path.clone();
            s.open_delete_modal(&target);
            true
        }
        _ => false,
    }
}

fn focus_row(s: &mut AppState, path: &str, tx: &mut Tx) {
    s.focused_tree_path = Some(path.to_string());
    tx.focus(format!("tree-row-{path}"), true);
}

fn handle_expand_or_descend(
    s: &mut AppState,
    idx: usize,
    rows: &[crate::state::VisibleTreeRow],
    tx: &mut Tx,
) -> bool {
    let row = &rows[idx];
    if row.kind != EntryKind::Folder {
        return false;
    }
    if !row.expanded {
        s.expanded_folders.insert(row.relative_path.clone());
        s.focused_tree_path = Some(row.relative_path.clone());
        tx.focus(format!("tree-row-{}", row.relative_path), true);
        return true;
    }
    if row.has_children {
        if let Some(child) = rows.get(idx + 1) {
            focus_row(s, &child.relative_path, tx);
            return true;
        }
    }
    false
}

fn handle_collapse_or_parent(
    s: &mut AppState,
    idx: usize,
    rows: &[crate::state::VisibleTreeRow],
    tx: &mut Tx,
) -> bool {
    let row = &rows[idx];
    if row.kind == EntryKind::Folder && row.expanded {
        s.expanded_folders.remove(&row.relative_path);
        s.focused_tree_path = Some(row.relative_path.clone());
        tx.focus(format!("tree-row-{}", row.relative_path), true);
        return true;
    }
    if let Some(parent) = &row.parent_path {
        focus_row(s, parent, tx);
        return true;
    }
    false
}

fn activate_row(s: &mut AppState, row: &crate::state::VisibleTreeRow, tx: &mut Tx) -> bool {
    match row.kind {
        EntryKind::Folder => {
            s.toggle_folder(&row.relative_path);
            tx.focus(format!("tree-row-{}", row.relative_path), true);
            true
        }
        EntryKind::Note => {
            let rel = row.relative_path.clone();
            s.select_note(&rel, Some(tx));
            true
        }
    }
}

fn has_modifier(ev: &KeyEvent) -> bool {
    ev.mods.cmd || ev.mods.ctrl || ev.mods.alt || ev.mods.logo
}
