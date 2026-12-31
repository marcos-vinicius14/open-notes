use std::collections::HashMap;
use std::rc::Rc;

use open_notes_core::markdown::extract_wikilink_runs;
use rune::{
    col, el, row, text, text_input, Color, Cursor, El, FileDialogOptions, LinkPaint, ScrollSpec,
    Span, Tx,
};
use rune_kit::{Kit, Markdown, MarkdownStyle, TextLink};

use crate::config::ThemeId;
use crate::markdown_utils::{extract_tags, strip_frontmatter, FormatAction};
use crate::state::{AppState, EditorMode, PreviewLinkInfo, SaveStatus, WIKILINK_URL_PREFIX};
use crate::theme::{editor_text_style, theme_meta, CajueiroPalette, ALL_THEMES};
use crate::ui::icons::{
    svg_icon, CHECK, CHECK_SQUARE, CHEVRON_DOWN, IMAGE, INLINE_CODE, LINK, LIST_BULLET,
    LIST_ORDERED, PALETTE, PANEL_RIGHT, PAPERCLIP, SAVE, SIDEBAR_LEFT,
};
use crate::ui::widgets::{
    button, error_banner, external_conflict_banner, icon_button, icon_text_button, open_notes_mark,
    swatch_dots,
};

pub fn editor_pane(
    s: &AppState,
    resolved_theme_id: ThemeId,
    pal: &CajueiroPalette,
    kit: &Kit,
    md_style: &MarkdownStyle,
) -> El {
    let mut pane = col()
        .key("main-pane")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .fill(pal.bg_app)
        .child(editor_header(s, resolved_theme_id, pal, kit))
        .child(el().w_full().h(1.0).fill(pal.border_subtle));

    if let Some(banner) = external_conflict_banner(s, pal, kit) {
        pane = pane.child(banner);
    }

    if let Some(banner) = error_banner(s, pal, kit) {
        pane = pane.child(banner);
    }

    if s.active_note.is_some() && matches!(s.editor_mode, EditorMode::Source | EditorMode::Split) {
        pane = pane
            .child(formatting_toolbar(pal, kit))
            .child(el().w_full().h(1.0).fill(pal.border_subtle));
    }

    let body = match &s.active_note {
        None => empty_editor_state(s, pal, kit),
        Some(_) => match s.editor_mode {
            EditorMode::Source => source_editor(s, pal, kit),
            EditorMode::Preview => preview_editor(s, pal, kit, md_style),
            EditorMode::Split => split_editor(s, pal, kit, md_style),
        },
    };

    pane = pane.child(body);

    if s.active_note.is_some() {
        let tags = extract_tags(&s.editor.text);
        if !tags.is_empty() {
            pane = pane.child(tags_bar(&tags, pal, kit));
        }
    }

    pane
}

fn editor_header(s: &AppState, resolved_theme_id: ThemeId, pal: &CajueiroPalette, kit: &Kit) -> El {
    let breadcrumb = match &s.active_note {
        Some(note) => {
            let parts: Vec<&str> = note.relative_path.split('/').collect();
            format!("{} / {}", s.vault_name, parts.join(" / "))
        }
        None => s.vault_name.clone(),
    };

    let mut title_col = col().gap(1.0).grow(1.0).min_w(0.0);
    if s.preferences.show_breadcrumbs {
        title_col = title_col.child(
            text(breadcrumb)
                .key("editor-breadcrumb")
                .font(kit.ty.ui_medium)
                .color(pal.text_primary),
        );
    }
    if s.active_note.is_some() {
        let status_color = if s.external_conflict.is_some() {
            pal.sun
        } else {
            match s.save_status {
                SaveStatus::Saved => pal.leaf,
                SaveStatus::Unsaved | SaveStatus::Saving => pal.sun,
                SaveStatus::Error => pal.text_error,
            }
        };
        title_col = title_col.child(
            row()
                .key("save-status")
                .gap(5.0)
                .center_y()
                .child(el().w(6.0).h(6.0).radius(3.0).fill(status_color))
                .child(
                    text(s.format_save_status_label())
                        .font(kit.ty.small)
                        .color(pal.text_muted),
                ),
        );
    }

    let meta = theme_meta(resolved_theme_id);
    let theme_btn = row()
        .key("btn-theme-dropdown")
        .role("button")
        .label(format!("Theme: {}", meta.short_name))
        .focusable(true)
        .focus_ring(2.0, 1.0, pal.accent)
        .px(10.0)
        .py(6.0)
        .gap(6.0)
        .center_y()
        .radius(7.0)
        .fill(if s.theme_dropdown_open {
            pal.bg_active
        } else {
            pal.bg_surface
        })
        .border(
            1.0,
            if s.theme_dropdown_open {
                pal.accent
            } else {
                pal.border_strong
            },
        )
        .hover(pal.bg_hover)
        .cursor(Cursor::Pointer)
        .child(svg_icon(&PALETTE, 14.0, pal.text_secondary))
        .child(
            text(meta.short_name)
                .font(kit.ty.small)
                .color(pal.text_primary),
        )
        .child(svg_icon(&CHEVRON_DOWN, 12.0, pal.text_muted))
        .on_press(|state: &mut AppState| {
            state.vault_switcher_open = false;
            state.context_menu = None;
            state.theme_dropdown_open = !state.theme_dropdown_open;
        });

    let mut header = row()
        .key("editor-header")
        .w_full()
        .h(54.0)
        .px(12.0)
        .gap(10.0)
        .center_y()
        .fill(pal.bg_app)
        .child(icon_button(
            "btn-toggle-sidebar",
            &SIDEBAR_LEFT,
            if s.sidebar_open {
                "Collapse sidebar"
            } else {
                "Expand sidebar"
            },
            pal,
            |state, _| {
                state.sidebar_open = !state.sidebar_open;
            },
        ))
        .child(title_col);

    let inspector_btn = el()
        .key("btn-toggle-inspector")
        .role("button")
        .label(if s.preferences.inspector_open {
            "Hide Backlinks panel"
        } else {
            "Show Backlinks panel"
        })
        .focusable(true)
        .focus_ring(2.0, 1.0, pal.accent)
        .padding(7.0)
        .radius(6.0)
        .fill(if s.preferences.inspector_open {
            pal.accent_subtle
        } else {
            Color::TRANSPARENT
        })
        .border(
            1.0,
            if s.preferences.inspector_open {
                pal.accent
            } else {
                Color::TRANSPARENT
            },
        )
        .hover(if s.preferences.inspector_open {
            pal.accent_subtle
        } else {
            pal.bg_hover
        })
        .cursor(Cursor::Pointer)
        .child(svg_icon(
            &PANEL_RIGHT,
            16.0,
            if s.preferences.inspector_open {
                pal.accent
            } else {
                pal.text_secondary
            },
        ))
        .on_press(|state: &mut AppState| {
            state.toggle_inspector();
        });

    if s.active_note.is_some() {
        header = header
            .child(mode_toggle(s.editor_mode, pal, kit))
            .child(el().w(1.0).h(22.0).fill(pal.border_subtle))
            .child(icon_text_button(
                "btn-attach",
                &PAPERCLIP,
                "Attach File",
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
            .child(icon_text_button(
                "btn-paste-image",
                &IMAGE,
                "Paste Image",
                pal,
                kit,
                false,
                false,
                |_, tx| {
                    tx.read_clipboard(|state: &mut AppState, content, tx| {
                        state.attach_clipboard_image(content, Some(tx));
                    });
                },
            ))
            .child(theme_btn)
            .child(icon_text_button(
                "btn-save-note",
                &SAVE,
                "Save",
                pal,
                kit,
                true,
                false,
                |state, tx| {
                    state.flush_save(Some(tx));
                },
            ))
            .child(inspector_btn);
    } else {
        header = header.child(theme_btn).child(inspector_btn);
    }

    header
}

fn mode_toggle(mode: EditorMode, pal: &CajueiroPalette, kit: &Kit) -> El {
    let segment = |key: &'static str, label: &'static str, target: EditorMode| -> El {
        let active = mode == target;
        el().key(key)
            .role("button")
            .label(label)
            .focusable(true)
            .focus_ring(2.0, 0.0, pal.accent)
            .px(10.0)
            .py(5.0)
            .radius(5.0)
            .fill(if active {
                pal.bg_surface
            } else {
                Color::TRANSPARENT
            })
            .border(
                1.0,
                if active {
                    pal.border_subtle
                } else {
                    Color::TRANSPARENT
                },
            )
            .hover(if active { pal.bg_surface } else { pal.bg_hover })
            .cursor(Cursor::Pointer)
            .child(
                text(label)
                    .font(if active {
                        kit.ty.ui_medium
                    } else {
                        kit.ty.small
                    })
                    .color(if active {
                        pal.text_primary
                    } else {
                        pal.text_muted
                    }),
            )
            .on_press(move |state: &mut AppState| {
                state.set_editor_mode(target);
            })
    };

    row()
        .key("editor-mode-toggle")
        .padding(3.0)
        .gap(2.0)
        .center_y()
        .radius(8.0)
        .fill(pal.bg_sidebar)
        .border(1.0, pal.border_subtle)
        .child(segment("btn-mode-source", "Source", EditorMode::Source))
        .child(segment("btn-mode-split", "Split", EditorMode::Split))
        .child(segment("btn-mode-preview", "Preview", EditorMode::Preview))
}

fn formatting_toolbar(pal: &CajueiroPalette, kit: &Kit) -> El {
    let text_btn =
        |key: &'static str, glyph: &'static str, label: &'static str, action: FormatAction| -> El {
            el().key(key)
                .role("button")
                .label(label)
                .focusable(true)
                .focus_ring(2.0, 0.0, pal.accent)
                .px(8.0)
                .py(4.0)
                .radius(5.0)
                .hover(pal.bg_hover)
                .cursor(Cursor::Pointer)
                .child(text(glyph).font(kit.ty.ui_medium).color(pal.text_secondary))
                .on_press(move |state: &mut AppState, tx: &mut Tx| {
                    state.apply_format_action(action, Some(tx));
                })
        };

    row()
        .key("formatting-toolbar")
        .w_full()
        .h(36.0)
        .px(14.0)
        .gap(4.0)
        .center_y()
        .fill(pal.bg_app)
        .child(text_btn("btn-fmt-bold", "B", "Bold", FormatAction::Bold))
        .child(text_btn(
            "btn-fmt-italic",
            "I",
            "Italic",
            FormatAction::Italic,
        ))
        .child(icon_button(
            "btn-fmt-code",
            &INLINE_CODE,
            "Inline code",
            pal,
            |state, tx| state.apply_format_action(FormatAction::InlineCode, Some(tx)),
        ))
        .child(el().w(1.0).h(16.0).mx(4.0).fill(pal.border_subtle))
        .child(icon_button(
            "btn-fmt-bullet",
            &LIST_BULLET,
            "Bullet list",
            pal,
            |state, tx| state.apply_format_action(FormatAction::BulletList, Some(tx)),
        ))
        .child(icon_button(
            "btn-fmt-ordered",
            &LIST_ORDERED,
            "Numbered list",
            pal,
            |state, tx| state.apply_format_action(FormatAction::OrderedList, Some(tx)),
        ))
        .child(icon_button(
            "btn-fmt-checklist",
            &CHECK_SQUARE,
            "Checklist",
            pal,
            |state, tx| state.apply_format_action(FormatAction::Checklist, Some(tx)),
        ))
        .child(el().w(1.0).h(16.0).mx(4.0).fill(pal.border_subtle))
        .child(icon_button(
            "btn-fmt-link",
            &LINK,
            "Insert link",
            pal,
            |state, tx| state.apply_format_action(FormatAction::Link, Some(tx)),
        ))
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
        .child(open_notes_mark(pal, kit, 44.0))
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
    let font = editor_text_style(&s.preferences, kit);
    col()
        .key("editor-source-scroll")
        .w_full()
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .padding(24.0)
        .child(
            text_input(&s.editor, font)
                .key("note-editor")
                .label("Note editor")
                .return_inserts_newline(true)
                .w_full()
                .min_h(420.0)
                .padding(18.0)
                .radius(10.0)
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

fn preview_editor(s: &AppState, pal: &CajueiroPalette, kit: &Kit, md_style: &MarkdownStyle) -> El {
    let images = s.loaded_images.clone();
    let preview_src = strip_frontmatter(&s.editor.text).to_string();
    let frontmatter_offset = s.editor.text.len().saturating_sub(preview_src.len());
    let link_meta: Rc<HashMap<String, PreviewLinkInfo>> = Rc::new(s.compute_preview_link_map());
    let link_meta_for_style = link_meta.clone();
    let link_meta_for_help = link_meta;
    let unresolved_color = pal.text_muted;
    let hover_accent = pal.accent;
    let link_rev = s.link_revision;

    col()
        .key("editor-preview-scroll")
        .w_full()
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .padding(28.0)
        .child(
            Markdown::new(preview_src)
                .key("note-preview")
                .style(md_style.clone())
                .images(move |src| images.get(src).cloned())
                .text_links(link_rev, |run: &str| {
                    extract_wikilink_runs(run)
                        .into_iter()
                        .map(|m| {
                            let url = format!("{WIKILINK_URL_PREFIX}{}", m.target_with_heading);
                            TextLink::new(m.start..m.end, url).text(m.display_label)
                        })
                        .collect()
                })
                .link_style(move |url| {
                    let info = link_meta_for_style.get(url)?;
                    if !info.is_resolved {
                        Some((
                            Span::new(0, 0).color(unresolved_color),
                            LinkPaint::new().color(hover_accent),
                        ))
                    } else {
                        None
                    }
                })
                .link_help(move |url| link_meta_for_help.get(url).map(|info| info.tooltip.clone()))
                .link_help_key(link_rev)
                .on_link_tx(|state: &mut AppState, url, tx| {
                    state.follow_preview_link(url, Some(tx));
                })
                .on_task(move |state: &mut AppState, _block_key, offset, checked| {
                    state.toggle_task_at(frontmatter_offset + offset, checked);
                })
                .build(kit),
        )
}

fn split_editor(s: &AppState, pal: &CajueiroPalette, kit: &Kit, md_style: &MarkdownStyle) -> El {
    row()
        .key("editor-split-view")
        .w_full()
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .child(
            el().grow(1.0)
                .min_w(0.0)
                .h_full()
                .min_h(0.0)
                .child(source_editor(s, pal, kit)),
        )
        .child(el().w(1.0).h_full().fill(pal.border_subtle))
        .child(
            el().grow(1.0)
                .min_w(0.0)
                .h_full()
                .min_h(0.0)
                .child(preview_editor(s, pal, kit, md_style)),
        )
}

fn tags_bar(tags: &[String], pal: &CajueiroPalette, kit: &Kit) -> El {
    let mut pills = row().gap(8.0).flex_wrap().center_y().w_full();
    for tag in tags {
        let query_tag = tag.clone();
        pills = pills.child(
            el().key(format!("tag-chip-{tag}"))
                .role("button")
                .label(format!("Filter by #{tag}"))
                .focusable(true)
                .focus_ring(2.0, 0.0, pal.accent)
                .px(10.0)
                .py(4.0)
                .radius(12.0)
                .fill(pal.bg_code)
                .border(1.0, pal.border_subtle)
                .hover(pal.bg_hover)
                .cursor(Cursor::Pointer)
                .child(
                    text(format!("#{tag}"))
                        .font(kit.ty.small)
                        .color(pal.text_secondary),
                )
                .on_press(move |state: &mut AppState, tx: &mut Tx| {
                    state.open_quick_switcher_with_query(&format!("#{query_tag} "), Some(tx));
                }),
        );
    }

    el().key("tags-bar")
        .w_full()
        .px(24.0)
        .pb(16.0)
        .pt(4.0)
        .child(
            el().w_full()
                .px(12.0)
                .py(8.0)
                .radius(10.0)
                .fill(pal.bg_sidebar)
                .border(1.0, pal.border_subtle)
                .child(pills),
        )
}

pub fn render_theme_popover(
    resolved_theme_id: ThemeId,
    has_active_note: bool,
    pal: &CajueiroPalette,
    kit: &Kit,
) -> El {
    let mut list = col()
        .key("theme-popover")
        .role("menu")
        .label("Themes")
        .w(292.0)
        .padding(8.0)
        .gap(2.0)
        .radius(12.0)
        .fill(pal.bg_surface)
        .border(1.0, pal.border_strong)
        .child(
            el().px(8.0)
                .py(4.0)
                .child(text("THEMES").font(kit.ty.small).color(pal.text_muted)),
        );

    for meta in ALL_THEMES {
        let is_active = meta.id == resolved_theme_id;
        let id = meta.id;
        let item = row()
            .key(format!("theme-option-{}", id.key_slug()))
            .role("menuitem")
            .label(meta.name)
            .focusable(true)
            .focus_ring(2.0, 0.0, pal.accent)
            .w_full()
            .px(8.0)
            .py(7.0)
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
            .child(el().w(14.0).center().child(if is_active {
                svg_icon(&CHECK, 13.0, pal.accent)
            } else {
                el().w(13.0).h(13.0)
            }))
            .child(svg_icon(
                crate::ui::icons::theme_icon(id),
                14.0,
                if is_active {
                    pal.accent
                } else {
                    pal.text_secondary
                },
            ))
            .child(
                text(meta.name)
                    .font(if is_active {
                        kit.ty.ui_medium
                    } else {
                        kit.ty.small
                    })
                    .color(pal.text_primary)
                    .grow(1.0),
            )
            .child(swatch_dots(meta.swatches, 10.0, pal.border_strong))
            .on_press(move |state: &mut AppState, tx: &mut Tx| {
                state.select_theme(id, Some(tx));
            });
        list = list.child(item);
    }

    let right_offset = if has_active_note { 88.0 } else { 12.0 };
    el().key("theme-popover-backdrop")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(Color::TRANSPARENT)
        .on_press(|state: &mut AppState| {
            state.theme_dropdown_open = false;
        })
        .child(
            el().pin(None, Some(56.0), Some(right_offset), None)
                .child(list),
        )
}
