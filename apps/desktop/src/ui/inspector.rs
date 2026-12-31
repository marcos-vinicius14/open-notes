use open_notes_core::index::TagTreeNode;
use rune::{col, el, row, text, Color, Cursor, El, ScrollSpec, Tx};
use rune_kit::Kit;

use crate::state::AppState;
use crate::theme::CajueiroPalette;
use crate::ui::icons::{svg_icon, CHEVRON_DOWN, CHEVRON_RIGHT, FILE_TEXT, HASH, LINK};

pub fn inspector_panel(s: &AppState, pal: &CajueiroPalette, kit: &Kit) -> El {
    let mut content = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .padding(12.0)
        .gap(16.0);

    if s.active_note.is_some() && !s.active_properties.is_empty() {
        content = content
            .child(properties_section(s, pal, kit))
            .child(el().w_full().h(1.0).fill(pal.border_subtle));
    }

    content = content
        .child(backlinks_section(s, pal, kit))
        .child(el().w_full().h(1.0).fill(pal.border_subtle))
        .child(tags_section(s, pal, kit));

    col()
        .key("inspector-panel")
        .label("Inspector panel")
        .w(280.0)
        .h_full()
        .fill(pal.bg_sidebar)
        .child(
            row()
                .w_full()
                .h(54.0)
                .px(14.0)
                .center_y()
                .child(text("INSPECTOR").font(kit.ty.small).color(pal.text_muted)),
        )
        .child(el().w_full().h(1.0).fill(pal.border_subtle))
        .child(content)
}

fn properties_section(s: &AppState, pal: &CajueiroPalette, kit: &Kit) -> El {
    let mut list = col().w_full().gap(6.0);
    for prop in &s.active_properties {
        let formatted_val = prop.values.join(", ");
        list = list.child(
            row()
                .key(format!("inspector-prop-{}", prop.key))
                .w_full()
                .px(8.0)
                .py(5.0)
                .gap(8.0)
                .radius(6.0)
                .fill(pal.bg_surface)
                .border(1.0, pal.border_subtle)
                .child(
                    text(prop.key.clone())
                        .font(kit.ty.small)
                        .color(pal.text_muted),
                )
                .child(el().grow(1.0))
                .child(
                    text(formatted_val)
                        .font(kit.ty.small)
                        .color(pal.text_primary),
                ),
        );
    }

    col()
        .key("inspector-frontmatter")
        .w_full()
        .gap(8.0)
        .child(text("FRONTMATTER").font(kit.ty.small).color(pal.text_muted))
        .child(list)
}

fn backlinks_section(s: &AppState, pal: &CajueiroPalette, kit: &Kit) -> El {
    let total_refs: usize = s.active_backlinks.iter().map(|g| g.count).sum();
    let header = row()
        .w_full()
        .gap(6.0)
        .center_y()
        .child(svg_icon(&LINK, 13.0, pal.text_muted))
        .child(
            text("BACKLINKS")
                .font(kit.ty.small)
                .color(pal.text_muted)
                .grow(1.0),
        )
        .child(
            el().px(6.0).py(1.0).radius(10.0).fill(pal.bg_code).child(
                text(total_refs.to_string())
                    .key("inspector-backlinks-total")
                    .font(kit.ty.small)
                    .color(pal.text_secondary),
            ),
        );

    let mut body = col().w_full().gap(8.0);
    if s.active_note.is_none() {
        body = body.child(
            text("Open a Note to view its Backlinks.")
                .key("inspector-backlinks-empty")
                .font(kit.ty.small)
                .color(pal.text_muted),
        );
    } else if s.active_backlinks.is_empty() {
        body = body.child(
            text("No Backlinks found.")
                .key("inspector-backlinks-empty")
                .font(kit.ty.small)
                .color(pal.text_muted),
        );
    } else {
        for group in &s.active_backlinks {
            let nav_path = group.source_path.clone();
            let mut card = col()
                .w_full()
                .padding(8.0)
                .gap(6.0)
                .radius(8.0)
                .fill(pal.bg_surface)
                .border(1.0, pal.border_subtle)
                .child(
                    row()
                        .key(format!("backlink-group-{}", group.source_path))
                        .role("button")
                        .label(format!("Open Backlink {}", group.source_title))
                        .focusable(true)
                        .focus_ring(2.0, 0.0, pal.accent)
                        .w_full()
                        .px(4.0)
                        .py(3.0)
                        .gap(6.0)
                        .center_y()
                        .radius(5.0)
                        .hover(pal.bg_hover)
                        .cursor(Cursor::Pointer)
                        .child(svg_icon(&FILE_TEXT, 13.0, pal.accent))
                        .child(
                            text(group.source_title.clone())
                                .font(kit.ty.ui_medium)
                                .color(pal.text_primary)
                                .grow(1.0),
                        )
                        .child(
                            el().px(6.0).py(1.0).radius(8.0).fill(pal.bg_code).child(
                                text(group.count.to_string())
                                    .key(format!("backlink-count-{}", group.source_path))
                                    .font(kit.ty.small)
                                    .color(pal.text_secondary),
                            ),
                        )
                        .on_press(move |state: &mut AppState, tx: &mut Tx| {
                            state.select_note(&nav_path, Some(tx));
                        }),
                );

            for (idx, occ) in group.occurrences.iter().enumerate() {
                let snip_nav_path = group.source_path.clone();
                card = card.child(
                    el().key(format!("backlink-snippet-{}-{idx}", group.source_path))
                        .role("button")
                        .label(format!("Jump to {} reference", group.source_title))
                        .focusable(true)
                        .focus_ring(2.0, 0.0, pal.accent)
                        .w_full()
                        .px(6.0)
                        .py(4.0)
                        .radius(5.0)
                        .fill(pal.bg_app)
                        .hover(pal.bg_hover)
                        .cursor(Cursor::Pointer)
                        .child(
                            text(occ.snippet.clone())
                                .font(kit.ty.small)
                                .color(pal.text_secondary),
                        )
                        .on_press(move |state: &mut AppState, tx: &mut Tx| {
                            state.select_note(&snip_nav_path, Some(tx));
                        }),
                );
            }

            body = body.child(card);
        }
    }

    col()
        .key("inspector-backlinks")
        .w_full()
        .gap(8.0)
        .child(header)
        .child(body)
}

fn tags_section(s: &AppState, pal: &CajueiroPalette, kit: &Kit) -> El {
    let header = row()
        .w_full()
        .gap(6.0)
        .center_y()
        .child(svg_icon(&HASH, 13.0, pal.text_muted))
        .child(
            text("TAGS")
                .font(kit.ty.small)
                .color(pal.text_muted)
                .grow(1.0),
        );

    let mut body = col().w_full().gap(2.0);
    if s.vault_tags.is_empty() {
        body = body.child(
            text("No Tags in this Vault.")
                .key("inspector-tags-empty")
                .font(kit.ty.small)
                .color(pal.text_muted),
        );
    } else {
        for node in &s.vault_tags {
            body = append_tag_node(body, node, 0, s, pal, kit);
        }
    }

    col()
        .key("inspector-tags")
        .w_full()
        .gap(8.0)
        .child(header)
        .child(body)
}

fn append_tag_node(
    mut container: El,
    node: &TagTreeNode,
    depth: usize,
    s: &AppState,
    pal: &CajueiroPalette,
    kit: &Kit,
) -> El {
    let has_children = !node.children.is_empty();
    let is_expanded = !s.collapsed_tag_nodes.contains(&node.full_tag);
    let indent = (depth as f32) * 14.0;

    let toggle_el = if has_children {
        let toggle_key = node.full_tag.clone();
        el().key(format!("inspector-tag-toggle-{}", node.full_tag))
            .role("button")
            .label(format!("Toggle tag {}", node.full_tag))
            .focusable(true)
            .focus_ring(2.0, 0.0, pal.accent)
            .w(18.0)
            .h(18.0)
            .center()
            .radius(4.0)
            .hover(pal.bg_hover)
            .cursor(Cursor::Pointer)
            .child(svg_icon(
                if is_expanded {
                    &CHEVRON_DOWN
                } else {
                    &CHEVRON_RIGHT
                },
                12.0,
                pal.text_muted,
            ))
            .on_press(move |state: &mut AppState| {
                state.toggle_tag_node(&toggle_key);
            })
    } else {
        el().w(18.0).h(18.0)
    };

    let filter_tag = node.full_tag.clone();
    let tag_btn = row()
        .key(format!("inspector-tag-{}", node.full_tag))
        .role("button")
        .label(format!("Filter by #{}", node.full_tag))
        .focusable(true)
        .focus_ring(2.0, 0.0, pal.accent)
        .grow(1.0)
        .min_w(0.0)
        .px(6.0)
        .py(4.0)
        .gap(6.0)
        .center_y()
        .radius(6.0)
        .fill(Color::TRANSPARENT)
        .hover(pal.bg_hover)
        .cursor(Cursor::Pointer)
        .child(
            text(format!("#{}", node.name))
                .font(kit.ty.small)
                .color(pal.text_primary)
                .grow(1.0),
        )
        .child(
            el().px(6.0).py(1.0).radius(8.0).fill(pal.bg_code).child(
                text(node.note_count.to_string())
                    .key(format!("inspector-tag-count-{}", node.full_tag))
                    .font(kit.ty.small)
                    .color(pal.text_secondary),
            ),
        )
        .on_press(move |state: &mut AppState, tx: &mut Tx| {
            state.open_quick_switcher_with_query(&format!("#{filter_tag} "), Some(tx));
        });

    let line = row()
        .w_full()
        .pl(indent)
        .gap(2.0)
        .center_y()
        .child(toggle_el)
        .child(tag_btn);

    container = container.child(line);

    if has_children && is_expanded {
        for child in &node.children {
            container = append_tag_node(container, child, depth + 1, s, pal, kit);
        }
    }

    container
}
