use rune::{col, el, row, text, Color, Cursor, El, Tx};
use rune_kit::Kit;

use crate::state::{ActiveModal, AppState};
use crate::theme::CajueiroPalette;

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
    glyph: &'static str,
    a11y_label: impl Into<String>,
    pal: &CajueiroPalette,
    kit: &Kit,
    on_press: impl Fn(&mut AppState, &mut Tx) + 'static,
) -> El {
    let label_str = a11y_label.into();
    el().key(key.into())
        .role("button")
        .label(label_str)
        .focusable(true)
        .focus_ring(2.0, 1.0, pal.accent)
        .px(8.0)
        .py(5.0)
        .radius(5.0)
        .fill(Color::TRANSPARENT)
        .hover(pal.bg_hover)
        .cursor(Cursor::Pointer)
        .child(text(glyph).font(kit.ty.ui_medium).color(pal.text_secondary))
        .on_press(on_press)
}

pub fn open_notes_mark(pal: &CajueiroPalette, kit: &Kit, size: f32) -> El {
    el().w(size)
        .h(size)
        .radius(size * 0.24)
        .fill(pal.accent)
        .center()
        .child(text("O").font(kit.ty.ui_medium).color(pal.text_on_accent))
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
        })
        .child(
            col()
                .w(440.0)
                .padding(20.0)
                .gap(14.0)
                .radius(10.0)
                .fill(pal.bg_surface)
                .border(1.0, pal.border_strong)
                .child(card),
        )
}
