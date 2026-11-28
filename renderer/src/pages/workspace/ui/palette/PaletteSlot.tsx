import { useEffect, useMemo, useRef, useState } from "react";
import type { KeyboardEvent } from "react";
import { createPortal } from "react-dom";
import { useQuery } from "@tanstack/react-query";
import { Search } from "lucide-react";
import { useActiveChat } from "../../model/useActiveChat.tsx";
import { useChats } from "../../model/useChats.tsx";
import { useTheme } from "#shared/lib/theme/useTheme.tsx";
import { useBridge } from "#shared/api/desktop/BridgeContext.tsx";
import { useStoreContext } from "../../model/store/StoreProvider.tsx";
import type { ChatSummary, MessageSearchHit } from "#shared/api/index.tsx";
import { useT } from "#shared/i18n/TranslationProvider.tsx";
import { useFocusTrap } from "#shared/lib/dom/useFocusTrap.tsx";
import { useShortcut } from "#shared/lib/shortcuts/ShortcutsProvider.tsx";
import { useDialogs } from "../dialogs/useDialogs.tsx";
import { clampIndex, moveIndex } from "#shared/lib/keyboard/list-nav.tsx";
import { PALETTE_ACTIONS, filterActions } from "../../model/palette/actions.tsx";
import type { PaletteActionDef, PaletteActionId } from "../../model/palette/actions.tsx";
import { requestJumpToMessage } from "../../model/jump-target.tsx";
import { filterChats, filterChatsByKind } from "../../model/palette/filter-chats.tsx";
import { onPaletteOpenRequested, requestPaletteOpen } from "../../model/palette/palette-bus.tsx";
import { PaletteResultRow } from "./PaletteResultRow.tsx";
import type { PaletteResult } from "./PaletteResultRow.tsx";
import { visibleTabs } from "../../model/palette/tabs.tsx";
import type { PaletteTabId } from "../../model/palette/tabs.tsx";
import styles from "./PaletteSlot.module.css";

const MESSAGE_SEARCH_DEBOUNCE_MS = 150;

/**
 * Global ⌘K command palette: search across chat names/descriptions and message content,
 * tabbed results, ⌘-digit quick picks, and the static Actions list. Mounted once by `App.tsx`. The
 * sidebar's Search button opens this via `palette-bus.tsx`'s `requestPaletteOpen()` rather than owning
 * any search UI of its own -- it's a button, not a live-filter input.
 */
export function PaletteSlot() {
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState("");
  const [activeTab, setActiveTab] = useState<PaletteTabId>("all");
  const [selectedIndex, setSelectedIndex] = useState(0);
  const [scope, setScope] = useState<string>();
  const [debounced, setDebounced] = useState("");
  const chats = useChats();
  const { activeChatId, setActiveChatId } = useActiveChat();
  const { client } = useStoreContext();
  const bridge = useBridge();
  const dialogs = useDialogs();
  const theme = useTheme();
  const { t } = useT();
  const panelRef = useRef<HTMLDivElement>(null);
  useFocusTrap(panelRef, open);

  useShortcut("palette.open", "mod+k", () => requestPaletteOpen());
  useShortcut("palette.find", "mod+f", () =>
    requestPaletteOpen(
      "",
      chats.find((chat) => chat.id === activeChatId)?.kind === "bot"
        ? undefined
        : (activeChatId ?? undefined),
    ),
  );

  useEffect(
    () =>
      onPaletteOpenRequested(({ initialQuery, chatId }) => {
        setQuery(initialQuery);
        setScope(chatId);
        setActiveTab(chatId ? "messages" : "all");
        setSelectedIndex(0);
        setOpen(true);
      }),
    [],
  );

  // Debounced, stale-response-guarded `message.search` (a real host call, not derivable from the
  // already-loaded chat list) -- re-runs only while the palette is open and the query is non-empty.
  useEffect(() => {
    const timer = setTimeout(() => setDebounced(query.trim()), MESSAGE_SEARCH_DEBOUNCE_MS);
    return () => clearTimeout(timer);
  }, [query]);
  const needle = query.trim();
  const searching = open && !!needle && (activeTab === "messages" || activeTab === "all");
  const search = useQuery({
    queryKey: ["engine", "message-search", scope ?? null, needle],
    queryFn: () => client.call("message.search", { query: needle, chatId: scope }),
    enabled: searching && needle === debounced,
    staleTime: 0,
    retry: false,
  });

  const chatMatches = useMemo(() => filterChats(chats, query), [chats, query]);
  const sortedMessageHits = useMemo(
    () => [...(search.data ?? [])].sort((a, b) => b.timestampMs - a.timestampMs),
    [search.data],
  );

  const tabs = useMemo(() => {
    const bots = chats.filter((chat) => chat.kind === "bot").length;
    const groups = chats.filter((chat) => chat.kind === "room").length;
    return scope ? ["messages" as const] : visibleTabs({ bots, groups });
  }, [chats, scope]);

  if (!tabs.includes(activeTab)) setActiveTab("all");

  const actionLabels = useMemo(
    () => new Map(PALETTE_ACTIONS.map((action) => [action.id, t(action.labelKey)])),
    [t],
  );
  const matchingActions = useMemo(
    () => filterActions(PALETTE_ACTIONS, actionLabels, query),
    [actionLabels, query],
  );

  function chatResult(chat: ChatSummary): PaletteResult {
    return { kind: "chat", chat };
  }
  function hitResult(hit: MessageSearchHit): PaletteResult {
    return { kind: "message", hit, chat: chats.find((chat) => chat.id === hit.chatId) ?? null };
  }
  function actionResult(action: PaletteActionDef): PaletteResult {
    return { kind: "action", action, label: actionLabels.get(action.id) ?? action.labelKey };
  }

  const results = useMemo<readonly PaletteResult[]>(() => {
    switch (activeTab) {
      case "messages":
        return sortedMessageHits.map(hitResult);
      case "bots":
        return filterChatsByKind(chats, query, "bot").map(chatResult);
      case "groups":
        return filterChatsByKind(chats, query, "room").map(chatResult);
      case "actions":
        return matchingActions.map(actionResult);
      case "all":
      default:
        return [
          ...chatMatches.map(chatResult),
          ...sortedMessageHits.map(hitResult),
          ...matchingActions.map(actionResult),
        ];
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps -- chatResult/hitResult/actionResult close over chats/actionLabels, already deps below
  }, [activeTab, chatMatches, sortedMessageHits, chats, query, matchingActions, actionLabels]);

  const clampedIndex = clampIndex(selectedIndex, results.length);
  // oxlint-disable-next-line react/purity -- Relative timestamps reflect the time the palette is rendered.
  const nowMs = Date.now();

  if (!open) return null;

  function close() {
    setOpen(false);
    setQuery("");
    setActiveTab("all");
    setSelectedIndex(0);
    setScope(undefined);
  }

  function runAction(id: PaletteActionId) {
    if (id === "newBot") dialogs.openNewBotDialog();
    else if (id === "newRoom") dialogs.openNewRoomDialog();
    else if (id === "settings") dialogs.openSettings();
    else if (id === "toggleTheme")
      theme.setPreference(theme.resolved === "dark" ? "light" : "dark");
  }

  function activate(result: PaletteResult) {
    if (result.kind === "chat") {
      setActiveChatId(result.chat.id);
    } else if (result.kind === "message") {
      setActiveChatId(result.hit.chatId);
      requestJumpToMessage(result.hit.chatId, result.hit.entryId);
    } else {
      runAction(result.action.id);
    }
    close();
  }

  // Attached to the scrim (not just the input) so ⌘-digit/arrow/Enter keep working after focus has
  // moved off the input -- e.g. after clicking a tab button, which is a real `<button>` and takes real
  // DOM focus. Escape lives here too (same reasoning), consolidating every palette shortcut into one
  // handler that works regardless of which inner element currently has focus.
  function onPaletteKeyDown(event: KeyboardEvent<HTMLDivElement>) {
    if (event.nativeEvent.isComposing || event.keyCode === 229) return;
    if (event.target instanceof HTMLButtonElement && (event.key === "Enter" || event.key === " "))
      return;
    if (event.key === "Escape") {
      close();
      return;
    }
    if (event.key === "ArrowDown" || event.key === "ArrowUp") {
      event.preventDefault();
      setSelectedIndex(moveIndex(clampedIndex, event.key === "ArrowDown" ? 1 : -1, results.length));
      return;
    }
    if (event.key === "Enter") {
      const result = results[clampedIndex];
      if (result != null) {
        event.preventDefault();
        activate(result);
      }
      return;
    }
    const isMod = bridge.platform === "darwin" ? event.metaKey : event.ctrlKey;
    if (isMod && /^[1-9]$/.test(event.key)) {
      const result = results[Number(event.key) - 1];
      if (result != null) {
        event.preventDefault();
        activate(result);
      }
    }
  }

  return createPortal(
    <div
      role="presentation"
      className={styles["hb-palette-scrim"]}
      onMouseDown={(event) => {
        if (event.target === event.currentTarget) close();
      }}
      onKeyDown={onPaletteKeyDown}
    >
      <div
        ref={panelRef}
        role="dialog"
        aria-modal="true"
        aria-label={t("palette.ariaLabel")}
        className={styles["hb-palette"]}
      >
        <div className={styles["hb-palette-input-row"]}>
          <Search size={18} />
          <input
            className={styles["hb-palette-input"]}
            role="combobox"
            aria-expanded
            aria-controls="palette-results"
            aria-activedescendant={
              results[clampedIndex] ? "palette-option-" + clampedIndex : undefined
            }
            aria-label={t("palette.placeholder")}
            placeholder={
              scope
                ? t("palette.inChat", {
                    name: chats.find((chat) => chat.id === scope)?.name ?? scope,
                  })
                : t("palette.placeholder")
            }
            value={query}
            onChange={(event) => {
              setQuery(event.target.value);
              setSelectedIndex(0);
            }}
          />
        </div>

        <div
          role="tablist"
          className={styles["hb-palette-tabs"]}
          aria-label={t("palette.ariaLabel")}
        >
          {tabs.map((tabId) => (
            <button
              key={tabId}
              type="button"
              role="tab"
              aria-selected={tabId === activeTab}
              className={`${styles["hb-palette-tab"]} ${tabId === activeTab ? styles["hb-palette-tab--active"] : ""}`}
              onClick={() => {
                setActiveTab(tabId);
                setSelectedIndex(0);
              }}
            >
              {t(`palette.tab.${tabId}`)}
            </button>
          ))}
        </div>

        {searching && search.isError && (
          <div role="alert">
            {search.error.message}{" "}
            <button type="button" onClick={() => void search.refetch()}>
              {t("common.retry")}
            </button>
          </div>
        )}
        {searching && search.isPending && <div role="status">{t("palette.searching")}</div>}
        <div
          id="palette-results"
          className={styles["hb-palette-results"]}
          role="listbox"
          aria-label={t("palette.ariaLabel")}
        >
          {results.length === 0 ? (
            <div className={styles["hb-palette-empty"]}>
              {!(searching && (search.isPending || search.isError)) &&
                t(query.trim().length === 0 ? "palette.empty" : "palette.noResults")}
            </div>
          ) : (
            results.map((result, index) => (
              <PaletteResultRow
                key={resultKey(result)}
                index={index}
                result={result}
                query={query}
                selected={index === clampedIndex}
                shortcutDigit={index < 9 ? index + 1 : null}
                nowMs={nowMs}
                onActivate={() => activate(result)}
              />
            ))
          )}
        </div>
      </div>
    </div>,
    document.body,
  );
}

function resultKey(result: PaletteResult): string {
  if (result.kind === "chat") return `chat:${result.chat.id}`;
  if (result.kind === "message") return `message:${result.hit.entryId}`;
  return `action:${result.action.id}`;
}
