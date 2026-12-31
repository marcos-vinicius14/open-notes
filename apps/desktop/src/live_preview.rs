use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::ops::{Range, RangeInclusive};
use std::rc::Rc;

use open_notes_core::markdown::{
    clean_tag, is_external_url, parse_frontmatter, parse_wikilink_inner, split_frontmatter,
    NotePropertyEntry,
};
use rune::{Color, LineFill, Span, TextHighlight};

use crate::config::{AccentColor, ThemeId};
use crate::state::{PreviewLinkInfo, WIKILINK_URL_PREFIX};
use crate::theme::CajueiroPalette;

#[derive(Clone, Debug)]
pub struct LivePreviewInput<'a> {
    pub text: &'a str,
    pub selection: Range<usize>,
    pub editor_focused: bool,
    pub frontmatter_expanded: bool,
    pub base_font_size: f32,
    pub palette: CajueiroPalette,
    pub link_map: &'a HashMap<String, PreviewLinkInfo>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InlineWidgetSpec {
    FrontmatterCard {
        at: usize,
        properties: Vec<NotePropertyEntry>,
        tags: Vec<String>,
        raw_line_count: usize,
    },
    FrontmatterCollapseBar {
        at: usize,
    },
    ImagePreview {
        at: usize,
        index: usize,
        alt: String,
        src: String,
    },
    GfmTable {
        at: usize,
        index: usize,
        raw_markdown: String,
    },
    HorizontalRule {
        at: usize,
        index: usize,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InteractiveTarget {
    Checkbox {
        hit_range: Range<usize>,
        marker_offset: usize,
        checked: bool,
    },
    Link {
        hit_range: Range<usize>,
        url: String,
    },
}

#[derive(Clone, Debug, Default)]
pub struct LivePreviewPlan {
    pub spans: Vec<Span>,
    pub conceal: Vec<Range<usize>>,
    pub replacements: Vec<(Range<usize>, String)>,
    pub strikes: Vec<(usize, usize, Option<Color>)>,
    pub line_fills: Vec<LineFill>,
    pub highlights: Vec<TextHighlight>,
    pub widgets: Vec<InlineWidgetSpec>,
    pub interactive_targets: Vec<InteractiveTarget>,
    pub frontmatter_range: Option<Range<usize>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LivePreviewCacheKey {
    pub editor_revision: u64,
    pub text_len: usize,
    pub selection: Range<usize>,
    pub editor_focused: bool,
    pub frontmatter_expanded: bool,
    pub link_revision: u64,
    pub theme_id: ThemeId,
    pub accent: AccentColor,
    pub font_size: u16,
}

#[derive(Default)]
pub struct LivePreviewCache {
    entry: RefCell<Option<(LivePreviewCacheKey, Rc<LivePreviewPlan>)>>,
}

impl LivePreviewCache {
    pub fn get_or_build(
        &self,
        key: LivePreviewCacheKey,
        build: impl FnOnce() -> LivePreviewPlan,
    ) -> Rc<LivePreviewPlan> {
        if let Some((cached_key, cached_plan)) = self.entry.borrow().as_ref() {
            if *cached_key == key {
                return Rc::clone(cached_plan);
            }
        }
        let plan = Rc::new(build());
        *self.entry.borrow_mut() = Some((key, Rc::clone(&plan)));
        plan
    }
}

impl LivePreviewPlan {
    /// Resolves a primary click inside `text_input` (authored byte offsets from `InputPress`)
    /// to an interactive checkbox or inactive link target.
    pub fn hit_test(
        &self,
        text: &str,
        glyph_offset: Option<usize>,
        caret_offset: Option<usize>,
    ) -> Option<&InteractiveTarget> {
        if let Some(off) = glyph_offset {
            for target in &self.interactive_targets {
                let range = match target {
                    InteractiveTarget::Checkbox { hit_range, .. }
                    | InteractiveTarget::Link { hit_range, .. } => hit_range,
                };
                if range.contains(&off) {
                    return Some(target);
                }
            }
        }

        // Rune returns `glyph_offset = None` on whitespace clusters (such as the space between
        // words in a multi-word link label like "New Concept"). Allow a strict interior caret hit
        // on whitespace inside an inactive link range so clicking anywhere across the label works.
        if glyph_offset.is_none() {
            if let Some(off) = caret_offset {
                let bytes = text.as_bytes();
                for target in &self.interactive_targets {
                    if let InteractiveTarget::Link { hit_range, .. } = target {
                        if hit_range.start < off && off < hit_range.end {
                            let on_space = bytes.get(off).is_some_and(u8::is_ascii_whitespace)
                                || off
                                    .checked_sub(1)
                                    .and_then(|p| bytes.get(p))
                                    .is_some_and(u8::is_ascii_whitespace);
                            if on_space {
                                return Some(target);
                            }
                        }
                    }
                }
            }
        }

        None
    }
}

#[derive(Clone, Copy, Debug)]
struct LineSpan {
    start: usize,
    content_end: usize,
    end: usize,
}

struct BuildState<'a> {
    text: &'a str,
    pal: CajueiroPalette,
    base_font_size: f32,
    link_map: &'a HashMap<String, PreviewLinkInfo>,
    plan: LivePreviewPlan,
    used_highlight_keys: HashSet<String>,
    checkbox_count: usize,
    image_count: usize,
    table_count: usize,
    hr_count: usize,
}

impl<'a> BuildState<'a> {
    fn unique_highlight_key(&mut self, base: &str) -> String {
        if self.used_highlight_keys.insert(base.to_string()) {
            return base.to_string();
        }
        let mut n = 2usize;
        loop {
            let candidate = format!("{base}#{n}");
            if self.used_highlight_keys.insert(candidate.clone()) {
                return candidate;
            }
            n += 1;
        }
    }

    fn push_span(&mut self, span: Span) {
        if span.start < span.end && (span.end as usize) <= self.text.len() {
            self.plan.spans.push(span);
        }
    }

    fn push_conceal(&mut self, range: Range<usize>) {
        if range.start < range.end
            && range.end <= self.text.len()
            && self.text.is_char_boundary(range.start)
            && self.text.is_char_boundary(range.end)
        {
            self.plan.conceal.push(range);
        }
    }

    fn push_replace(&mut self, range: Range<usize>, replacement: impl Into<String>) {
        if range.start < range.end
            && range.end <= self.text.len()
            && self.text.is_char_boundary(range.start)
            && self.text.is_char_boundary(range.end)
        {
            self.plan.replacements.push((range, replacement.into()));
        }
    }

    fn push_strike(&mut self, start: usize, end: usize, color: Option<Color>) {
        if start < end && end <= self.text.len() {
            self.plan.strikes.push((start, end, color));
        }
    }
}

pub fn build_live_preview(input: &LivePreviewInput<'_>) -> LivePreviewPlan {
    let text = input.text;
    let mut state = BuildState {
        text,
        pal: input.palette,
        base_font_size: input.base_font_size,
        link_map: input.link_map,
        plan: LivePreviewPlan::default(),
        used_highlight_keys: HashSet::new(),
        checkbox_count: 0,
        image_count: 0,
        table_count: 0,
        hr_count: 0,
    };

    if text.is_empty() {
        return state.plan;
    }

    let lines = split_lines(text);
    let real_line_count = if text.ends_with('\n') {
        lines.len().saturating_sub(1)
    } else {
        lines.len()
    };

    let active_lines = compute_active_lines(text, &lines, &input.selection, input.editor_focused);

    let mut idx = 0usize;

    // 1. Leading YAML Frontmatter block
    if let (Some(_raw_yaml), body) = split_frontmatter(text) {
        let fm_total_end = text.len().saturating_sub(body.len());
        let fm_last_line = lines[..real_line_count]
            .iter()
            .position(|l| l.end >= fm_total_end)
            .unwrap_or_else(|| real_line_count.saturating_sub(1));
        let fm_content_end = lines[fm_last_line].content_end;
        state.plan.frontmatter_range = Some(0..fm_total_end);

        let is_expanded =
            input.frontmatter_expanded || range_intersects(active_lines.as_ref(), 0..=fm_last_line);
        if !is_expanded {
            state.push_conceal(0..fm_content_end);
            let parsed = parse_frontmatter(text);
            state.plan.widgets.push(InlineWidgetSpec::FrontmatterCard {
                at: 0,
                properties: parsed.properties,
                tags: parsed.tags,
                raw_line_count: fm_last_line + 1,
            });
        } else {
            decorate_expanded_frontmatter(&mut state, &lines[..=fm_last_line]);
            state
                .plan
                .widgets
                .push(InlineWidgetSpec::FrontmatterCollapseBar { at: fm_content_end });
        }
        idx = fm_last_line + 1;
    }

    // 2. Main Markdown body
    while idx < real_line_count {
        let line = lines[idx];
        let line_str = &text[line.start..line.content_end];

        // 2a. Fenced code block (``` or ~~~)
        if let Some((fence_ch, fence_len)) = detect_opening_fence(line_str) {
            let mut close_idx = real_line_count.saturating_sub(1);
            let mut has_closing_fence = false;
            for (cand_idx, cand) in lines.iter().enumerate().take(real_line_count).skip(idx + 1) {
                let cand_str = &text[cand.start..cand.content_end];
                if is_closing_fence(cand_str, fence_ch, fence_len) {
                    close_idx = cand_idx;
                    has_closing_fence = true;
                    break;
                }
            }
            let is_active = range_intersects(active_lines.as_ref(), idx..=close_idx);
            decorate_code_fence(
                &mut state,
                &lines,
                idx,
                close_idx,
                has_closing_fence,
                is_active,
            );
            idx = close_idx + 1;
            continue;
        }

        // 2b. GFM Table
        if idx + 1 < real_line_count && is_gfm_table_start(text, &lines, idx) {
            let mut end_idx = idx + 1;
            while end_idx + 1 < real_line_count {
                let next = lines[end_idx + 1];
                let next_str = &text[next.start..next.content_end];
                if next_str.trim().is_empty() || !next_str.contains('|') {
                    break;
                }
                end_idx += 1;
            }
            let is_active = range_intersects(active_lines.as_ref(), idx..=end_idx);
            decorate_gfm_table(&mut state, &lines, idx, end_idx, is_active);
            idx = end_idx + 1;
            continue;
        }

        // 2c. Single-line structures
        let line_active = range_intersects(active_lines.as_ref(), idx..=idx);
        decorate_line(&mut state, line, line_active);
        idx += 1;
    }

    state.plan
}

fn split_lines(text: &str) -> Vec<LineSpan> {
    let mut out = Vec::new();
    let mut offset = 0usize;
    for raw in text.split_inclusive('\n') {
        let end = offset + raw.len();
        let content = raw.trim_end_matches(['\r', '\n']);
        let content_end = offset + content.len();
        out.push(LineSpan {
            start: offset,
            content_end,
            end,
        });
        offset = end;
    }
    if text.is_empty() || text.ends_with('\n') {
        out.push(LineSpan {
            start: text.len(),
            content_end: text.len(),
            end: text.len(),
        });
    }
    out
}

fn line_index_at(lines: &[LineSpan], offset: usize) -> usize {
    if lines.is_empty() {
        return 0;
    }
    match lines.binary_search_by(|l| {
        if offset < l.start {
            std::cmp::Ordering::Greater
        } else if offset >= l.end && l.start < l.end {
            std::cmp::Ordering::Less
        } else {
            std::cmp::Ordering::Equal
        }
    }) {
        Ok(i) => i,
        Err(i) => i.min(lines.len() - 1),
    }
}

fn compute_active_lines(
    text: &str,
    lines: &[LineSpan],
    selection: &Range<usize>,
    editor_focused: bool,
) -> Option<RangeInclusive<usize>> {
    if !editor_focused || lines.is_empty() {
        return None;
    }
    let a = selection.start.min(selection.end).min(text.len());
    let b = selection.start.max(selection.end).min(text.len());
    let first = line_index_at(lines, a);
    let mut last = line_index_at(lines, b);
    if b > a && lines[last].start == b && last > first {
        last -= 1;
    }
    Some(first..=last)
}

fn range_intersects(active: Option<&RangeInclusive<usize>>, block: RangeInclusive<usize>) -> bool {
    let Some(active) = active else {
        return false;
    };
    active.start() <= block.end() && block.start() <= active.end()
}

fn decorate_expanded_frontmatter(state: &mut BuildState<'_>, fm_lines: &[LineSpan]) {
    let Some(first) = fm_lines.first() else {
        return;
    };
    let Some(last) = fm_lines.last() else {
        return;
    };
    let code_size = (state.base_font_size - 1.0).max(11.0);
    if first.start < last.content_end {
        state.plan.line_fills.push(
            LineFill::new(first.start, last.content_end)
                .bg(state.pal.bg_sidebar)
                .left_bar(2.0, state.pal.border_strong)
                .outset(6.0, 2.0),
        );
        state.push_span(
            Span::new(first.start, last.content_end)
                .mono()
                .size(code_size)
                .color(state.pal.text_secondary),
        );
    }
    for (i, line) in fm_lines.iter().enumerate() {
        if i == 0 || i + 1 == fm_lines.len() {
            state.push_span(
                Span::new(line.start, line.content_end)
                    .mono()
                    .size(code_size)
                    .color(state.pal.text_muted),
            );
            continue;
        }
        let s = &state.text[line.start..line.content_end];
        if let Some(colon) = s.find(':') {
            let key_end = line.start + colon;
            if key_end > line.start {
                state.push_span(
                    Span::new(line.start, key_end)
                        .mono()
                        .size(code_size)
                        .color(state.pal.accent),
                );
            }
        }
    }
}

fn detect_opening_fence(line: &str) -> Option<(u8, usize)> {
    let leading_spaces = line.bytes().take_while(|&b| b == b' ').count();
    if leading_spaces > 3 {
        return None;
    }
    let rest = &line[leading_spaces..];
    let first = *rest.as_bytes().first()?;
    if first != b'`' && first != b'~' {
        return None;
    }
    let count = rest.bytes().take_while(|&b| b == first).count();
    if count < 3 {
        return None;
    }
    if first == b'`' && rest[count..].contains('`') {
        return None;
    }
    Some((first, count))
}

fn is_closing_fence(line: &str, fence_ch: u8, fence_len: usize) -> bool {
    let leading_spaces = line.bytes().take_while(|&b| b == b' ').count();
    if leading_spaces > 3 {
        return false;
    }
    let rest = &line[leading_spaces..];
    let count = rest.bytes().take_while(|&b| b == fence_ch).count();
    count >= fence_len && rest[count..].trim().is_empty()
}

fn decorate_code_fence(
    state: &mut BuildState<'_>,
    lines: &[LineSpan],
    open_idx: usize,
    close_idx: usize,
    has_closing_fence: bool,
    is_active: bool,
) {
    let open = lines[open_idx];
    let close = lines[close_idx];
    let code_size = (state.base_font_size - 1.0).max(11.0);

    if is_active {
        if open.start < close.content_end {
            state.plan.line_fills.push(
                LineFill::new(open.start, close.content_end)
                    .bg(state.pal.bg_code)
                    .outset(6.0, 3.0),
            );
            state.push_span(
                Span::new(open.start, close.content_end)
                    .mono()
                    .size(code_size)
                    .color(state.pal.text_primary),
            );
        }
        state.push_span(
            Span::new(open.start, open.content_end)
                .mono()
                .size(code_size)
                .color(state.pal.text_muted),
        );
        if has_closing_fence {
            state.push_span(
                Span::new(close.start, close.content_end)
                    .mono()
                    .size(code_size)
                    .color(state.pal.text_muted),
            );
        }
        return;
    }

    // Inactive code fence: conceal opening and closing fence lines, keep code body styled.
    let body_first = open_idx + 1;
    let body_last_exclusive = if has_closing_fence {
        close_idx
    } else {
        close_idx + 1
    };

    if body_first >= body_last_exclusive {
        // Empty fenced block
        state.push_conceal(open.start..close.content_end);
        return;
    }

    state.push_conceal(open.start..open.end);
    if has_closing_fence {
        if close.end > close.content_end {
            state.push_conceal(close.start..close.end);
        } else {
            let prev_end = lines[close_idx - 1].content_end;
            state.push_conceal(prev_end..close.content_end);
        }
    }

    let body_start = lines[body_first].start;
    let body_end = lines[body_last_exclusive - 1].content_end;
    if body_start < body_end {
        state.plan.line_fills.push(
            LineFill::new(body_start, body_end)
                .bg(state.pal.bg_code)
                .outset(6.0, 4.0),
        );
        state.push_span(
            Span::new(body_start, body_end)
                .mono()
                .size(code_size)
                .color(state.pal.text_primary),
        );
    }
}

fn is_gfm_table_start(text: &str, lines: &[LineSpan], idx: usize) -> bool {
    let header = &text[lines[idx].start..lines[idx].content_end];
    let delim = &text[lines[idx + 1].start..lines[idx + 1].content_end];
    if !header.contains('|') || !delim.contains('|') {
        return false;
    }
    let header_cells = split_table_cells(header);
    let delim_cells = split_table_cells(delim);
    if header_cells.is_empty() || delim_cells.is_empty() {
        return false;
    }
    delim_cells.iter().all(|cell| is_table_delimiter_cell(cell))
}

fn split_table_cells(line: &str) -> Vec<&str> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    let inner = trimmed.strip_prefix('|').unwrap_or(trimmed);
    let inner = inner.strip_suffix('|').unwrap_or(inner);
    inner.split('|').map(str::trim).collect()
}

fn is_table_delimiter_cell(cell: &str) -> bool {
    let s = cell.strip_prefix(':').unwrap_or(cell);
    let s = s.strip_suffix(':').unwrap_or(s);
    !s.is_empty() && s.bytes().all(|b| b == b'-')
}

fn decorate_gfm_table(
    state: &mut BuildState<'_>,
    lines: &[LineSpan],
    start_idx: usize,
    end_idx: usize,
    is_active: bool,
) {
    let start_offset = lines[start_idx].start;
    let end_offset = lines[end_idx].content_end;
    if !is_active {
        let widget_idx = state.table_count;
        state.table_count += 1;
        state.push_conceal(start_offset..end_offset);
        state.plan.widgets.push(InlineWidgetSpec::GfmTable {
            at: start_offset,
            index: widget_idx,
            raw_markdown: state.text[start_offset..end_offset].to_string(),
        });
        return;
    }

    let code_size = (state.base_font_size - 1.0).max(11.0);
    if start_offset < end_offset {
        state.plan.line_fills.push(
            LineFill::new(start_offset, end_offset)
                .bg(state.pal.bg_sidebar)
                .outset(4.0, 2.0),
        );
        state.push_span(
            Span::new(start_offset, end_offset)
                .mono()
                .size(code_size)
                .color(state.pal.text_primary),
        );
        for (rel, ch) in state.text[start_offset..end_offset].char_indices() {
            if ch == '|' {
                let p = start_offset + rel;
                state.push_span(
                    Span::new(p, p + 1)
                        .mono()
                        .size(code_size)
                        .color(state.pal.text_muted),
                );
            }
        }
    }
}

fn is_horizontal_rule(line: &str) -> bool {
    let trimmed = line.trim();
    if trimmed.len() < 3 {
        return false;
    }
    let mut marker: Option<u8> = None;
    let mut count = 0usize;
    for b in trimmed.bytes() {
        if b == b' ' || b == b'\t' {
            continue;
        }
        if matches!(b, b'-' | b'*' | b'_') {
            if let Some(m) = marker {
                if m != b {
                    return false;
                }
            } else {
                marker = Some(b);
            }
            count += 1;
        } else {
            return false;
        }
    }
    count >= 3
}

fn parse_standalone_image(line: &str) -> Option<(String, String)> {
    let trimmed = line.trim();
    if !trimmed.starts_with("![") {
        return None;
    }
    let (alt, src, end) = parse_inline_image_at(trimmed, 0, trimmed.len())?;
    (end == trimmed.len()).then_some((alt, src))
}

fn strip_optional_link_title(dest_raw: &str) -> String {
    let trimmed = dest_raw.trim();
    if let Some(stripped) = trimmed.strip_prefix('<') {
        if let Some(end) = stripped.find('>') {
            return stripped[..end].trim().to_string();
        }
    }
    // Split off optional `"title"` or `'title'`
    if let Some(space_quote) = trimmed.find(" \"") {
        return trimmed[..space_quote].trim().to_string();
    }
    if let Some(space_quote) = trimmed.find(" '") {
        return trimmed[..space_quote].trim().to_string();
    }
    trimmed.to_string()
}

fn decorate_line(state: &mut BuildState<'_>, line: LineSpan, line_active: bool) {
    if line.start >= line.content_end {
        return;
    }
    let line_str = &state.text[line.start..line.content_end];

    // Horizontal rule (`---`, `***`, `___`)
    if is_horizontal_rule(line_str) {
        if !line_active {
            let hr_idx = state.hr_count;
            state.hr_count += 1;
            state.push_conceal(line.start..line.content_end);
            state.plan.widgets.push(InlineWidgetSpec::HorizontalRule {
                at: line.start,
                index: hr_idx,
            });
        } else {
            state.push_span(Span::new(line.start, line.content_end).color(state.pal.text_muted));
        }
        return;
    }

    // Standalone image line (`![alt](src)`)
    if let Some((alt, src)) = parse_standalone_image(line_str) {
        if !line_active {
            let img_idx = state.image_count;
            state.image_count += 1;
            state.push_conceal(line.start..line.content_end);
            state.plan.widgets.push(InlineWidgetSpec::ImagePreview {
                at: line.start,
                index: img_idx,
                alt,
                src,
            });
        } else {
            state.push_span(Span::new(line.start, line.content_end).color(state.pal.text_muted));
        }
        return;
    }

    let mut cursor = line.start;

    // Blockquote prefix (`> `)
    {
        let rest = &state.text[cursor..line.content_end];
        let ws = rest
            .bytes()
            .take_while(|&b| b == b' ' || b == b'\t')
            .count();
        if rest.as_bytes().get(ws) == Some(&b'>') {
            let gt_start = cursor + ws;
            let after_gt = gt_start + 1;
            let next_start = if state.text.as_bytes().get(after_gt) == Some(&b' ') {
                after_gt + 1
            } else {
                after_gt
            };
            state.plan.line_fills.push(
                LineFill::new(line.start, line.content_end)
                    .left_bar(3.0, state.pal.border_strong)
                    .bg(state.pal.bg_quote)
                    .outset(4.0, 1.0),
            );
            if !line_active {
                state.push_replace(gt_start..after_gt, "  ");
            } else {
                state.push_span(Span::new(gt_start, after_gt).color(state.pal.text_muted));
            }
            if next_start < line.content_end {
                state.push_span(
                    Span::new(next_start, line.content_end).color(state.pal.text_secondary),
                );
            }
            cursor = next_start;
        }
    }

    // Heading (`# ` .. `###### `)
    {
        let rest = &state.text[cursor..line.content_end];
        let leading = rest.bytes().take_while(|&b| b == b' ').count();
        if leading <= 3 {
            let after_ws = &rest[leading..];
            let hashes = after_ws.bytes().take_while(|&b| b == b'#').count();
            if (1..=6).contains(&hashes) {
                let after_hashes = after_ws.as_bytes().get(hashes);
                if matches!(after_hashes, Some(b' ') | None) {
                    let marker_start = cursor + leading;
                    let content_start =
                        marker_start + hashes + usize::from(after_hashes == Some(&b' '));
                    let size = heading_size(state.base_font_size, hashes);
                    let color = if hashes == 6 {
                        state.pal.text_secondary
                    } else {
                        state.pal.text_primary
                    };
                    if !line_active {
                        state.push_conceal(marker_start..content_start);
                    } else {
                        state.push_span(
                            Span::new(marker_start, content_start)
                                .size(size)
                                .bold()
                                .color(state.pal.text_muted),
                        );
                    }
                    if content_start < line.content_end {
                        state.push_span(
                            Span::new(content_start, line.content_end)
                                .size(size)
                                .bold()
                                .color(color),
                        );
                        scan_inline(
                            state,
                            line.start,
                            content_start..line.content_end,
                            line_active,
                        );
                    }
                    return;
                }
            }
        }
    }

    // Lists & Task Checklists
    {
        let rest = &state.text[cursor..line.content_end];
        let ws = rest
            .bytes()
            .take_while(|&b| b == b' ' || b == b'\t')
            .count();
        let after_ws = &rest[ws..];
        let bytes = after_ws.as_bytes();

        // Task list: `[-*+] [ ]` or `[-*+] [x]` / `[-*+] [X]`
        if bytes.len() >= 5
            && matches!(bytes[0], b'-' | b'*' | b'+')
            && bytes[1] == b' '
            && bytes[2] == b'['
            && matches!(bytes[3], b' ' | b'x' | b'X')
            && bytes[4] == b']'
            && (bytes.len() == 5 || bytes[5] == b' ')
        {
            let bullet_start = cursor + ws;
            let bracket_start = bullet_start + 2;
            let bracket_end = bullet_start + 5;
            let checked = matches!(bytes[3], b'x' | b'X');
            let body_start = if bytes.len() > 5 {
                bracket_end + 1
            } else {
                bracket_end
            };

            if !line_active {
                let cb_idx = state.checkbox_count;
                state.checkbox_count += 1;
                let glyph = if checked { "☑" } else { "☐" };
                let box_color = if checked {
                    state.pal.accent
                } else {
                    state.pal.text_muted
                };
                state.push_replace(bullet_start..bracket_end, glyph);
                state.push_span(Span::new(bullet_start, bracket_end).color(box_color));
                if checked && body_start < line.content_end {
                    state.push_span(
                        Span::new(body_start, line.content_end).color(state.pal.text_muted),
                    );
                    state.push_strike(body_start, line.content_end, Some(state.pal.text_muted));
                }
                state
                    .plan
                    .interactive_targets
                    .push(InteractiveTarget::Checkbox {
                        hit_range: bullet_start..bracket_end,
                        marker_offset: bracket_start,
                        checked,
                    });
                let key = state.unique_highlight_key(&format!("live-checkbox-{cb_idx}"));
                state.plan.highlights.push(
                    TextHighlight::new(bullet_start..bracket_end, Color::TRANSPARENT)
                        .pad(0.0)
                        .vpad(0.0)
                        .key(key),
                );
            } else {
                state.push_span(Span::new(bullet_start, bracket_end).color(state.pal.text_muted));
            }

            if body_start < line.content_end {
                scan_inline(state, line.start, body_start..line.content_end, line_active);
            }
            return;
        }

        // Unordered list: `[-*+] `
        if bytes.len() >= 2 && matches!(bytes[0], b'-' | b'*' | b'+') && bytes[1] == b' ' {
            let bullet_start = cursor + ws;
            let body_start = bullet_start + 2;
            if !line_active {
                state.push_replace(bullet_start..bullet_start + 1, "•");
                state.push_span(Span::new(bullet_start, bullet_start + 1).color(state.pal.accent));
            } else {
                state.push_span(
                    Span::new(bullet_start, bullet_start + 1).color(state.pal.text_muted),
                );
            }
            if body_start < line.content_end {
                scan_inline(state, line.start, body_start..line.content_end, line_active);
            }
            return;
        }

        // Ordered list: `1. ` or `1) `
        let digits = bytes.iter().take_while(|b| b.is_ascii_digit()).count();
        if digits > 0
            && bytes.get(digits).is_some_and(|&b| b == b'.' || b == b')')
            && bytes.get(digits + 1) == Some(&b' ')
        {
            let num_start = cursor + ws;
            let num_end = num_start + digits + 1;
            let body_start = num_end + 1;
            state.push_span(Span::new(num_start, num_end).color(state.pal.text_muted));
            if body_start < line.content_end {
                scan_inline(state, line.start, body_start..line.content_end, line_active);
            }
            return;
        }
    }

    // Standard paragraph (or blockquote body)
    if cursor < line.content_end {
        scan_inline(state, line.start, cursor..line.content_end, line_active);
    }
}

fn heading_size(base: f32, level: usize) -> f32 {
    match level {
        1 => base + 14.0,
        2 => base + 8.0,
        3 => base + 4.0,
        4 => base + 2.0,
        5 => base + 1.0,
        _ => base,
    }
}

fn scan_inline(
    state: &mut BuildState<'_>,
    line_start: usize,
    range: Range<usize>,
    line_active: bool,
) {
    let text = state.text;
    let bytes = text.as_bytes();
    let mut i = range.start;
    let end = range.end;

    while i < end {
        let b = bytes[i];

        // 1. Backslash escape
        if b == b'\\' && i + 1 < end && bytes[i + 1].is_ascii_punctuation() {
            if !line_active {
                state.push_conceal(i..i + 1);
            } else {
                state.push_span(Span::new(i, i + 1).color(state.pal.text_muted));
            }
            i += 2;
            continue;
        }

        // 2. Inline code (`...` or ``...``)
        if b == b'`' {
            let ticks = bytes[i..end].iter().take_while(|&&c| c == b'`').count();
            if let Some(close_pos) = find_closing_backticks(bytes, i + ticks, end, ticks) {
                let inner_start = i + ticks;
                let inner_end = close_pos;
                let total_end = close_pos + ticks;
                let code_size = (state.base_font_size - 1.0).max(11.0);
                if inner_start < inner_end {
                    state.push_span(
                        Span::new(inner_start, inner_end)
                            .mono()
                            .size(code_size)
                            .color(state.pal.text_code)
                            .bg(state.pal.bg_code, 3.0),
                    );
                }
                if !line_active {
                    state.push_conceal(i..inner_start);
                    state.push_conceal(inner_end..total_end);
                } else {
                    state.push_span(
                        Span::new(i, inner_start)
                            .mono()
                            .size(code_size)
                            .color(state.pal.text_muted),
                    );
                    state.push_span(
                        Span::new(inner_end, total_end)
                            .mono()
                            .size(code_size)
                            .color(state.pal.text_muted),
                    );
                }
                i = total_end;
                continue;
            }
            i += ticks;
            continue;
        }

        // 3. Inline image `![alt](src)` inside a paragraph
        if b == b'!' && i + 1 < end && bytes[i + 1] == b'[' {
            if let Some((alt, src, total_end)) = parse_inline_image_at(text, i, end) {
                if !line_active {
                    let img_idx = state.image_count;
                    state.image_count += 1;
                    state.push_conceal(i..total_end);
                    state.plan.widgets.push(InlineWidgetSpec::ImagePreview {
                        at: line_start,
                        index: img_idx,
                        alt,
                        src,
                    });
                } else {
                    state.push_span(Span::new(i, total_end).color(state.pal.text_muted));
                }
                i = total_end;
                continue;
            }
        }

        // 4. Wikilink `[[...]]` (skip `![[...]]`)
        if b == b'[' && i + 1 < end && bytes[i + 1] == b'[' {
            let is_embed = i > range.start && bytes[i - 1] == b'!';
            if !is_embed {
                if let Some(rel_close) = text[i + 2..end].find("]]") {
                    let close_idx = i + 2 + rel_close;
                    let inner = &text[i + 2..close_idx];
                    if !inner.contains('[') {
                        if let Some((target, heading, display)) = parse_wikilink_inner(inner) {
                            let target_with_heading = match &heading {
                                Some(h) => format!("{target}#{h}"),
                                None => target.clone(),
                            };
                            let url = format!("{WIKILINK_URL_PREFIX}{target_with_heading}");
                            let is_resolved =
                                state.link_map.get(&url).is_none_or(|info| info.is_resolved);
                            let vis_range = if display.is_some() {
                                let pipe_rel = inner.find('|').unwrap();
                                let raw_disp = &inner[pipe_rel + 1..];
                                let lead_ws = raw_disp.len() - raw_disp.trim_start().len();
                                let trail_ws = raw_disp.len() - raw_disp.trim_end().len();
                                let vs = i + 2 + pipe_rel + 1 + lead_ws;
                                let ve = close_idx.saturating_sub(trail_ws);
                                vs..ve
                            } else {
                                let lead_ws = inner.len() - inner.trim_start().len();
                                let trail_ws = inner.len() - inner.trim_end().len();
                                let vs = i + 2 + lead_ws;
                                let ve = close_idx.saturating_sub(trail_ws);
                                if !line_active && heading.is_some() {
                                    if let Some(hash_rel) = text[vs..ve].find('#') {
                                        let hash_pos = vs + hash_rel;
                                        state.push_replace(hash_pos..hash_pos + 1, " › ");
                                    }
                                }
                                vs..ve
                            };
                            emit_link_decoration(
                                state,
                                i..close_idx + 2,
                                i + 2..close_idx,
                                vis_range,
                                url,
                                is_resolved,
                                line_active,
                            );
                            i = close_idx + 2;
                            continue;
                        }
                    }
                }
            }
        }

        // 5. Markdown link `[label](href)`
        if b == b'[' {
            if let Some((label_range, href, total_end)) = parse_markdown_link_at(text, i, end) {
                let is_resolved = if is_external_url(&href) {
                    true
                } else {
                    state
                        .link_map
                        .get(&href)
                        .is_none_or(|info| info.is_resolved)
                };
                emit_link_decoration(
                    state,
                    i..total_end,
                    label_range.clone(),
                    label_range,
                    href,
                    is_resolved,
                    line_active,
                );
                i = total_end;
                continue;
            }
        }

        // 6. Strikethrough `~~...~~`
        if b == b'~' && i + 1 < end && bytes[i + 1] == b'~' {
            if let Some(close_pos) = find_closing_delim(text, i + 2, end, "~~", false) {
                let inner_start = i + 2;
                let inner_end = close_pos;
                if inner_start < inner_end {
                    state.push_span(Span::new(inner_start, inner_end).color(state.pal.text_muted));
                    state.push_strike(inner_start, inner_end, Some(state.pal.text_muted));
                    if !line_active {
                        state.push_conceal(i..inner_start);
                        state.push_conceal(inner_end..close_pos + 2);
                    } else {
                        state.push_span(Span::new(i, inner_start).color(state.pal.text_muted));
                        state.push_span(
                            Span::new(inner_end, close_pos + 2).color(state.pal.text_muted),
                        );
                    }
                    scan_inline(state, line_start, inner_start..inner_end, line_active);
                    i = close_pos + 2;
                    continue;
                }
            }
        }

        // 7. Bold + Italic / Bold / Italic (`***`, `**`, `*`, `___`, `__`, `_`)
        if b == b'*' || b == b'_' {
            let is_underscore = b == b'_';
            let valid_open = !is_underscore || is_underscore_open_boundary(text, i);
            if valid_open {
                let run_len = bytes[i..end].iter().take_while(|&&c| c == b).count().min(3);
                let mut matched = false;
                for dlen in (1..=run_len).rev() {
                    let delim = &text[i..i + dlen];
                    if let Some(close_pos) =
                        find_closing_delim(text, i + dlen, end, delim, is_underscore)
                    {
                        let inner_start = i + dlen;
                        let inner_end = close_pos;
                        if inner_start < inner_end
                            && !text[inner_start..inner_end].starts_with(char::is_whitespace)
                            && !text[inner_start..inner_end].ends_with(char::is_whitespace)
                        {
                            let mut sp = Span::new(inner_start, inner_end);
                            if dlen >= 2 {
                                sp = sp.bold();
                            }
                            if dlen == 1 || dlen == 3 {
                                sp = sp.italic();
                            }
                            state.push_span(sp);
                            if !line_active {
                                state.push_conceal(i..inner_start);
                                state.push_conceal(inner_end..close_pos + dlen);
                            } else {
                                state.push_span(
                                    Span::new(i, inner_start).color(state.pal.text_muted),
                                );
                                state.push_span(
                                    Span::new(inner_end, close_pos + dlen)
                                        .color(state.pal.text_muted),
                                );
                            }
                            scan_inline(state, line_start, inner_start..inner_end, line_active);
                            i = close_pos + dlen;
                            matched = true;
                            break;
                        }
                    }
                }
                if matched {
                    continue;
                }
            }
        }

        // 8. Inline `#tag`
        if b == b'#' {
            let prev_ok = if i == range.start {
                true
            } else {
                text[..i].chars().next_back().is_some_and(|prev| {
                    prev.is_whitespace() || matches!(prev, '(' | '[' | '{' | ',' | ';')
                })
            };
            if prev_ok {
                let tag_body_start = i + 1;
                let mut tag_end = tag_body_start;
                for (rel_idx, ch) in text[tag_body_start..end].char_indices() {
                    if ch.is_alphanumeric() || matches!(ch, '-' | '_' | '/') {
                        tag_end = tag_body_start + rel_idx + ch.len_utf8();
                    } else {
                        break;
                    }
                }
                if tag_end > tag_body_start && clean_tag(&text[tag_body_start..tag_end]).is_some() {
                    state.push_span(
                        Span::new(i, tag_end)
                            .color(state.pal.accent)
                            .bg(state.pal.accent_subtle, 3.0),
                    );
                    i = tag_end;
                    continue;
                }
            }
        }

        let ch_len = text[i..end].chars().next().map_or(1, char::len_utf8);
        i += ch_len;
    }
}

fn emit_link_decoration(
    state: &mut BuildState<'_>,
    full_range: Range<usize>,
    active_inner: Range<usize>,
    visible_range: Range<usize>,
    url: String,
    is_resolved: bool,
    line_active: bool,
) {
    let link_color = if is_resolved {
        state.pal.accent
    } else {
        state.pal.text_muted
    };

    if !line_active {
        state.push_conceal(full_range.start..visible_range.start);
        state.push_conceal(visible_range.end..full_range.end);
        if visible_range.start < visible_range.end {
            state.push_span(
                Span::new(visible_range.start, visible_range.end)
                    .color(link_color)
                    .underline(link_color),
            );
            let key = state.unique_highlight_key(&url);
            state.plan.highlights.push(
                TextHighlight::new(visible_range.clone(), Color::TRANSPARENT)
                    .pad(0.0)
                    .vpad(0.0)
                    .key(key),
            );
            state
                .plan
                .interactive_targets
                .push(InteractiveTarget::Link {
                    hit_range: visible_range,
                    url,
                });
        }
    } else {
        state
            .push_span(Span::new(full_range.start, active_inner.start).color(state.pal.text_muted));
        state.push_span(
            Span::new(active_inner.start, active_inner.end)
                .color(link_color)
                .underline(link_color),
        );
        state.push_span(Span::new(active_inner.end, full_range.end).color(state.pal.text_muted));
    }
}

fn find_closing_backticks(bytes: &[u8], start: usize, end: usize, ticks: usize) -> Option<usize> {
    let mut j = start;
    while j < end {
        if bytes[j] == b'`' {
            let count = bytes[j..end].iter().take_while(|&&c| c == b'`').count();
            if count == ticks {
                return Some(j);
            }
            j += count;
        } else {
            j += 1;
        }
    }
    None
}

fn find_unescaped_bracket_close(s: &str) -> Option<usize> {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\\' && i + 1 < bytes.len() {
            i += 2;
            continue;
        }
        if bytes[i] == b']' {
            return Some(i);
        }
        i += 1;
    }
    None
}

fn find_closing_paren(bytes: &[u8], paren_open: usize) -> Option<usize> {
    let mut k = paren_open + 1;
    let mut depth = 1usize;
    while k < bytes.len() {
        if bytes[k] == b'\\' && k + 1 < bytes.len() {
            k += 2;
            continue;
        }
        match bytes[k] {
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(k);
                }
            }
            _ => {}
        }
        k += 1;
    }
    None
}

fn parse_inline_image_at(text: &str, start: usize, end: usize) -> Option<(String, String, usize)> {
    let after_bang = &text[start + 2..end];
    let close_bracket = find_unescaped_bracket_close(after_bang)?;
    let paren_pos = start + 2 + close_bracket + 1;
    if paren_pos >= end || text.as_bytes()[paren_pos] != b'(' {
        return None;
    }
    let close_paren = find_closing_paren(&text.as_bytes()[..end], paren_pos)?;
    let alt = after_bang[..close_bracket].to_string();
    let src = strip_optional_link_title(&text[paren_pos + 1..close_paren]);
    if src.is_empty() {
        return None;
    }
    Some((alt, src, close_paren + 1))
}

fn parse_markdown_link_at(
    text: &str,
    start: usize,
    end: usize,
) -> Option<(Range<usize>, String, usize)> {
    let after_open = &text[start + 1..end];
    let close_bracket = find_unescaped_bracket_close(after_open)?;
    let label_start = start + 1;
    let label_end = label_start + close_bracket;
    let paren_pos = label_end + 1;
    if paren_pos >= end || text.as_bytes()[paren_pos] != b'(' {
        return None;
    }
    let close_paren = find_closing_paren(&text.as_bytes()[..end], paren_pos)?;
    let raw_dest = text[paren_pos + 1..close_paren].trim();
    if raw_dest.is_empty() {
        return None;
    }
    let href = strip_optional_link_title(raw_dest);
    if href.is_empty() {
        return None;
    }
    Some((label_start..label_end, href, close_paren + 1))
}

fn is_underscore_open_boundary(text: &str, pos: usize) -> bool {
    if pos == 0 {
        return true;
    }
    text[..pos]
        .chars()
        .next_back()
        .is_none_or(|c| !c.is_alphanumeric())
}

fn is_underscore_close_boundary(text: &str, pos_after: usize) -> bool {
    if pos_after >= text.len() {
        return true;
    }
    text[pos_after..]
        .chars()
        .next()
        .is_none_or(|c| !c.is_alphanumeric())
}

fn find_closing_delim(
    text: &str,
    start: usize,
    end: usize,
    delim: &str,
    require_word_boundary: bool,
) -> Option<usize> {
    let bytes = text.as_bytes();
    let dlen = delim.len();
    let mut j = start;
    while j + dlen <= end {
        if bytes[j] == b'\\' && j + 1 < end {
            j += 2;
            continue;
        }
        if bytes[j] == b'`' {
            let ticks = bytes[j..end].iter().take_while(|&&c| c == b'`').count();
            if let Some(close) = find_closing_backticks(bytes, j + ticks, end, ticks) {
                j = close + ticks;
                continue;
            }
            j += ticks;
            continue;
        }
        if &bytes[j..j + dlen] == delim.as_bytes() {
            let after = j + dlen;
            let boundary_ok = !require_word_boundary || is_underscore_close_boundary(text, after);
            if boundary_ok {
                return Some(j);
            }
        }
        let ch_len = text[j..end].chars().next().map_or(1, char::len_utf8);
        j += ch_len;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_input<'a>(
        text: &'a str,
        selection: Range<usize>,
        editor_focused: bool,
        frontmatter_expanded: bool,
        link_map: &'a HashMap<String, PreviewLinkInfo>,
    ) -> LivePreviewInput<'a> {
        LivePreviewInput {
            text,
            selection,
            editor_focused,
            frontmatter_expanded,
            base_font_size: 14.0,
            palette: CajueiroPalette::light(),
            link_map,
        }
    }

    /// Simulates Rune's conceal + replace_ranges projection on `text` for test assertions.
    fn apply_display_transforms(text: &str, plan: &LivePreviewPlan) -> String {
        let mut ops: Vec<(Range<usize>, Option<&str>)> = Vec::new();
        for r in &plan.conceal {
            if r.start < r.end && r.end <= text.len() {
                assert!(
                    text.is_char_boundary(r.start),
                    "conceal start not char boundary"
                );
                assert!(
                    text.is_char_boundary(r.end),
                    "conceal end not char boundary"
                );
                ops.push((r.clone(), None));
            }
        }
        for (r, s) in &plan.replacements {
            if r.start < r.end && r.end <= text.len() {
                assert!(
                    text.is_char_boundary(r.start),
                    "replace start not char boundary"
                );
                assert!(
                    text.is_char_boundary(r.end),
                    "replace end not char boundary"
                );
                ops.push((r.clone(), Some(s.as_str())));
            }
        }
        ops.sort_by(|a, b| {
            a.0.start
                .cmp(&b.0.start)
                .then(a.1.is_some().cmp(&b.1.is_some()))
        });
        let mut out = String::new();
        let mut cursor = 0usize;
        for (r, rep) in ops {
            if r.start < cursor {
                continue;
            }
            out.push_str(&text[cursor..r.start]);
            if let Some(s) = rep {
                out.push_str(s);
            }
            cursor = r.end;
        }
        out.push_str(&text[cursor..]);
        out
    }

    #[test]
    fn headings_and_inline_formatting_conceal_when_unfocused_and_reveal_on_active_line() {
        let md = "# Main Title\n\nSome **bold**, *italic*, ~~strike~~, and `code`.\n";
        let links = HashMap::new();

        // Unfocused: every line formatted and delimiters concealed
        let unfocused = build_live_preview(&make_input(md, 0..0, false, false, &links));
        let rendered = apply_display_transforms(md, &unfocused);
        assert_eq!(
            rendered,
            "Main Title\n\nSome bold, italic, strike, and code.\n"
        );
        assert!(unfocused
            .spans
            .iter()
            .any(|s| s.size.is_some_and(|sz| sz >= 26.0)));
        assert!(!unfocused.strikes.is_empty());

        // Focused on line 0 (`# Main Title`): reveals `# `, keeps paragraph concealed
        let on_heading = build_live_preview(&make_input(md, 3..3, true, false, &links));
        assert_eq!(
            apply_display_transforms(md, &on_heading),
            "# Main Title\n\nSome bold, italic, strike, and code.\n"
        );

        // Focused on paragraph line: reveals inline syntax, keeps heading concealed
        let para_offset = md.find("bold").unwrap();
        let on_para = build_live_preview(&make_input(
            md,
            para_offset..para_offset,
            true,
            false,
            &links,
        ));
        assert_eq!(
            apply_display_transforms(md, &on_para),
            "Main Title\n\nSome **bold**, *italic*, ~~strike~~, and `code`.\n"
        );
    }

    #[test]
    fn lists_checklists_quotes_and_horizontal_rules_render_and_hit_test() {
        let md = "- Item\n- [ ] Todo\n- [x] Done\n> Quoted\n---\n";
        let links = HashMap::new();

        let plan = build_live_preview(&make_input(md, 0..0, false, false, &links));
        let rendered = apply_display_transforms(md, &plan);
        assert!(rendered.contains("• Item"), "got: {rendered:?}");
        assert!(rendered.contains("☐ Todo"), "got: {rendered:?}");
        assert!(rendered.contains("☑ Done"), "got: {rendered:?}");
        assert!(plan
            .widgets
            .iter()
            .any(|w| matches!(w, InlineWidgetSpec::HorizontalRule { .. })));
        assert!(
            !plan.line_fills.is_empty(),
            "blockquote should emit a left bar LineFill"
        );

        // Checkbox hit-testing returns exact marker_offset of `[`
        let todo_start = md.find("- [ ]").unwrap();
        let hit = plan
            .hit_test(md, Some(todo_start), Some(todo_start))
            .expect("should hit unchecked box");
        assert_eq!(
            hit,
            &InteractiveTarget::Checkbox {
                hit_range: todo_start..todo_start + 5,
                marker_offset: md.find("[ ]").unwrap(),
                checked: false,
            }
        );

        let done_start = md.find("- [x]").unwrap();
        let hit_done = plan
            .hit_test(md, Some(done_start), Some(done_start))
            .expect("should hit checked box");
        assert_eq!(
            hit_done,
            &InteractiveTarget::Checkbox {
                hit_range: done_start..done_start + 5,
                marker_offset: md.find("[x]").unwrap(),
                checked: true,
            }
        );
    }

    #[test]
    fn wikilinks_and_markdown_links_render_clean_labels_and_hit_test_including_spaces() {
        let md =
            "See [[ADR-Core|Arch Core]], [[docs/Guide#Intro]], and [Site](https://example.com).\n";
        let mut links = HashMap::new();
        links.insert(
            format!("{WIKILINK_URL_PREFIX}ADR-Core"),
            PreviewLinkInfo {
                is_resolved: true,
                tooltip: "docs/arch.md".to_string(),
            },
        );
        links.insert(
            format!("{WIKILINK_URL_PREFIX}docs/Guide#Intro"),
            PreviewLinkInfo {
                is_resolved: false,
                tooltip: "Create Note: docs/Guide.md".to_string(),
            },
        );

        let plan = build_live_preview(&make_input(md, 0..0, false, false, &links));
        let rendered = apply_display_transforms(md, &plan);
        assert_eq!(rendered, "See Arch Core, docs/Guide › Intro, and Site.\n");

        // Hit-test on glyph inside "Arch Core"
        let arch_pos = md.find("Arch").unwrap();
        assert_eq!(
            plan.hit_test(md, Some(arch_pos), Some(arch_pos)),
            Some(&InteractiveTarget::Link {
                hit_range: arch_pos..arch_pos + "Arch Core".len(),
                url: format!("{WIKILINK_URL_PREFIX}ADR-Core"),
            })
        );

        // Hit-test on space between "Arch" and "Core" (glyph_offset == None, caret_offset on space)
        let space_pos = arch_pos + "Arch".len();
        assert_eq!(
            plan.hit_test(md, None, Some(space_pos)),
            Some(&InteractiveTarget::Link {
                hit_range: arch_pos..arch_pos + "Arch Core".len(),
                url: format!("{WIKILINK_URL_PREFIX}ADR-Core"),
            })
        );

        // Active line reveals raw syntax and clears inactive link hit-targets on that line
        let active = build_live_preview(&make_input(md, 0..0, true, false, &links));
        assert_eq!(apply_display_transforms(md, &active), md);
        assert!(active.interactive_targets.is_empty());
    }

    #[test]
    fn frontmatter_code_fence_gfm_table_and_images_collapse_and_reveal_as_whole_blocks() {
        let md = concat!(
            "---\n",
            "status: approved\n",
            "tags: [rust]\n",
            "---\n\n",
            "```rust\n",
            "let x = \"**not bold** #not-tag\";\n",
            "```\n\n",
            "| Col A | Col B |\n",
            "| --- | --- |\n",
            "| 1 | 2 |\n\n",
            "![diagram](../assets/pic.png)\n",
        );
        let links = HashMap::new();

        // Unfocused: Frontmatter collapsed card, fences hidden, table widget, image widget
        let plan = build_live_preview(&make_input(md, 0..0, false, false, &links));
        assert!(plan.frontmatter_range.is_some());
        assert!(plan
            .widgets
            .iter()
            .any(|w| matches!(w, InlineWidgetSpec::FrontmatterCard { .. })));
        assert!(plan
            .widgets
            .iter()
            .any(|w| matches!(w, InlineWidgetSpec::GfmTable { .. })));
        assert!(plan.widgets.iter().any(
            |w| matches!(w, InlineWidgetSpec::ImagePreview { src, .. } if src == "../assets/pic.png")
        ));
        let rendered = apply_display_transforms(md, &plan);
        assert!(!rendered.contains("status: approved"));
        assert!(!rendered.contains("```rust"));
        assert!(rendered.contains("let x = \"**not bold** #not-tag\";"));
        assert!(!rendered.contains("| Col A |"));
        assert!(!rendered.contains("![diagram]"));

        // Expanded frontmatter reveals raw YAML and shows collapse bar
        let fm_open = build_live_preview(&make_input(md, 4..4, true, true, &links));
        assert!(apply_display_transforms(md, &fm_open).contains("status: approved"));
        assert!(fm_open
            .widgets
            .iter()
            .any(|w| matches!(w, InlineWidgetSpec::FrontmatterCollapseBar { .. })));

        // Caret inside code block reveals opening AND closing fences
        let code_pos = md.find("let x").unwrap();
        let on_code = build_live_preview(&make_input(md, code_pos..code_pos, true, false, &links));
        let on_code_rendered = apply_display_transforms(md, &on_code);
        assert!(on_code_rendered.contains("```rust"));
        assert!(on_code_rendered.contains("\n```\n"));

        // Caret inside table reveals all table rows and omits table widget
        let table_pos = md.find("| 1 |").unwrap();
        let on_table =
            build_live_preview(&make_input(md, table_pos..table_pos, true, false, &links));
        assert!(!on_table
            .widgets
            .iter()
            .any(|w| matches!(w, InlineWidgetSpec::GfmTable { .. })));
        assert!(apply_display_transforms(md, &on_table).contains("| Col A | Col B |"));

        // Caret on image line reveals raw image syntax and omits image widget
        let img_pos = md.find("![diagram]").unwrap();
        let on_img = build_live_preview(&make_input(md, img_pos..img_pos, true, false, &links));
        assert!(!on_img
            .widgets
            .iter()
            .any(|w| matches!(w, InlineWidgetSpec::ImagePreview { .. })));
        assert!(apply_display_transforms(md, &on_img).contains("![diagram](../assets/pic.png)"));
    }

    #[test]
    fn utf8_and_crlf_and_snake_case_do_not_panic_or_corrupt_boundaries() {
        let md = "# Olá Café 🚀\r\n\r\nTexto **açúcar** com `snake_case_var` e snake_case_plain e #café/rust.\r\n";
        let links = HashMap::new();
        let plan = build_live_preview(&make_input(md, 0..0, false, false, &links));
        let rendered = apply_display_transforms(md, &plan);
        assert!(rendered.contains("Olá Café 🚀"));
        assert!(rendered.contains("açúcar"));
        assert!(rendered.contains("snake_case_var"));
        assert!(rendered.contains("snake_case_plain"));
        assert!(rendered.contains("#café/rust"));
    }

    #[test]
    fn multi_line_selection_reveals_all_touched_lines_and_deduplicates_link_keys() {
        let md = "## H2\n**bold** [[dup]] and [[dup]]\n*italic*\n";
        let links = HashMap::new();

        // Duplicate links get unique highlight keys so Rune emits no duplicate-key warnings
        let unfocused = build_live_preview(&make_input(md, 0..0, false, false, &links));
        let keys: HashSet<_> = unfocused
            .highlights
            .iter()
            .filter_map(|h| h.key.as_deref())
            .collect();
        assert_eq!(keys.len(), unfocused.highlights.len());

        // Selection spanning lines 0..=1 reveals both lines while keeping line 2 concealed
        let line1_mid = md.find("bold").unwrap();
        let multi = build_live_preview(&make_input(md, 1..line1_mid, true, false, &links));
        let rendered = apply_display_transforms(md, &multi);
        assert!(rendered.starts_with("## H2\n**bold** [[dup]] and [[dup]]\nitalic\n"));
    }

    #[test]
    fn note_without_frontmatter_emits_no_frontmatter_card() {
        let md = "# Plain Note\n\nJust text.\n";
        let links = HashMap::new();
        let plan = build_live_preview(&make_input(md, 0..0, false, false, &links));
        assert!(plan.frontmatter_range.is_none());
        assert!(!plan
            .widgets
            .iter()
            .any(|w| matches!(w, InlineWidgetSpec::FrontmatterCard { .. })));
    }

    #[test]
    fn gfm_table_with_left_center_right_alignment_colons_is_recognized() {
        let md = "| Left | Center | Right |\n| :--- | :---: | ---: |\n| a | b | c |\n";
        let links = HashMap::new();
        let plan = build_live_preview(&make_input(md, 0..0, false, false, &links));
        assert!(plan
            .widgets
            .iter()
            .any(|w| matches!(w, InlineWidgetSpec::GfmTable { .. })));
    }
}
