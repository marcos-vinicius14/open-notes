use std::path::PathBuf;

use rune::{col, el, row, text, Cursor, El, FileDialogOptions, ScrollSpec, Tx};
use rune_kit::Kit;

use crate::state::AppState;
use crate::theme::CajueiroPalette;
use crate::ui::widgets::{button, error_banner, open_notes_mark};

pub fn welcome_screen(s: &AppState, pal: &CajueiroPalette, kit: &Kit) -> El {
    let mut root = col()
        .key("welcome-screen")
        .w_full()
        .h_full()
        .fill(pal.bg_app);

    if let Some(banner) = error_banner(s, pal, kit) {
        root = root.child(banner);
    }

    let actions = row()
        .gap(10.0)
        .child(button(
            "btn-welcome-open-vault",
            "Open Vault",
            pal,
            kit,
            true,
            false,
            |_, tx| {
                let options = FileDialogOptions {
                    title: "Open Vault".into(),
                    ..Default::default()
                };
                tx.open_folder(options, |state: &mut AppState, result, tx| match result {
                    Ok(Some(folder)) => {
                        state.open_vault(&folder, Some(tx));
                    }
                    Ok(None) => {}
                    Err(e) => state.set_error(e.to_string(), false),
                });
            },
        ))
        .child(button(
            "btn-welcome-create-vault",
            "Create Vault",
            pal,
            kit,
            false,
            false,
            |_, tx| {
                let options = FileDialogOptions {
                    title: "Create Vault".into(),
                    ..Default::default()
                };
                tx.open_folder(options, |state: &mut AppState, result, tx| match result {
                    Ok(Some(folder)) => {
                        state.create_vault(&folder, Some(tx));
                    }
                    Ok(None) => {}
                    Err(e) => state.set_error(e.to_string(), false),
                });
            },
        ));

    let mut card = col()
        .w(520.0)
        .padding(32.0)
        .gap(18.0)
        .radius(12.0)
        .fill(pal.bg_surface)
        .border(1.0, pal.border_subtle)
        .child(
            row()
                .gap(12.0)
                .center_y()
                .child(open_notes_mark(pal, kit, 38.0))
                .child(
                    text("Open Notes")
                        .key("welcome-heading")
                        .font(kit.ty.body_medium)
                        .color(pal.text_primary),
                ),
        )
        .child(
            text("Local-first plain Markdown Notes stored inside Vaults on your disk.")
                .font(kit.ty.body)
                .color(pal.text_secondary),
        )
        .child(actions);

    if !s.recent_vaults.is_empty() {
        let mut recent_list = col().key("recent-vaults-list").gap(6.0).w_full();
        for (idx, entry) in s.recent_vaults.iter().enumerate() {
            let path_for_open = PathBuf::from(&entry.path);
            let path_for_remove = entry.path.clone();
            let exists = entry.exists;

            let mut info_col = col().gap(2.0).grow(1.0).child(
                text(entry.name.clone())
                    .font(kit.ty.ui_medium)
                    .color(if exists {
                        pal.text_primary
                    } else {
                        pal.text_muted
                    }),
            );
            info_col = info_col.child(
                text(entry.path.clone())
                    .font(kit.ty.small)
                    .color(pal.text_muted),
            );

            let mut item_btn = row()
                .key(format!("recent-vault-{idx}"))
                .role("button")
                .label(if exists {
                    format!("Open Vault {}", entry.name)
                } else {
                    format!("{} (Missing folder)", entry.name)
                })
                .grow(1.0)
                .px(12.0)
                .py(8.0)
                .gap(8.0)
                .center_y()
                .radius(6.0)
                .fill(pal.bg_app)
                .border(1.0, pal.border_subtle)
                .child(info_col);

            if !exists {
                item_btn = item_btn.disabled(true).opacity(0.65).child(
                    el().px(6.0).py(2.0).radius(4.0).fill(pal.bg_error).child(
                        text("Missing folder")
                            .font(kit.ty.small)
                            .color(pal.text_error),
                    ),
                );
            } else {
                item_btn = item_btn
                    .focusable(true)
                    .focus_ring(2.0, 1.0, pal.accent)
                    .hover(pal.bg_hover)
                    .cursor(Cursor::Pointer)
                    .on_press(move |state: &mut AppState, tx: &mut Tx| {
                        state.open_vault(&path_for_open, Some(tx));
                    });
            }

            let remove_btn = el()
                .key(format!("btn-remove-recent-{idx}"))
                .role("button")
                .label(format!("Remove {} from recent Vaults", entry.name))
                .focusable(true)
                .focus_ring(2.0, 1.0, pal.accent)
                .px(8.0)
                .py(6.0)
                .radius(6.0)
                .hover(pal.bg_error)
                .cursor(Cursor::Pointer)
                .child(text("Remove").font(kit.ty.small).color(pal.text_muted))
                .on_press(move |state: &mut AppState| {
                    state.remove_recent_vault(&path_for_remove);
                });

            recent_list = recent_list.child(
                row()
                    .gap(6.0)
                    .w_full()
                    .center_y()
                    .child(item_btn)
                    .child(remove_btn),
            );
        }

        card = card
            .child(el().w_full().h(1.0).fill(pal.border_subtle))
            .child(
                text("Recent Vaults")
                    .font(kit.ty.ui_medium)
                    .color(pal.text_secondary),
            )
            .child(recent_list);
    }

    let centered = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .center()
        .padding(24.0)
        .child(card);

    root.child(centered)
}
