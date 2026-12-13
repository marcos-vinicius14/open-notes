import { HighlightStyle, syntaxHighlighting } from "@codemirror/language";
import type { Extension } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { tags } from "@lezer/highlight";
import { tokens } from "../styles/tokens.stylex";

// StyleX defineVars properties resolve to CSS var(--...) strings at runtime.
const cssVar = (token: unknown): string => String(token);

const baseEditorTheme = EditorView.theme({
  "&": {
    height: "100%",
    backgroundColor: cssVar(tokens.bgApp),
    color: cssVar(tokens.textPrimary),
    fontSize: "16px",
    lineHeight: "1.7",
  },
  "&.cm-focused": {
    outline: "none",
  },
  ".cm-scroller": {
    overflow: "auto",
    padding: "40px 28px 112px",
    fontFamily: "inherit",
  },
  ".cm-content": {
    maxWidth: cssVar(tokens.editorMaxWidth),
    margin: "0 auto",
    caretColor: cssVar(tokens.accent),
    padding: "0",
  },
  ".cm-line": {
    padding: "0 2px",
  },
  ".cm-cursor, .cm-dropCursor": {
    borderLeftColor: cssVar(tokens.accent),
    borderLeftWidth: "2px",
  },
  "&.cm-focused .cm-selectionBackground, .cm-selectionBackground, .cm-content ::selection":
    {
      backgroundColor: cssVar(tokens.accentSubtle),
    },
  ".cm-activeLine": {
    backgroundColor: "transparent",
  },
  ".cm-lp-h1": {
    fontSize: "1.875em",
    fontWeight: "700",
    lineHeight: "1.3",
    paddingTop: "12px",
    paddingBottom: "4px",
    letterSpacing: "-0.02em",
  },
  ".cm-lp-h2": {
    fontSize: "1.5em",
    fontWeight: "650",
    lineHeight: "1.35",
    paddingTop: "10px",
    paddingBottom: "4px",
    letterSpacing: "-0.015em",
  },
  ".cm-lp-h3": {
    fontSize: "1.25em",
    fontWeight: "600",
    lineHeight: "1.4",
    paddingTop: "8px",
    paddingBottom: "2px",
  },
  ".cm-lp-h4, .cm-lp-h5, .cm-lp-h6": {
    fontSize: "1.05em",
    fontWeight: "600",
    lineHeight: "1.45",
    color: cssVar(tokens.textSecondary),
  },
  ".cm-lp-strong": {
    fontWeight: "700",
  },
  ".cm-lp-em": {
    fontStyle: "italic",
  },
  ".cm-lp-strike": {
    textDecoration: "line-through",
    color: cssVar(tokens.textMuted),
  },
  ".cm-lp-code": {
    fontFamily: cssVar(tokens.fontMono),
    fontSize: "0.86em",
    color: cssVar(tokens.textCode),
    backgroundColor: cssVar(tokens.bgCode),
    border: `1px solid ${cssVar(tokens.borderSubtle)}`,
    borderRadius: cssVar(tokens.radiusSm),
    padding: "1px 5px",
  },
  ".cm-lp-code-block": {
    fontFamily: cssVar(tokens.fontMono),
    fontSize: "0.87em",
    backgroundColor: cssVar(tokens.bgCode),
    borderLeft: `2px solid ${cssVar(tokens.borderStrong)}`,
    paddingLeft: "14px",
    paddingRight: "14px",
  },
  ".cm-lp-quote": {
    borderLeft: `3px solid ${cssVar(tokens.sun)}`,
    backgroundColor: cssVar(tokens.bgQuote),
    paddingLeft: "14px",
    paddingRight: "10px",
    color: cssVar(tokens.textSecondary),
    fontStyle: "italic",
  },
  ".cm-lp-link": {
    color: cssVar(tokens.accent),
    textDecoration: "underline",
    textUnderlineOffset: "3px",
    textDecorationThickness: "1px",
  },
  ".cm-lp-hr": {
    borderBottom: `1px solid ${cssVar(tokens.borderStrong)}`,
    lineHeight: "0.5",
    marginTop: "12px",
    marginBottom: "12px",
  },
  ".cm-lp-checkbox": {
    verticalAlign: "middle",
    marginRight: "6px",
    accentColor: cssVar(tokens.accent),
    cursor: "pointer",
    width: "15px",
    height: "15px",
  },
  ".cm-lp-image-wrapper": {
    display: "inline-block",
    marginBlock: "8px",
    maxWidth: "100%",
  },
  ".cm-lp-image": {
    display: "block",
    maxWidth: "100%",
    maxHeight: "480px",
    borderRadius: cssVar(tokens.radiusMd),
    border: `1px solid ${cssVar(tokens.borderSubtle)}`,
    objectFit: "contain",
  },
});

const livePreviewFontTheme = EditorView.theme({
  "&": {
    fontFamily: cssVar(tokens.fontSans),
  },
});

const sourceModeFontTheme = EditorView.theme({
  "&": {
    fontFamily: cssVar(tokens.fontMono),
    fontSize: "14.5px",
    lineHeight: "1.65",
  },
});

const markdownHighlightStyle = HighlightStyle.define([
  { tag: tags.heading, fontWeight: "700", color: cssVar(tokens.textPrimary) },
  { tag: tags.strong, fontWeight: "700" },
  { tag: tags.emphasis, fontStyle: "italic" },
  {
    tag: tags.strikethrough,
    textDecoration: "line-through",
    color: cssVar(tokens.textMuted),
  },
  {
    tag: tags.monospace,
    fontFamily: cssVar(tokens.fontMono),
    color: cssVar(tokens.textPrimary),
  },
  {
    tag: tags.link,
    color: cssVar(tokens.accent),
    textDecoration: "underline",
  },
  { tag: tags.url, color: cssVar(tokens.textMuted) },
  { tag: tags.quote, color: cssVar(tokens.textSecondary), fontStyle: "italic" },
  { tag: tags.processingInstruction, color: cssVar(tokens.textMuted) },
  { tag: tags.punctuation, color: cssVar(tokens.textMuted) },
  { tag: tags.meta, color: cssVar(tokens.textMuted) },
]);

export function createBaseEditorTheme(): Extension {
  return [baseEditorTheme, syntaxHighlighting(markdownHighlightStyle)];
}

export function createModeTheme(mode: "livePreview" | "source"): Extension {
  return mode === "livePreview" ? livePreviewFontTheme : sourceModeFontTheme;
}
