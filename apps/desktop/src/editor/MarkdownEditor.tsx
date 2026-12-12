import { defaultKeymap, history, historyKeymap } from "@codemirror/commands";
import { markdown, markdownLanguage } from "@codemirror/lang-markdown";
import { Compartment, EditorState, type Extension } from "@codemirror/state";
import { EditorView, keymap } from "@codemirror/view";
import { GFM } from "@lezer/markdown";
import * as stylex from "@stylexjs/stylex";
import { forwardRef, useEffect, useImperativeHandle, useRef } from "react";
import type { NoteDocument, SavedAttachment } from "../ipc";
import { createBaseEditorTheme, createModeTheme } from "./editorTheme";
import { createLivePreviewPlugin, type ResolveImageUrl } from "./livePreview";

export type EditorMode = "livePreview" | "source";

export interface MarkdownEditorHandle {
  insertText: (text: string) => void;
}

interface MarkdownEditorProps {
  note: NoteDocument;
  mode: EditorMode;
  onChange: (content: string) => void;
  onAttachBytes?: (
    bytes: Uint8Array,
    suggestedName?: string | null,
    mimeType?: string | null,
  ) => Promise<SavedAttachment | null>;
  resolveVaultAssetUrl?: (vaultRelativePath: string) => string;
}

const styles = stylex.create({
  host: {
    flex: 1,
    minHeight: 0,
    overflow: "hidden",
    display: "flex",
    flexDirection: "column",
  },
});

function resolveRelativeVaultPath(
  noteRelativePath: string,
  rawHref: string,
): string | null {
  const trimmed = rawHref.trim();
  if (
    !trimmed ||
    /^[a-zA-Z][a-zA-Z0-9+.-]*:/.test(trimmed) ||
    trimmed.startsWith("/")
  ) {
    return null;
  }

  const baseParts = noteRelativePath.split("/").filter(Boolean).slice(0, -1);
  const resolved = [...baseParts];

  for (const segment of trimmed.split("/")) {
    if (!segment || segment === ".") {
      continue;
    }
    if (segment === "..") {
      if (resolved.length === 0) {
        return null;
      }
      resolved.pop();
      continue;
    }
    try {
      resolved.push(decodeURIComponent(segment));
    } catch {
      resolved.push(segment);
    }
  }

  return resolved.length > 0 ? resolved.join("/") : null;
}

async function readFileBytes(file: File): Promise<Uint8Array> {
  if (typeof file.arrayBuffer === "function") {
    return new Uint8Array(await file.arrayBuffer());
  }
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => {
      if (reader.result instanceof ArrayBuffer) {
        resolve(new Uint8Array(reader.result));
      } else {
        resolve(new Uint8Array());
      }
    };
    reader.onerror = () =>
      reject(reader.error ?? new Error("Failed to read file"));
    reader.readAsArrayBuffer(file);
  });
}

function insertAtCursor(view: EditorView, text: string, pos?: number) {
  const selection = view.state.selection.main;
  const from = pos ?? selection.from;
  const to = pos ?? selection.to;
  view.dispatch({
    changes: { from, to, insert: text },
    selection: { anchor: from + text.length },
  });
}

function buildModeExtension(
  mode: EditorMode,
  resolveImageUrl?: ResolveImageUrl,
): Extension {
  return mode === "livePreview"
    ? [createModeTheme("livePreview"), createLivePreviewPlugin(resolveImageUrl)]
    : [createModeTheme("source")];
}

function buildEditorState(
  note: NoteDocument,
  mode: EditorMode,
  modeCompartment: Compartment,
  onChangeRef: React.MutableRefObject<(content: string) => void>,
  onAttachBytesRef: React.MutableRefObject<
    MarkdownEditorProps["onAttachBytes"]
  >,
  resolveImageUrl: ResolveImageUrl,
): EditorState {
  const domHandlers = EditorView.domEventHandlers({
    paste(event, view) {
      const attach = onAttachBytesRef.current;
      if (!attach || !event.clipboardData) {
        return false;
      }

      const imageFiles: File[] = [];
      for (const file of Array.from(event.clipboardData.files ?? [])) {
        if (file.type.startsWith("image/")) {
          imageFiles.push(file);
        }
      }
      if (imageFiles.length === 0) {
        for (const item of Array.from(event.clipboardData.items ?? [])) {
          if (item.kind === "file" && item.type.startsWith("image/")) {
            const file = item.getAsFile();
            if (file) {
              imageFiles.push(file);
            }
          }
        }
      }

      if (imageFiles.length === 0) {
        return false;
      }

      event.preventDefault();
      void (async () => {
        for (const file of imageFiles) {
          const bytes = await readFileBytes(file);
          const suggested =
            file.name && file.name !== "image.png" ? file.name : null;
          const saved = await attach(
            bytes,
            suggested,
            file.type || "image/png",
          );
          if (saved) {
            insertAtCursor(view, saved.markdown);
          }
        }
      })();
      return true;
    },
    dragover(event) {
      if (event.dataTransfer?.types?.includes("Files")) {
        event.preventDefault();
        return true;
      }
      return false;
    },
    drop(event, view) {
      const attach = onAttachBytesRef.current;
      const files = Array.from(event.dataTransfer?.files ?? []);
      if (!attach || files.length === 0) {
        return false;
      }

      event.preventDefault();
      const dropPos = view.posAtCoords({
        x: event.clientX,
        y: event.clientY,
      });
      void (async () => {
        const snippets: string[] = [];
        for (const file of files) {
          const bytes = await readFileBytes(file);
          const saved = await attach(
            bytes,
            file.name || null,
            file.type || null,
          );
          if (saved) {
            snippets.push(saved.markdown);
          }
        }
        if (snippets.length > 0) {
          insertAtCursor(view, snippets.join("\n"), dropPos ?? undefined);
        }
      })();
      return true;
    },
  });

  const extensions: Extension[] = [
    history(),
    keymap.of([...defaultKeymap, ...historyKeymap]),
    markdown({ base: markdownLanguage, extensions: [GFM] }),
    EditorView.lineWrapping,
    EditorView.contentAttributes.of({
      "aria-label": `Note editor: ${note.name}`,
    }),
    createBaseEditorTheme(),
    modeCompartment.of(buildModeExtension(mode, resolveImageUrl)),
    domHandlers,
    EditorView.updateListener.of((update) => {
      if (update.docChanged) {
        const serialized = update.state.doc
          .toJSON()
          .join(update.state.lineBreak);
        onChangeRef.current(serialized);
      }
    }),
  ];

  // Preserve exact CRLF line endings for byte-identical round-trip on disk.
  if (note.content.includes("\r\n")) {
    extensions.push(EditorState.lineSeparator.of("\r\n"));
  }

  return EditorState.create({
    doc: note.content,
    extensions,
  });
}

export const MarkdownEditor = forwardRef<
  MarkdownEditorHandle,
  MarkdownEditorProps
>(function MarkdownEditor(
  { note, mode, onChange, onAttachBytes, resolveVaultAssetUrl },
  ref,
) {
  const hostRef = useRef<HTMLDivElement | null>(null);
  const viewRef = useRef<EditorView | null>(null);
  const modeCompartmentRef = useRef<Compartment>(new Compartment());
  const onChangeRef = useRef(onChange);
  const onAttachBytesRef = useRef(onAttachBytes);
  const resolveAssetRef = useRef(resolveVaultAssetUrl);
  const initialNoteRef = useRef(note);
  const initialModeRef = useRef(mode);
  const activePathRef = useRef(note.relativePath);

  onChangeRef.current = onChange;
  onAttachBytesRef.current = onAttachBytes;
  resolveAssetRef.current = resolveVaultAssetUrl;

  const resolveImageUrlRef = useRef<ResolveImageUrl>((rawSrc: string) => {
    const resolver = resolveAssetRef.current;
    if (!resolver) {
      return null;
    }
    const vaultRel = resolveRelativeVaultPath(activePathRef.current, rawSrc);
    if (!vaultRel) {
      return null;
    }
    return resolver(vaultRel);
  });

  useImperativeHandle(
    ref,
    () => ({
      insertText(text: string) {
        const view = viewRef.current;
        if (!view || !text) {
          return;
        }
        insertAtCursor(view, text);
        view.focus();
      },
    }),
    [],
  );

  useEffect(() => {
    const parent = hostRef.current;
    if (!parent) {
      return;
    }

    const state = buildEditorState(
      initialNoteRef.current,
      initialModeRef.current,
      modeCompartmentRef.current,
      onChangeRef,
      onAttachBytesRef,
      resolveImageUrlRef.current,
    );
    const view = new EditorView({ state, parent });
    viewRef.current = view;

    return () => {
      view.destroy();
      viewRef.current = null;
    };
  }, []);

  // Reset EditorState when switching to a different Note; preserve state on in-place rename/move.
  useEffect(() => {
    const view = viewRef.current;
    if (!view || activePathRef.current === note.relativePath) {
      return;
    }
    activePathRef.current = note.relativePath;
    const currentSerialized = view.state.doc
      .toJSON()
      .join(view.state.lineBreak);
    if (currentSerialized === note.content) {
      // Same document content (renamed or moved): reconfigure Live Preview so relative image paths re-resolve.
      view.dispatch({
        effects: modeCompartmentRef.current.reconfigure(
          buildModeExtension(mode, resolveImageUrlRef.current),
        ),
      });
      return;
    }
    const nextState = buildEditorState(
      note,
      mode,
      modeCompartmentRef.current,
      onChangeRef,
      onAttachBytesRef,
      resolveImageUrlRef.current,
    );
    view.setState(nextState);
  }, [note, mode]);

  // Toggle Live Preview / Source mode via Compartment to preserve cursor, scroll, and undo history.
  useEffect(() => {
    const view = viewRef.current;
    if (!view) {
      return;
    }
    view.dispatch({
      effects: modeCompartmentRef.current.reconfigure(
        buildModeExtension(mode, resolveImageUrlRef.current),
      ),
    });
  }, [mode]);

  return (
    <div ref={hostRef} {...stylex.props(styles.host)} data-editor-mode={mode} />
  );
});
