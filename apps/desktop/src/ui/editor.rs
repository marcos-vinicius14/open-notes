use std::collections::HashMap;
use std::rc::Rc;

use open_notes_core::markdown::NotePropertyEntry;
use rune::{
    col, el, row, text, text_input, Color, Cursor, El, FileDialogOptions, Image, InputPress,
    ScrollSpec, Tx,
};
use rune_kit::{Kit, Markdown, MarkdownStyle};

use crate::config::ThemeId;
use crate::live_preview::{InlineWidgetSpec, InteractiveTarget, LivePreviewPlan};
use crate::markdown_utils::{extract_tags, FormatAction};
use crate::state::{AppState, EditorMode, SaveStatus};
use crate::theme::{editor_text_style, theme_meta, CajueiroPalette, ALL_THEMES};
use crate::ui::icons::{
    svg_icon, CHECK, CHECK_SQUARE, CHEVRON_DOWN, IMAGE, INLINE_CODE, LINK, LIST_BULLET,
    LIST_ORDERED, PALETTE, PANEL_RIGHT, PAPERCLIP, SAVE, SIDEBAR_LEFT,
};
use crate::ui::widgets::{
    button, error_banner, icon_button, icon_text_button, open_notes_mark, swatch_dots,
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

    if let Some(banner) = error_banner(s, pal, kit) {
        pane = pane.child(banner);
    }

    if s.active_note.is_some() {
        pane = pane
            .child(formatting_toolbar(pal, kit))
            .child(el().w_full().h(1.0).fill(pal.border_subtle));
    }

    let body = match &s.active_note {
        None => empty_editor_state(s, pal, kit),
        Some(_) => match s.editor_mode {
            EditorMode::LivePreview => {
                live_preview_editor(s, resolved_theme_id, pal, kit, md_style)
            }
            EditorMode::Source => source_editor(s, pal, kit),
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
        let status_color = match s.save_status {
            SaveStatus::Saved => pal.leaf,
            SaveStatus::Unsaved | SaveStatus::Saving => pal.sun,
            SaveStatus::Error => pal.text_error,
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

fn base_note_editor(s: &AppState, pal: &CajueiroPalette, kit: &Kit) -> El {
    let font = editor_text_style(&s.preferences, kit);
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
        .on_input_selection(|state: &mut AppState, _tx| {
            state.on_editor_selection_change();
        })
        .on_focus_change(|state: &mut AppState, focused, _tx| {
            state.on_editor_focus_change(focused);
        })
        .on_paste_content(|state: &mut AppState, content, tx| {
            if content.image().is_some() {
                state.attach_clipboard_image(content, Some(tx));
            }
        })
}

fn source_editor(s: &AppState, pal: &CajueiroPalette, kit: &Kit) -> El {
    col()
        .key("editor-source-scroll")
        .w_full()
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .padding(24.0)
        .child(base_note_editor(s, pal, kit))
}

fn live_preview_editor(
    s: &AppState,
    resolved_theme_id: ThemeId,
    pal: &CajueiroPalette,
    kit: &Kit,
    md_style: &MarkdownStyle,
) -> El {
    let plan = s.live_preview_plan(resolved_theme_id, pal);
    let plan_for_press = Rc::clone(&plan);

    let mut editor = base_note_editor(s, pal, kit)
        .spans(plan.spans.clone())
        .conceal(plan.conceal.clone())
        .replace_ranges(plan.replacements.clone())
        .strikes(plan.strikes.clone())
        .line_fills(plan.line_fills.clone())
        .text_highlights(plan.highlights.clone())
        .on_input_press(move |state: &mut AppState, press, tx| {
            handle_live_preview_press(state, &plan_for_press, press, tx)
        });

    for widget in &plan.widgets {
        match widget {
            InlineWidgetSpec::FrontmatterCard {
                at,
                properties,
                tags,
                raw_line_count,
            } => {
                editor = editor.line_widget_auto(
                    *at,
                    frontmatter_card_widget(properties, tags, *raw_line_count, pal, kit),
                );
            }
            InlineWidgetSpec::FrontmatterCollapseBar { at } => {
                editor = editor.line_widget_auto(*at, frontmatter_collapse_bar(pal, kit));
            }
            InlineWidgetSpec::ImagePreview {
                at,
                index,
                alt,
                src,
            } => {
                editor = editor.line_widget_auto(
                    *at,
                    inline_image_widget(*index, alt, src, *at, &s.loaded_images, pal, kit),
                );
            }
            InlineWidgetSpec::GfmTable {
                at,
                index,
                raw_markdown,
            } => {
                editor = editor.line_widget_auto(
                    *at,
                    inline_gfm_table_widget(*index, raw_markdown, *at, pal, kit, md_style),
                );
            }
            InlineWidgetSpec::HorizontalRule { at, index } => {
                editor = editor.line_widget_auto(*at, inline_hr_widget(*index, pal));
            }
        }
    }

    col()
        .key("editor-live-scroll")
        .w_full()
        .grow(1.0)
        .min_w(0.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .padding(24.0)
        .child(editor)
}

fn handle_live_preview_press(
    state: &mut AppState,
    plan: &LivePreviewPlan,
    press: &InputPress,
    tx: &mut Tx,
) -> bool {
    if press.mods().shift {
        return false;
    }
    match plan.hit_test(&state.editor.text, press.glyph_offset(), press.offset()) {
        Some(InteractiveTarget::Checkbox {
            marker_offset,
            checked,
            ..
        }) => {
            state.toggle_task_at(*marker_offset, !checked);
            true
        }
        Some(InteractiveTarget::Link { url, .. }) => {
            state.follow_preview_link(url, Some(tx));
            true
        }
        None => false,
    }
}

fn frontmatter_card_widget(
    properties: &[NotePropertyEntry],
    tags: &[String],
    raw_line_count: usize,
    pal: &CajueiroPalette,
    kit: &Kit,
) -> El {
    let mut summary_parts: Vec<String> = Vec::new();
    for prop in properties.iter().take(4) {
        let val = prop.values.join(", ");
        summary_parts.push(format!("{}: {}", prop.key, val));
    }
    if !tags.is_empty() {
        let tag_str = tags
            .iter()
            .take(4)
            .map(|t| format!("#{t}"))
            .collect::<Vec<_>>()
            .join(" ");
        summary_parts.push(tag_str);
    }
    let summary_text = if summary_parts.is_empty() {
        format!("{raw_line_count} YAML lines")
    } else {
        summary_parts.join(" · ")
    };

    col()
        .key("frontmatter-card")
        .role("button")
        .label("Expand Frontmatter")
        .focusable(true)
        .focus_ring(2.0, 0.0, pal.accent)
        .w_full()
        .px(12.0)
        .py(8.0)
        .mb(8.0)
        .gap(4.0)
        .radius(8.0)
        .fill(pal.bg_sidebar)
        .border(1.0, pal.border_subtle)
        .hover(pal.bg_hover)
        .cursor(Cursor::Pointer)
        .child(
            row()
                .w_full()
                .center_y()
                .gap(8.0)
                .child(
                    text("FRONTMATTER")
                        .font(kit.ty.small)
                        .color(pal.text_muted)
                        .grow(1.0),
                )
                .child(text("Edit YAML").font(kit.ty.small).color(pal.accent)),
        )
        .child(
            text(summary_text)
                .font(kit.ty.small)
                .color(pal.text_secondary)
                .wrap(),
        )
        .on_press(|state: &mut AppState, tx: &mut Tx| {
            state.expand_frontmatter(Some(tx));
        })
}

fn frontmatter_collapse_bar(pal: &CajueiroPalette, kit: &Kit) -> El {
    row().w_full().pt(4.0).pb(6.0).child(el().grow(1.0)).child(
        el().key("btn-collapse-frontmatter")
            .role("button")
            .label("Collapse Frontmatter")
            .focusable(true)
            .focus_ring(2.0, 0.0, pal.accent)
            .px(8.0)
            .py(3.0)
            .radius(5.0)
            .fill(pal.bg_sidebar)
            .border(1.0, pal.border_subtle)
            .hover(pal.bg_hover)
            .cursor(Cursor::Pointer)
            .child(
                text("Collapse Frontmatter")
                    .font(kit.ty.small)
                    .color(pal.text_secondary),
            )
            .on_press(|state: &mut AppState| {
                state.collapse_frontmatter();
            }),
    )
}

fn inline_image_widget(
    index: usize,
    alt: &str,
    src: &str,
    at: usize,
    loaded_images: &HashMap<String, Image>,
    pal: &CajueiroPalette,
    kit: &Kit,
) -> El {
    let label = if alt.is_empty() {
        src.to_string()
    } else {
        alt.to_string()
    };
    let ready = loaded_images
        .get(src)
        .filter(|img| img.is_ready() && img.error().is_none())
        .and_then(|img| img.size().map(|sz| (sz, img)));

    let content = if let Some(([w, h], picture)) = ready {
        let display_w = (w as f32).clamp(24.0, 720.0);
        let display_h = if w > 0 && h > 0 {
            let ratio = h as f32 / w as f32;
            (display_w * ratio).clamp(24.0, 420.0)
        } else {
            24.0
        };
        let mut inner = col().gap(4.0).child(
            el().w(display_w)
                .h(display_h)
                .pixels(picture.pixels())
                .radius(6.0),
        );
        if !alt.is_empty() {
            inner = inner.child(
                text(alt.to_string())
                    .font(kit.ty.small)
                    .color(pal.text_muted),
            );
        }
        inner
    } else {
        row()
            .gap(8.0)
            .center_y()
            .px(10.0)
            .py(6.0)
            .radius(6.0)
            .fill(pal.bg_sidebar)
            .border(1.0, pal.border_subtle)
            .child(svg_icon(&IMAGE, 14.0, pal.text_muted))
            .child(
                text(format!("{label} ({src})"))
                    .font(kit.ty.small)
                    .color(pal.text_secondary),
            )
    };

    el().key(format!("live-image-{index}"))
        .role("image")
        .label(label)
        .focusable(true)
        .focus_ring(2.0, 0.0, pal.accent)
        .w_full()
        .py(6.0)
        .cursor(Cursor::Pointer)
        .child(content)
        .on_press(move |state: &mut AppState, tx: &mut Tx| {
            state.focus_editor_at_offset(at, Some(tx));
        })
}

fn inline_gfm_table_widget(
    index: usize,
    raw_markdown: &str,
    at: usize,
    pal: &CajueiroPalette,
    kit: &Kit,
    md_style: &MarkdownStyle,
) -> El {
    el().key(format!("live-table-{index}"))
        .role("button")
        .label("Edit Markdown table")
        .focusable(true)
        .focus_ring(2.0, 0.0, pal.accent)
        .w_full()
        .py(6.0)
        .px(4.0)
        .radius(6.0)
        .hover(pal.bg_hover)
        .cursor(Cursor::Pointer)
        .child(
            Markdown::new(raw_markdown.to_string())
                .key(format!("live-table-md-{index}"))
                .style(md_style.clone())
                .build(kit),
        )
        .on_press(move |state: &mut AppState, tx: &mut Tx| {
            state.focus_editor_at_offset(at, Some(tx));
        })
}

fn inline_hr_widget(index: usize, pal: &CajueiroPalette) -> El {
    el().key(format!("live-hr-{index}"))
        .w_full()
        .py(8.0)
        .child(el().w_full().h(1.0).fill(pal.border_subtle))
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
