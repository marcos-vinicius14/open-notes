use rune::{col, el, row, text, Color, Cursor, El, Icon, Tx};
use rune_kit::Kit;

use crate::state::{ActiveModal, AppState, ExternalConflict};
use crate::theme::{c, CajueiroPalette};
use crate::ui::icons::{svg_icon, BOOK_OPEN};

pub fn button(
    key: impl Into<String>,
    label: impl Into<String>,
    pal: &CajueiroPalette,
    kit: &Kit,
    primary: bool,
    disabled: bool,
    on_press: impl Fn(&mut AppState, &mut Tx) + 'static,
) -> El {
    let label_str = label.into();
    let (fill, hover, border, fg) = if disabled {
        (
            pal.bg_hover,
            pal.bg_hover,
            pal.border_subtle,
            pal.text_muted,
        )
    } else if primary {
        (pal.accent, pal.accent_hover, pal.accent, pal.text_on_accent)
    } else {
        (
            pal.bg_surface,
            pal.bg_hover,
            pal.border_strong,
            pal.text_primary,
        )
    };

    let mut e = el()
        .key(key.into())
        .role("button")
        .label(label_str.clone())
        .px(12.0)
        .py(6.0)
        .radius(6.0)
        .fill(fill)
        .border(1.0, border)
        .child(text(label_str).font(kit.ty.ui_medium).color(fg));

    if disabled {
        e = e.disabled(true).opacity(0.65);
    } else {
        e = e
            .focusable(true)
            .focus_ring(2.0, 1.0, pal.accent)
            .hover(hover)
            .cursor(Cursor::Pointer)
            .on_press(on_press);
    }
    e
}

#[allow(clippy::too_many_arguments)]
pub fn icon_text_button(
    key: impl Into<String>,
    ic: &'static Icon,
    label: impl Into<String>,
    pal: &CajueiroPalette,
    kit: &Kit,
    primary: bool,
    outlined_accent: bool,
    on_press: impl Fn(&mut AppState, &mut Tx) + 'static,
) -> El {
    let label_str = label.into();
    let (fill, hover, border, fg) = if primary {
        (pal.accent, pal.accent_hover, pal.accent, pal.text_on_accent)
    } else if outlined_accent {
        (
            pal.bg_surface,
            pal.accent_subtle,
            pal.accent,
            pal.text_primary,
        )
    } else {
        (
            pal.bg_surface,
            pal.bg_hover,
            pal.border_strong,
            pal.text_primary,
        )
    };

    row()
        .key(key.into())
        .role("button")
        .label(label_str.clone())
        .focusable(true)
        .focus_ring(2.0, 1.0, pal.accent)
        .px(10.0)
        .py(6.0)
        .gap(6.0)
        .center_y()
        .radius(7.0)
        .fill(fill)
        .hover(hover)
        .border(1.0, border)
        .cursor(Cursor::Pointer)
        .child(svg_icon(
            ic,
            14.0,
            if primary {
                pal.text_on_accent
            } else if outlined_accent {
                pal.accent
            } else {
                pal.text_secondary
            },
        ))
        .child(text(label_str).font(kit.ty.small).color(fg))
        .on_press(on_press)
}

pub fn danger_button(
    key: impl Into<String>,
    label: impl Into<String>,
    pal: &CajueiroPalette,
    kit: &Kit,
    on_press: impl Fn(&mut AppState, &mut Tx) + 'static,
) -> El {
    let label_str = label.into();
    el().key(key.into())
        .role("button")
        .label(label_str.clone())
        .focusable(true)
        .focus_ring(2.0, 1.0, pal.text_error)
        .px(12.0)
        .py(6.0)
        .radius(6.0)
        .fill(pal.text_error)
        .hover(pal.danger_hover)
        .border(1.0, pal.text_error)
        .cursor(Cursor::Pointer)
        .child(
            text(label_str)
                .font(kit.ty.ui_medium)
                .color(pal.text_on_accent),
        )
        .on_press(on_press)
}

pub fn icon_button(
    key: impl Into<String>,
    ic: &'static Icon,
    a11y_label: impl Into<String>,
    pal: &CajueiroPalette,
    on_press: impl Fn(&mut AppState, &mut Tx) + 'static,
) -> El {
    let label_str = a11y_label.into();
    el().key(key.into())
        .role("button")
        .label(label_str)
        .focusable(true)
        .focus_ring(2.0, 1.0, pal.accent)
        .padding(5.0)
        .radius(5.0)
        .fill(Color::TRANSPARENT)
        .hover(pal.bg_hover)
        .cursor(Cursor::Pointer)
        .center()
        .child(svg_icon(ic, 15.0, pal.text_secondary))
        .on_press(on_press)
}

pub fn toggle_switch(
    key: impl Into<String>,
    label: impl Into<String>,
    checked: bool,
    pal: &CajueiroPalette,
    on_press: impl Fn(&mut AppState, &mut Tx) + 'static,
) -> El {
    let track_fill = if checked {
        pal.accent
    } else {
        pal.border_strong
    };
    let thumb = el()
        .w(16.0)
        .h(16.0)
        .radius(8.0)
        .fill(Color::srgb_u8(255, 255, 255));

    let mut track = row()
        .key(key.into())
        .role("switch")
        .label(label.into())
        .checked(checked)
        .focusable(true)
        .focus_ring(2.0, 1.0, pal.accent)
        .w(38.0)
        .h(22.0)
        .padding(3.0)
        .radius(11.0)
        .fill(track_fill)
        .center_y()
        .cursor(Cursor::Pointer)
        .on_press(on_press);

    if checked {
        track = track.child(el().grow(1.0)).child(thumb);
    } else {
        track = track.child(thumb).child(el().grow(1.0));
    }
    track
}

pub fn swatch_dots(hexes: [&str; 3], size: f32, border_color: Color) -> El {
    row()
        .gap(4.0)
        .center_y()
        .child(
            el().w(size)
                .h(size)
                .radius(size * 0.5)
                .fill(c(hexes[0]))
                .border(1.0, border_color),
        )
        .child(
            el().w(size)
                .h(size)
                .radius(size * 0.5)
                .fill(c(hexes[1]))
                .border(1.0, border_color),
        )
        .child(
            el().w(size)
                .h(size)
                .radius(size * 0.5)
                .fill(c(hexes[2]))
                .border(1.0, border_color),
        )
}

pub fn open_notes_mark(pal: &CajueiroPalette, _kit: &Kit, size: f32) -> El {
    el().w(size)
        .h(size)
        .radius(size * 0.24)
        .fill(pal.accent)
        .center()
        .child(svg_icon(&BOOK_OPEN, size * 0.56, pal.text_on_accent))
}

pub fn external_conflict_banner(s: &AppState, pal: &CajueiroPalette, kit: &Kit) -> Option<El> {
    let conflict = s.external_conflict?;
    let message = match conflict {
        ExternalConflict::ModifiedOnDisk => {
            "This Note changed on disk while you have unsaved edits. Autosave is paused."
        }
        ExternalConflict::DeletedOnDisk => {
            "This Note was removed on disk while you have unsaved edits. Autosave is paused."
        }
    };

    let mut bar = row()
        .key("external-conflict-banner")
        .role("alert")
        .label(message)
        .w_full()
        .px(16.0)
        .py(10.0)
        .gap(10.0)
        .center_y()
        .fill(pal.accent_subtle)
        .border(1.0, pal.sun)
        .child(el().w(8.0).h(8.0).radius(4.0).fill(pal.sun))
        .child(
            text(message)
                .key("external-conflict-message")
                .font(kit.ty.small)
                .color(pal.text_primary)
                .grow(1.0),
        );

    let keep_local_btn = button(
        "btn-conflict-keep-local",
        "Keep Local",
        pal,
        kit,
        true,
        false,
        |state, tx| {
            state.resolve_conflict_keep_local(Some(tx));
        },
    );

    match conflict {
        ExternalConflict::ModifiedOnDisk => {
            bar = bar
                .child(button(
                    "btn-conflict-reload",
                    "Reload from Disk",
                    pal,
                    kit,
                    false,
                    false,
                    |state, tx| {
                        state.resolve_conflict_reload(Some(tx));
                    },
                ))
                .child(keep_local_btn);
        }
        ExternalConflict::DeletedOnDisk => {
            bar = bar.child(keep_local_btn).child(danger_button(
                "btn-conflict-discard-close",
                "Discard & Close",
                pal,
                kit,
                |state, tx| {
                    state.resolve_conflict_discard_close(Some(tx));
                },
            ));
        }
    }

    Some(bar)
}

pub fn error_banner(s: &AppState, pal: &CajueiroPalette, kit: &Kit) -> Option<El> {
    let err = s.error.as_ref()?;
    let mut bar = row()
        .key("error-banner")
        .role("alert")
        .w_full()
        .px(16.0)
        .py(10.0)
        .gap(10.0)
        .center_y()
        .fill(pal.bg_error)
        .border(1.0, pal.text_error)
        .child(
            text(err.message.clone())
                .key("error-banner-message")
                .font(kit.ty.small)
                .color(pal.text_error)
                .grow(1.0),
        );

    if err.can_retry_save {
        bar = bar.child(button(
            "btn-error-retry",
            "Retry",
            pal,
            kit,
            true,
            false,
            |state, tx| {
                state.flush_save(Some(tx));
            },
        ));
    }

    bar = bar.child(button(
        "btn-error-dismiss",
        "Dismiss",
        pal,
        kit,
        false,
        false,
        |state, _| {
            state.error = None;
        },
    ));

    Some(bar)
}

pub fn modal_overlay(key: &'static str, pal: &CajueiroPalette, card: El) -> El {
    let backdrop = Color::srgba_u8(0, 0, 0, 110);
    el().key(key)
        .role("dialog")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(backdrop)
        .center()
        .padding(24.0)
        .modal_tx(true, |state: &mut AppState, _| {
            state.active_modal = ActiveModal::None;
            state.settings_dropdown_open = None;
        })
        .child(
            col()
                .w(440.0)
                .padding(20.0)
                .gap(14.0)
                .radius(12.0)
                .fill(pal.bg_surface)
                .border(1.0, pal.border_strong)
                .child(card),
        )
}

pub fn wide_modal_overlay(key: &'static str, pal: &CajueiroPalette, card: El) -> El {
    let backdrop = Color::srgba_u8(20, 16, 13, 120);
    el().key(key)
        .role("dialog")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(backdrop)
        .center()
        .padding(24.0)
        .modal_tx(true, |state: &mut AppState, _| {
            state.active_modal = ActiveModal::None;
            state.settings_dropdown_open = None;
        })
        .child(
            col()
                .w_full()
                .max_w(980.0)
                .h_full()
                .max_h(680.0)
                .radius(14.0)
                .fill(pal.bg_surface)
                .border(1.0, pal.border_strong)
                .clip_rounded(14.0)
                .child(card),
        )
}
