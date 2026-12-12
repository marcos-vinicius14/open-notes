import { syntaxTree } from "@codemirror/language";
import { type EditorState, RangeSetBuilder } from "@codemirror/state";
import {
  Decoration,
  type DecorationSet,
  type EditorView,
  ViewPlugin,
  type ViewUpdate,
  WidgetType,
} from "@codemirror/view";

interface PendingDecoration {
  from: number;
  to: number;
  decoration: Decoration;
}

export type ResolveImageUrl = (rawSrc: string) => string | null;

class InlineImageWidget extends WidgetType {
  constructor(
    private readonly src: string,
    private readonly alt: string,
  ) {
    super();
  }

  eq(other: InlineImageWidget): boolean {
    return other.src === this.src && other.alt === this.alt;
  }

  toDOM(): HTMLElement {
    const wrapper = document.createElement("span");
    wrapper.className = "cm-lp-image-wrapper";
    const img = document.createElement("img");
    img.src = this.src;
    img.alt = this.alt;
    img.loading = "lazy";
    img.className = "cm-lp-image";
    wrapper.appendChild(img);
    return wrapper;
  }

  ignoreEvent(): boolean {
    return false;
  }
}

class TaskCheckboxWidget extends WidgetType {
  constructor(
    private readonly checked: boolean,
    private readonly from: number,
    private readonly to: number,
  ) {
    super();
  }

  eq(other: TaskCheckboxWidget): boolean {
    return (
      other.checked === this.checked &&
      other.from === this.from &&
      other.to === this.to
    );
  }

  toDOM(view: EditorView): HTMLElement {
    const input = document.createElement("input");
    input.type = "checkbox";
    input.checked = this.checked;
    input.className = "cm-lp-checkbox";
    input.setAttribute("aria-label", "Toggle task");
    input.addEventListener("change", () => {
      const replacement = input.checked ? "[x]" : "[ ]";
      view.dispatch({
        changes: { from: this.from, to: this.to, insert: replacement },
      });
    });
    return input;
  }

  ignoreEvent(): boolean {
    return true;
  }
}

function selectionIntersectsLineRange(
  state: EditorState,
  from: number,
  to: number,
): boolean {
  const startLine = state.doc.lineAt(from);
  const endLine = state.doc.lineAt(to);
  for (const range of state.selection.ranges) {
    if (range.from <= endLine.to && range.to >= startLine.from) {
      return true;
    }
  }
  return false;
}

function selectionIntersectsSpan(
  state: EditorState,
  from: number,
  to: number,
): boolean {
  for (const range of state.selection.ranges) {
    if (range.from <= to && range.to >= from) {
      return true;
    }
  }
  return false;
}

const HEADING_CLASSES: Record<string, string> = {
  ATXHeading1: "cm-lp-h1",
  ATXHeading2: "cm-lp-h2",
  ATXHeading3: "cm-lp-h3",
  ATXHeading4: "cm-lp-h4",
  ATXHeading5: "cm-lp-h5",
  ATXHeading6: "cm-lp-h6",
};

function buildLivePreviewDecorations(
  view: EditorView,
  resolveImageUrl?: ResolveImageUrl,
): DecorationSet {
  const { state } = view;
  const doc = state.doc;
  const pending: PendingDecoration[] = [];
  const tree = syntaxTree(state);
  const decoratedLines = new Set<string>();

  const addLineClass = (lineFrom: number, className: string) => {
    const key = `${lineFrom}:${className}`;
    if (decoratedLines.has(key)) {
      return;
    }
    decoratedLines.add(key);
    pending.push({
      from: lineFrom,
      to: lineFrom,
      decoration: Decoration.line({ class: className }),
    });
  };

  for (const { from: visibleFrom, to: visibleTo } of view.visibleRanges) {
    tree.iterate({
      from: visibleFrom,
      to: visibleTo,
      enter(node) {
        const name = node.name;

        // Task list checkboxes: interactive whenever cursor is not inside [ ] / [x] itself.
        if (name === "TaskMarker") {
          if (!selectionIntersectsSpan(state, node.from, node.to)) {
            const raw = doc.sliceString(node.from, node.to);
            const checked = raw === "[x]" || raw === "[X]";
            pending.push({
              from: node.from,
              to: node.to,
              decoration: Decoration.replace({
                widget: new TaskCheckboxWidget(checked, node.from, node.to),
              }),
            });
          }
          return false;
        }

        const headingClass = HEADING_CLASSES[name];
        if (headingClass) {
          const line = doc.lineAt(node.from);
          addLineClass(line.from, headingClass);
          if (!selectionIntersectsLineRange(state, node.from, node.to)) {
            const headerMark = node.node.getChild("HeaderMark");
            if (headerMark) {
              const hideTo =
                headerMark.to < doc.length &&
                doc.sliceString(headerMark.to, headerMark.to + 1) === " "
                  ? headerMark.to + 1
                  : headerMark.to;
              pending.push({
                from: headerMark.from,
                to: hideTo,
                decoration: Decoration.replace({}),
              });
            }
          }
          return;
        }

        if (name === "StrongEmphasis") {
          pending.push({
            from: node.from,
            to: node.to,
            decoration: Decoration.mark({ class: "cm-lp-strong" }),
          });
          if (!selectionIntersectsLineRange(state, node.from, node.to)) {
            for (const mark of node.node.getChildren("EmphasisMark")) {
              pending.push({
                from: mark.from,
                to: mark.to,
                decoration: Decoration.replace({}),
              });
            }
          }
          return;
        }

        if (name === "Emphasis") {
          pending.push({
            from: node.from,
            to: node.to,
            decoration: Decoration.mark({ class: "cm-lp-em" }),
          });
          if (!selectionIntersectsLineRange(state, node.from, node.to)) {
            for (const mark of node.node.getChildren("EmphasisMark")) {
              pending.push({
                from: mark.from,
                to: mark.to,
                decoration: Decoration.replace({}),
              });
            }
          }
          return;
        }

        if (name === "Strikethrough") {
          pending.push({
            from: node.from,
            to: node.to,
            decoration: Decoration.mark({ class: "cm-lp-strike" }),
          });
          if (!selectionIntersectsLineRange(state, node.from, node.to)) {
            for (const mark of node.node.getChildren("StrikethroughMark")) {
              pending.push({
                from: mark.from,
                to: mark.to,
                decoration: Decoration.replace({}),
              });
            }
          }
          return;
        }

        if (name === "InlineCode") {
          pending.push({
            from: node.from,
            to: node.to,
            decoration: Decoration.mark({ class: "cm-lp-code" }),
          });
          if (!selectionIntersectsLineRange(state, node.from, node.to)) {
            for (const mark of node.node.getChildren("CodeMark")) {
              pending.push({
                from: mark.from,
                to: mark.to,
                decoration: Decoration.replace({}),
              });
            }
          }
          return false;
        }

        if (name === "FencedCode") {
          const startLine = doc.lineAt(node.from).number;
          const endLine = doc.lineAt(node.to).number;
          for (let lineNo = startLine; lineNo <= endLine; lineNo++) {
            addLineClass(doc.line(lineNo).from, "cm-lp-code-block");
          }
          return false;
        }

        if (name === "Blockquote") {
          const startLine = doc.lineAt(node.from).number;
          const endLine = doc.lineAt(node.to).number;
          for (let lineNo = startLine; lineNo <= endLine; lineNo++) {
            addLineClass(doc.line(lineNo).from, "cm-lp-quote");
          }
          return;
        }

        if (name === "QuoteMark") {
          if (!selectionIntersectsLineRange(state, node.from, node.to)) {
            const hideTo =
              node.to < doc.length &&
              doc.sliceString(node.to, node.to + 1) === " "
                ? node.to + 1
                : node.to;
            pending.push({
              from: node.from,
              to: hideTo,
              decoration: Decoration.replace({}),
            });
          }
          return false;
        }

        if (name === "HorizontalRule") {
          if (!selectionIntersectsLineRange(state, node.from, node.to)) {
            const line = doc.lineAt(node.from);
            addLineClass(line.from, "cm-lp-hr");
            pending.push({
              from: node.from,
              to: node.to,
              decoration: Decoration.replace({}),
            });
          }
          return false;
        }

        if (name === "Image") {
          if (
            resolveImageUrl &&
            !selectionIntersectsLineRange(state, node.from, node.to)
          ) {
            const urlNode = node.node.getChild("URL");
            if (urlNode) {
              const rawUrl = doc.sliceString(urlNode.from, urlNode.to).trim();
              const resolved = resolveImageUrl(rawUrl);
              if (resolved) {
                const rawText = doc.sliceString(node.from, node.to);
                const altMatch = rawText.match(/^!\[([^\]]*)\]/);
                const alt = altMatch ? altMatch[1] : "";
                pending.push({
                  from: node.from,
                  to: node.to,
                  decoration: Decoration.replace({
                    widget: new InlineImageWidget(resolved, alt),
                  }),
                });
                return false;
              }
            }
          }
          return false;
        }

        if (name === "Link") {
          pending.push({
            from: node.from,
            to: node.to,
            decoration: Decoration.mark({ class: "cm-lp-link" }),
          });
          if (!selectionIntersectsLineRange(state, node.from, node.to)) {
            const marks = node.node.getChildren("LinkMark");
            if (marks.length >= 2) {
              // Hide opening "[" and everything from "]" through closing ")".
              pending.push({
                from: marks[0].from,
                to: marks[0].to,
                decoration: Decoration.replace({}),
              });
              pending.push({
                from: marks[1].from,
                to: marks[marks.length - 1].to,
                decoration: Decoration.replace({}),
              });
            }
          }
          return;
        }
      },
    });
  }

  pending.sort(
    (a, b) =>
      a.from - b.from ||
      a.decoration.startSide - b.decoration.startSide ||
      a.to - b.to,
  );

  const builder = new RangeSetBuilder<Decoration>();
  let lastReplaceTo = -1;
  for (const item of pending) {
    // Guard against overlapping replace decorations.
    const isReplace =
      item.from < item.to &&
      item.decoration.spec.widget === undefined &&
      item.decoration.spec.class === undefined;
    if (isReplace && item.from < lastReplaceTo) {
      continue;
    }
    if (isReplace) {
      lastReplaceTo = item.to;
    }
    builder.add(item.from, item.to, item.decoration);
  }
  return builder.finish();
}

export function createLivePreviewPlugin(resolveImageUrl?: ResolveImageUrl) {
  return ViewPlugin.fromClass(
    class {
      decorations: DecorationSet;

      constructor(view: EditorView) {
        this.decorations = buildLivePreviewDecorations(view, resolveImageUrl);
      }

      update(update: ViewUpdate) {
        if (
          update.docChanged ||
          update.selectionSet ||
          update.viewportChanged ||
          syntaxTree(update.startState) !== syntaxTree(update.state)
        ) {
          this.decorations = buildLivePreviewDecorations(
            update.view,
            resolveImageUrl,
          );
        }
      }
    },
    {
      decorations: (plugin) => plugin.decorations,
    },
  );
}

export const livePreviewPlugin = createLivePreviewPlugin();
