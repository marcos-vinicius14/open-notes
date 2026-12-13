import * as stylex from "@stylexjs/stylex";
import {
  ChevronDown,
  ChevronRight,
  FileText,
  Folder,
  FolderPlus,
  MoreHorizontal,
  Plus,
} from "lucide-react";
import { useEffect, useMemo, useRef, useState } from "react";
import { formatIpcError, type TreeEntry } from "../ipc";
import { tokens } from "../styles/tokens.stylex";

interface FileTreeProps {
  entries: TreeEntry[];
  activeNotePath: string | null;
  onSelectNote: (relativePath: string) => void;
  isCreatingNote: boolean;
  onStartCreateNote: () => void;
  onCancelCreateNote: () => void;
  onCreateNote: (
    name: string,
    parentRelativePath?: string | null,
  ) => Promise<boolean>;
  onCreateFolder: (
    name: string,
    parentRelativePath?: string | null,
  ) => Promise<string>;
  onRenameEntry: (relativePath: string, newName: string) => Promise<string>;
  onRequestMoveEntry: (entry: TreeEntry) => void;
  onRequestDeleteEntry: (entry: TreeEntry) => void;
}

interface VisibleNode {
  entry: TreeEntry;
  depth: number;
  parentPath: string | null;
}

interface CreateDraft {
  kind: "note" | "folder";
  parentPath: string | null;
}

interface ContextMenuState {
  entry: TreeEntry;
  x: number;
  y: number;
}

const styles = stylex.create({
  container: {
    flex: 1,
    minHeight: 0,
    display: "flex",
    flexDirection: "column",
  },
  sectionHeader: {
    display: "flex",
    alignItems: "center",
    justifyContent: "space-between",
    paddingTop: tokens.space3,
    paddingBottom: tokens.space1,
    paddingInline: tokens.space3,
  },
  sectionTitle: {
    fontSize: "11px",
    fontWeight: 600,
    letterSpacing: "0.05em",
    textTransform: "uppercase",
    color: tokens.textMuted,
  },
  headerActions: {
    display: "inline-flex",
    alignItems: "center",
    gap: "2px",
  },
  iconActionButton: {
    display: "inline-flex",
    alignItems: "center",
    justifyContent: "center",
    width: "24px",
    height: "24px",
    borderRadius: tokens.radiusSm,
    borderWidth: 0,
    backgroundColor: {
      default: "transparent",
      ":hover": tokens.bgHover,
    },
    color: tokens.textSecondary,
    cursor: "pointer",
    outlineStyle: { default: "none", ":focus-visible": "solid" },
    outlineWidth: "2px",
    outlineColor: tokens.focusRing,
    outlineOffset: "2px",
  },
  createForm: {
    paddingInline: tokens.space2,
    paddingBottom: tokens.space2,
    display: "flex",
    flexDirection: "column",
    gap: tokens.space1,
  },
  createContextLabel: {
    fontSize: "11px",
    color: tokens.textMuted,
    paddingInline: "2px",
  },
  inlineInput: {
    width: "100%",
    paddingBlock: "5px",
    paddingInline: tokens.space2,
    borderRadius: tokens.radiusSm,
    borderWidth: "1px",
    borderStyle: "solid",
    borderColor: tokens.borderStrong,
    backgroundColor: tokens.bgSurface,
    color: tokens.textPrimary,
    fontSize: "13px",
    outlineStyle: { default: "none", ":focus-visible": "solid" },
    outlineWidth: "2px",
    outlineColor: tokens.focusRing,
    outlineOffset: "1px",
  },
  inlineError: {
    fontSize: "12px",
    color: tokens.textError,
    paddingInline: "2px",
  },
  treeList: {
    flex: 1,
    overflowY: "auto",
    paddingInline: tokens.space2,
    paddingBottom: tokens.space3,
  },
  emptyText: {
    paddingInline: tokens.space2,
    paddingBlock: tokens.space2,
    fontSize: "13px",
    color: tokens.textMuted,
  },
  row: {
    position: "relative",
    display: "flex",
    alignItems: "center",
    gap: "6px",
    width: "100%",
    paddingBlock: "4px",
    paddingRight: "4px",
    borderRadius: tokens.radiusSm,
    backgroundColor: {
      default: "transparent",
      ":hover": tokens.bgHover,
    },
    color: tokens.textSecondary,
    fontSize: "13.5px",
    lineHeight: 1.4,
    cursor: "pointer",
    userSelect: "none",
    outlineStyle: { default: "none", ":focus-visible": "solid" },
    outlineWidth: "2px",
    outlineColor: tokens.focusRing,
    outlineOffset: "-2px",
  },
  rowIndent: (depth: number) => ({
    paddingLeft: `${10 + depth * 14}px`,
  }),
  rowNested: {
    boxShadow: `inset 1px 0 0 ${tokens.borderSubtle}`,
  },
  rowSelected: {
    backgroundColor: tokens.bgActive,
    color: tokens.textPrimary,
    fontWeight: 500,
    boxShadow: `inset 2px 0 0 ${tokens.accent}`,
  },
  iconSlot: {
    display: "inline-flex",
    alignItems: "center",
    justifyContent: "center",
    width: "16px",
    flexShrink: 0,
    color: tokens.textMuted,
  },
  iconSlotSelected: {
    color: tokens.accent,
  },
  label: {
    overflow: "hidden",
    textOverflow: "ellipsis",
    whiteSpace: "nowrap",
    flex: 1,
  },
  rowMenuButton: {
    display: "inline-flex",
    alignItems: "center",
    justifyContent: "center",
    width: "24px",
    height: "24px",
    flexShrink: 0,
    borderRadius: tokens.radiusSm,
    borderWidth: 0,
    backgroundColor: {
      default: "transparent",
      ":hover": tokens.bgSurface,
    },
    color: tokens.textMuted,
    cursor: "pointer",
    outlineStyle: { default: "none", ":focus-visible": "solid" },
    outlineWidth: "2px",
    outlineColor: tokens.focusRing,
    outlineOffset: "1px",
  },
  renameForm: {
    flex: 1,
    display: "flex",
    flexDirection: "column",
    gap: "2px",
  },
  contextMenu: {
    position: "fixed",
    zIndex: 50,
    minWidth: "164px",
    padding: "4px",
    borderRadius: tokens.radiusMd,
    borderWidth: "1px",
    borderStyle: "solid",
    borderColor: tokens.borderStrong,
    backgroundColor: tokens.bgSurface,
    boxShadow: "0 8px 24px rgba(24, 18, 14, 0.16)",
    display: "flex",
    flexDirection: "column",
    gap: "2px",
  },
  menuItem: {
    display: "flex",
    alignItems: "center",
    justifyContent: "space-between",
    width: "100%",
    paddingBlock: "6px",
    paddingInline: tokens.space2,
    borderRadius: tokens.radiusSm,
    borderWidth: 0,
    backgroundColor: {
      default: "transparent",
      ":hover": tokens.bgHover,
    },
    color: tokens.textPrimary,
    fontSize: "13px",
    textAlign: "left",
    cursor: "pointer",
    outlineStyle: { default: "none", ":focus-visible": "solid" },
    outlineWidth: "2px",
    outlineColor: tokens.focusRing,
    outlineOffset: "-1px",
  },
  menuItemDanger: {
    color: tokens.textError,
  },
  menuHint: {
    fontSize: "11px",
    fontFamily: tokens.fontMono,
    color: tokens.textMuted,
  },
  menuDivider: {
    height: "1px",
    backgroundColor: tokens.borderSubtle,
    marginBlock: "2px",
  },
});

function flattenVisible(
  entries: TreeEntry[],
  expanded: Set<string>,
  depth = 0,
  parentPath: string | null = null,
): VisibleNode[] {
  const result: VisibleNode[] = [];
  for (const entry of entries) {
    result.push({ entry, depth, parentPath });
    if (entry.kind === "folder" && expanded.has(entry.relativePath)) {
      result.push(
        ...flattenVisible(
          entry.children,
          expanded,
          depth + 1,
          entry.relativePath,
        ),
      );
    }
  }
  return result;
}

function isEditableTarget(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) {
    return false;
  }
  const tag = target.tagName;
  return (
    tag === "INPUT" ||
    tag === "TEXTAREA" ||
    tag === "SELECT" ||
    target.isContentEditable
  );
}

export function FileTree({
  entries,
  activeNotePath,
  onSelectNote,
  isCreatingNote,
  onStartCreateNote,
  onCancelCreateNote,
  onCreateNote,
  onCreateFolder,
  onRenameEntry,
  onRequestMoveEntry,
  onRequestDeleteEntry,
}: FileTreeProps) {
  const [expandedFolders, setExpandedFolders] = useState<Set<string>>(
    () => new Set(),
  );
  const [focusedPath, setFocusedPath] = useState<string | null>(null);
  const [createDraft, setCreateDraft] = useState<CreateDraft | null>(null);
  const [createName, setCreateName] = useState("");
  const [createError, setCreateError] = useState<string | null>(null);
  const [isSubmittingCreate, setIsSubmittingCreate] = useState(false);

  const [renamingEntry, setRenamingEntry] = useState<TreeEntry | null>(null);
  const [renameValue, setRenameValue] = useState("");
  const [renameError, setRenameError] = useState<string | null>(null);
  const [isSubmittingRename, setIsSubmittingRename] = useState(false);

  const [contextMenu, setContextMenu] = useState<ContextMenuState | null>(null);

  const itemRefs = useRef<Map<string, HTMLDivElement>>(new Map());
  const createInputRef = useRef<HTMLInputElement | null>(null);
  const renameInputRef = useRef<HTMLInputElement | null>(null);
  const menuRef = useRef<HTMLDivElement | null>(null);

  const visibleNodes = useMemo(
    () => flattenVisible(entries, expandedFolders),
    [entries, expandedFolders],
  );

  // Sync external `isCreatingNote` trigger (e.g. Ctrl+N or EmptyEditorState button).
  useEffect(() => {
    if (isCreatingNote) {
      setCreateDraft((prev) => prev ?? { kind: "note", parentPath: null });
    } else {
      setCreateDraft((prev) =>
        prev?.kind === "note" && prev.parentPath === null ? null : prev,
      );
    }
  }, [isCreatingNote]);

  useEffect(() => {
    if (createDraft) {
      setCreateName("");
      setCreateError(null);
      createInputRef.current?.focus();
    }
  }, [createDraft]);

  useEffect(() => {
    if (renamingEntry) {
      setRenameValue(renamingEntry.name);
      setRenameError(null);
      renameInputRef.current?.focus();
      renameInputRef.current?.select();
    }
  }, [renamingEntry]);

  // Close context menu on outside click or Escape, and focus first item when opened.
  useEffect(() => {
    if (!contextMenu) {
      return;
    }
    const firstItem =
      menuRef.current?.querySelector<HTMLButtonElement>('[role="menuitem"]');
    firstItem?.focus();

    const handlePointerDown = (event: MouseEvent) => {
      if (
        menuRef.current &&
        event.target instanceof Node &&
        !menuRef.current.contains(event.target)
      ) {
        setContextMenu(null);
      }
    };
    const handleEscape = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        setContextMenu(null);
      }
    };
    window.addEventListener("mousedown", handlePointerDown);
    window.addEventListener("keydown", handleEscape);
    return () => {
      window.removeEventListener("mousedown", handlePointerDown);
      window.removeEventListener("keydown", handleEscape);
    };
  }, [contextMenu]);

  const effectiveFocusedPath =
    focusedPath &&
    visibleNodes.some((n) => n.entry.relativePath === focusedPath)
      ? focusedPath
      : (activeNotePath ?? visibleNodes[0]?.entry.relativePath ?? null);

  const focusNode = (relativePath: string) => {
    setFocusedPath(relativePath);
    itemRefs.current.get(relativePath)?.focus();
  };

  const expandFolder = (relativePath: string) => {
    setExpandedFolders((prev) => {
      if (prev.has(relativePath)) {
        return prev;
      }
      const next = new Set(prev);
      next.add(relativePath);
      return next;
    });
  };

  const toggleFolder = (relativePath: string) => {
    setExpandedFolders((prev) => {
      const next = new Set(prev);
      if (next.has(relativePath)) {
        next.delete(relativePath);
      } else {
        next.add(relativePath);
      }
      return next;
    });
  };

  const startCreate = (kind: "note" | "folder", parentPath: string | null) => {
    setContextMenu(null);
    setRenamingEntry(null);
    if (parentPath) {
      expandFolder(parentPath);
    }
    setCreateDraft({ kind, parentPath });
  };

  const cancelCreate = () => {
    setCreateDraft(null);
    setCreateName("");
    setCreateError(null);
    if (isCreatingNote) {
      onCancelCreateNote();
    }
  };

  const startRename = (entry: TreeEntry) => {
    setContextMenu(null);
    cancelCreate();
    setRenamingEntry(entry);
  };

  const openMenuAt = (entry: TreeEntry, x: number, y: number) => {
    const clampedX = Math.min(x, Math.max(8, window.innerWidth - 180));
    const clampedY = Math.min(y, Math.max(8, window.innerHeight - 220));
    setContextMenu({ entry, x: clampedX, y: clampedY });
  };

  const handleTreeKeyDown = (
    event: React.KeyboardEvent<HTMLDivElement>,
    index: number,
  ) => {
    if (
      isEditableTarget(event.target) ||
      event.ctrlKey ||
      event.metaKey ||
      event.altKey
    ) {
      return;
    }

    const node = visibleNodes[index];
    if (!node) {
      return;
    }

    const targetFolderForCreate =
      node.entry.kind === "folder" ? node.entry.relativePath : node.parentPath;

    switch (event.key) {
      case "ArrowDown":
      case "j": {
        event.preventDefault();
        const next = visibleNodes[index + 1];
        if (next) {
          focusNode(next.entry.relativePath);
        }
        break;
      }
      case "ArrowUp":
      case "k": {
        event.preventDefault();
        const prev = visibleNodes[index - 1];
        if (prev) {
          focusNode(prev.entry.relativePath);
        }
        break;
      }
      case "ArrowRight":
      case "l": {
        event.preventDefault();
        if (node.entry.kind === "folder") {
          if (!expandedFolders.has(node.entry.relativePath)) {
            toggleFolder(node.entry.relativePath);
          } else if (node.entry.children.length > 0) {
            focusNode(node.entry.children[0].relativePath);
          }
        }
        break;
      }
      case "ArrowLeft":
      case "h": {
        event.preventDefault();
        if (
          node.entry.kind === "folder" &&
          expandedFolders.has(node.entry.relativePath)
        ) {
          toggleFolder(node.entry.relativePath);
        } else if (node.parentPath) {
          focusNode(node.parentPath);
        }
        break;
      }
      case "Enter":
      case " ":
      case "o": {
        event.preventDefault();
        if (node.entry.kind === "folder") {
          toggleFolder(node.entry.relativePath);
        } else {
          onSelectNote(node.entry.relativePath);
        }
        break;
      }
      case "a": {
        event.preventDefault();
        startCreate("note", targetFolderForCreate);
        break;
      }
      case "A": {
        event.preventDefault();
        startCreate("folder", targetFolderForCreate);
        break;
      }
      case "r": {
        event.preventDefault();
        startRename(node.entry);
        break;
      }
      case "m": {
        event.preventDefault();
        onRequestMoveEntry(node.entry);
        break;
      }
      case "d": {
        event.preventDefault();
        onRequestDeleteEntry(node.entry);
        break;
      }
      default:
        break;
    }
  };

  const handleCreateSubmit = async (
    event: React.FormEvent<HTMLFormElement>,
  ) => {
    event.preventDefault();
    if (!createDraft || isSubmittingCreate) {
      return;
    }
    const trimmed = createName.trim();
    if (!trimmed) {
      setCreateError(
        createDraft.kind === "note"
          ? "Please enter a Note name."
          : "Please enter a folder name.",
      );
      return;
    }
    setIsSubmittingCreate(true);
    setCreateError(null);
    try {
      if (createDraft.kind === "note") {
        const created = await onCreateNote(trimmed, createDraft.parentPath);
        if (created) {
          if (createDraft.parentPath) {
            expandFolder(createDraft.parentPath);
          }
          cancelCreate();
        }
      } else {
        const folderPath = await onCreateFolder(
          trimmed,
          createDraft.parentPath,
        );
        if (createDraft.parentPath) {
          expandFolder(createDraft.parentPath);
        }
        expandFolder(folderPath);
        cancelCreate();
      }
    } catch (err) {
      setCreateError(formatIpcError(err));
    } finally {
      setIsSubmittingCreate(false);
    }
  };

  const handleRenameSubmit = async (
    event: React.FormEvent<HTMLFormElement>,
  ) => {
    event.preventDefault();
    if (!renamingEntry || isSubmittingRename) {
      return;
    }
    const trimmed = renameValue.trim();
    if (!trimmed) {
      setRenameError("Name cannot be empty.");
      return;
    }
    setIsSubmittingRename(true);
    setRenameError(null);
    try {
      const nextPath = await onRenameEntry(renamingEntry.relativePath, trimmed);
      setRenamingEntry(null);
      setFocusedPath(nextPath);
    } catch (err) {
      setRenameError(formatIpcError(err));
    } finally {
      setIsSubmittingRename(false);
    }
  };

  const handleMenuKeyDown = (event: React.KeyboardEvent<HTMLDivElement>) => {
    const items = Array.from(
      menuRef.current?.querySelectorAll<HTMLButtonElement>(
        '[role="menuitem"]',
      ) ?? [],
    );
    if (items.length === 0) {
      return;
    }
    const currentIndex = items.indexOf(
      document.activeElement as HTMLButtonElement,
    );
    if (event.key === "ArrowDown" || event.key === "j") {
      event.preventDefault();
      items[(currentIndex + 1) % items.length]?.focus();
    } else if (event.key === "ArrowUp" || event.key === "k") {
      event.preventDefault();
      items[(currentIndex - 1 + items.length) % items.length]?.focus();
    }
  };

  return (
    <div {...stylex.props(styles.container)}>
      <div {...stylex.props(styles.sectionHeader)}>
        <span {...stylex.props(styles.sectionTitle)}>Notes</span>
        <div {...stylex.props(styles.headerActions)}>
          <button
            type="button"
            onClick={() => startCreate("folder", null)}
            aria-label="New Folder"
            title="New Folder (A)"
            {...stylex.props(styles.iconActionButton)}
          >
            <FolderPlus size={15} aria-hidden="true" />
          </button>
          <button
            type="button"
            onClick={() => {
              onStartCreateNote();
              startCreate("note", null);
            }}
            aria-label="New Note"
            title="New Note (Ctrl+N)"
            {...stylex.props(styles.iconActionButton)}
          >
            <Plus size={15} aria-hidden="true" />
          </button>
        </div>
      </div>

      {createDraft && (
        <form
          onSubmit={(e) => void handleCreateSubmit(e)}
          {...stylex.props(styles.createForm)}
        >
          {createDraft.parentPath && (
            <span {...stylex.props(styles.createContextLabel)}>
              In {createDraft.parentPath}/
            </span>
          )}
          <input
            ref={createInputRef}
            type="text"
            name={createDraft.kind === "note" ? "noteName" : "folderName"}
            autoComplete="off"
            value={createName}
            onChange={(event) => {
              setCreateName(event.target.value);
              if (createError) {
                setCreateError(null);
              }
            }}
            onKeyDown={(event) => {
              if (event.key === "Escape") {
                event.preventDefault();
                cancelCreate();
              }
            }}
            placeholder={
              createDraft.kind === "note" ? "Note name…" : "Folder name…"
            }
            aria-label={
              createDraft.kind === "note" ? "New Note name" : "New Folder name"
            }
            disabled={isSubmittingCreate}
            {...stylex.props(styles.inlineInput)}
          />
          {createError && (
            <div role="alert" {...stylex.props(styles.inlineError)}>
              {createError}
            </div>
          )}
        </form>
      )}

      <div
        role="tree"
        aria-label="Vault Notes"
        {...stylex.props(styles.treeList)}
      >
        {visibleNodes.length === 0 ? (
          <div {...stylex.props(styles.emptyText)}>No Notes yet.</div>
        ) : (
          visibleNodes.map((node, index) => {
            const { entry, depth } = node;
            const isFolder = entry.kind === "folder";
            const isExpanded =
              isFolder && expandedFolders.has(entry.relativePath);
            const isSelected =
              !isFolder && activeNotePath === entry.relativePath;
            const isFocusable = effectiveFocusedPath === entry.relativePath;
            const isRenaming =
              renamingEntry?.relativePath === entry.relativePath;
            const isMenuOpen =
              contextMenu?.entry.relativePath === entry.relativePath;

            return (
              <div
                key={entry.relativePath}
                ref={(el) => {
                  if (el) {
                    itemRefs.current.set(entry.relativePath, el);
                  } else {
                    itemRefs.current.delete(entry.relativePath);
                  }
                }}
                role="treeitem"
                aria-level={depth + 1}
                aria-expanded={isFolder ? isExpanded : undefined}
                aria-selected={isSelected}
                tabIndex={isFocusable ? 0 : -1}
                onFocus={() => setFocusedPath(entry.relativePath)}
                onClick={() => {
                  if (isRenaming) {
                    return;
                  }
                  setFocusedPath(entry.relativePath);
                  if (isFolder) {
                    toggleFolder(entry.relativePath);
                  } else {
                    onSelectNote(entry.relativePath);
                  }
                }}
                onContextMenu={(event) => {
                  event.preventDefault();
                  setFocusedPath(entry.relativePath);
                  openMenuAt(entry, event.clientX, event.clientY);
                }}
                onKeyDown={(event) => handleTreeKeyDown(event, index)}
                {...stylex.props(
                  styles.row,
                  styles.rowIndent(depth),
                  depth > 0 && !isSelected && styles.rowNested,
                  isSelected && styles.rowSelected,
                )}
              >
                <span
                  {...stylex.props(
                    styles.iconSlot,
                    isSelected && styles.iconSlotSelected,
                  )}
                  aria-hidden="true"
                >
                  {isFolder ? (
                    isExpanded ? (
                      <ChevronDown size={14} />
                    ) : (
                      <ChevronRight size={14} />
                    )
                  ) : (
                    <FileText size={14} />
                  )}
                </span>
                {isFolder && (
                  <span {...stylex.props(styles.iconSlot)} aria-hidden="true">
                    <Folder size={14} />
                  </span>
                )}

                {isRenaming ? (
                  <form
                    onSubmit={(e) => void handleRenameSubmit(e)}
                    onClick={(e) => e.stopPropagation()}
                    {...stylex.props(styles.renameForm)}
                  >
                    <input
                      ref={renameInputRef}
                      type="text"
                      value={renameValue}
                      aria-label={`Rename ${entry.name}`}
                      disabled={isSubmittingRename}
                      onChange={(e) => {
                        setRenameValue(e.target.value);
                        if (renameError) {
                          setRenameError(null);
                        }
                      }}
                      onKeyDown={(e) => {
                        e.stopPropagation();
                        if (e.key === "Escape") {
                          e.preventDefault();
                          setRenamingEntry(null);
                        }
                      }}
                      {...stylex.props(styles.inlineInput)}
                    />
                    {renameError && (
                      <div role="alert" {...stylex.props(styles.inlineError)}>
                        {renameError}
                      </div>
                    )}
                  </form>
                ) : (
                  <>
                    <span {...stylex.props(styles.label)}>{entry.name}</span>
                    <button
                      type="button"
                      tabIndex={-1}
                      aria-haspopup="menu"
                      aria-expanded={isMenuOpen}
                      aria-label={`Actions for ${entry.name}`}
                      onClick={(event) => {
                        event.stopPropagation();
                        setFocusedPath(entry.relativePath);
                        if (isMenuOpen) {
                          setContextMenu(null);
                          return;
                        }
                        const rect =
                          event.currentTarget.getBoundingClientRect();
                        openMenuAt(entry, rect.left, rect.bottom + 4);
                      }}
                      {...stylex.props(styles.rowMenuButton)}
                    >
                      <MoreHorizontal size={14} aria-hidden="true" />
                    </button>
                  </>
                )}
              </div>
            );
          })
        )}
      </div>

      {contextMenu && (
        <div
          ref={menuRef}
          role="menu"
          aria-label={`Actions for ${contextMenu.entry.name}`}
          onKeyDown={handleMenuKeyDown}
          style={{ left: `${contextMenu.x}px`, top: `${contextMenu.y}px` }}
          {...stylex.props(styles.contextMenu)}
        >
          {contextMenu.entry.kind === "folder" && (
            <>
              <button
                type="button"
                role="menuitem"
                onClick={() =>
                  startCreate("note", contextMenu.entry.relativePath)
                }
                {...stylex.props(styles.menuItem)}
              >
                <span>New Note</span>
                <span {...stylex.props(styles.menuHint)}>a</span>
              </button>
              <button
                type="button"
                role="menuitem"
                onClick={() =>
                  startCreate("folder", contextMenu.entry.relativePath)
                }
                {...stylex.props(styles.menuItem)}
              >
                <span>New Folder</span>
                <span {...stylex.props(styles.menuHint)}>A</span>
              </button>
              <div role="separator" {...stylex.props(styles.menuDivider)} />
            </>
          )}
          <button
            type="button"
            role="menuitem"
            onClick={() => startRename(contextMenu.entry)}
            {...stylex.props(styles.menuItem)}
          >
            <span>Rename</span>
            <span {...stylex.props(styles.menuHint)}>r</span>
          </button>
          <button
            type="button"
            role="menuitem"
            onClick={() => {
              const target = contextMenu.entry;
              setContextMenu(null);
              onRequestMoveEntry(target);
            }}
            {...stylex.props(styles.menuItem)}
          >
            <span>Move to…</span>
            <span {...stylex.props(styles.menuHint)}>m</span>
          </button>
          <div role="separator" {...stylex.props(styles.menuDivider)} />
          <button
            type="button"
            role="menuitem"
            onClick={() => {
              const target = contextMenu.entry;
              setContextMenu(null);
              onRequestDeleteEntry(target);
            }}
            {...stylex.props(styles.menuItem, styles.menuItemDanger)}
          >
            <span>Delete</span>
            <span {...stylex.props(styles.menuHint)}>d</span>
          </button>
        </div>
      )}
    </div>
  );
}
