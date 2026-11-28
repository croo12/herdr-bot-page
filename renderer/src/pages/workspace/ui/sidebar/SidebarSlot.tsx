import { Plus, Search, Settings } from "lucide-react";
import type { KeyboardEvent } from "react";
import { Fragment } from "react";
import { useActiveChat } from "../../model/useActiveChat.tsx";
import { useChatsQuery } from "../../model/useChats.tsx";
import { usePins } from "../../model/usePins.tsx";
import { useT } from "#shared/i18n/TranslationProvider.tsx";
import { Avatar, Button, Spinner } from "#shared/ui/index.tsx";
import type { SidebarMode } from "../../model/layout/sidebar-width.tsx";
import { useDialogs } from "../dialogs/useDialogs.tsx";
import { requestPaletteOpen } from "../../model/palette/palette-bus.tsx";
import { moveIndex } from "#shared/lib/keyboard/list-nav.tsx";
import { orderChats, visibleChats } from "../../model/sidebar/order-chats.tsx";
import { HistoryControls } from "./HistoryControls.tsx";
import { WorkspaceInbox } from "./WorkspaceInbox.tsx";
import { SidebarRow } from "./SidebarRow.tsx";
import styles from "./SidebarSlot.module.css";

export interface SidebarSlotProps {
  readonly mode: SidebarMode;
}

/**
 * The sidebar's chat list, search entry point, new-chat entry point, and settings entry point.
 * `mode` is shell-owned (see `pages/workspace/model/layout/useSidebarLayout.tsx`) -- this only renders
 * differently per mode, it never duplicates the resize/rail-snap/⌘B logic that already lives there.
 */
export function SidebarSlot({ mode }: SidebarSlotProps) {
  const { t, locale } = useT();
  const dialogs = useDialogs();
  const query = useChatsQuery();
  const chats = query.data ?? [];
  const { activeChatId, setActiveChatId } = useActiveChat();
  const pins = usePins();
  const rail = mode === "rail";

  const visible = visibleChats(chats, activeChatId);
  const { pinned, rest } = orderChats(visible, pins.pinnedChatIds);
  const sections = [
    { label: t("sidebar.pinnedSectionLabel"), rows: pinned, pinned: true },
    {
      label: t("dialogs.conversations"),
      rows: rest.filter((chat) => chat.kind !== "bot"),
      pinned: false,
    },
    {
      label: t("dialogs.botDirectory"),
      rows: rest.filter((chat) => chat.kind === "bot"),
      pinned: false,
    },
  ];
  // Genuinely no chats at all (onboarding state) -- not "every chat happens to be hidden right now",
  // which should still show the (empty) list chrome rather than the "create your first bot" prompt.
  const isEmpty = chats.length === 0;

  function onListKeyDown(event: KeyboardEvent<HTMLDivElement>) {
    if (
      event.key !== "ArrowDown" &&
      event.key !== "ArrowUp" &&
      event.key !== "Home" &&
      event.key !== "End"
    )
      return;
    const items = [...event.currentTarget.querySelectorAll<HTMLElement>('[role="option"]')];
    if (items.length === 0) return;
    event.preventDefault();
    const currentIndex = items.indexOf(document.activeElement as HTMLElement);
    const nextIndex =
      event.key === "Home"
        ? 0
        : event.key === "End"
          ? items.length - 1
          : moveIndex(currentIndex, event.key === "ArrowDown" ? 1 : -1, items.length);
    items[nextIndex]?.focus();
  }

  return (
    <nav
      className={`${styles["hb-sidebar"]} ${rail ? styles["hb-sidebar--rail"] : ""}`}
      aria-label={t("shell.sidebar.ariaLabel")}
    >
      <div className={`${styles["hb-sidebar-header"]} hb-drag`}>
        <HistoryControls rail={rail} />
        {!rail && (
          <button
            type="button"
            className="hb-no-drag"
            title={t("sidebar.newChat")}
            aria-label={t("sidebar.newChat")}
            onClick={() => dialogs.openNewChatMenu()}
          >
            <Plus size={20} />
          </button>
        )}
      </div>

      <div className={styles.tools}>
        <button
          className={styles["hb-sidebar-search"]}
          type="button"
          aria-label={t("sidebar.search")}
          title={t("sidebar.search")}
          onClick={() => requestPaletteOpen()}
        >
          <Search size={14} />
          {!rail && <span>{t("sidebar.search")}</span>}
        </button>
        <WorkspaceInbox />
      </div>
      {query.isPending ? (
        <Spinner />
      ) : query.isError && !query.data ? (
        <div role="alert">
          {query.error.message}{" "}
          <Button onClick={() => void query.refetch()}>{t("common.retry")}</Button>
        </div>
      ) : isEmpty ? (
        <div className={styles["hb-sidebar-list"]}>
          <button
            type="button"
            className={`${styles["hb-sidebar-row"]} hb-no-drag`}
            onClick={() => dialogs.openNewChatMenu()}
          >
            <Avatar kind="user" label="+" size="md" />
            <div className={styles["hb-sidebar-row-main"]}>
              <div className={styles["hb-sidebar-row-name"]}>{t("sidebar.createFirstBot")}</div>
            </div>
          </button>
        </div>
      ) : (
        <>
          <div
            className={styles["hb-sidebar-list"]}
            role="listbox"
            tabIndex={-1}
            aria-label={t("shell.sidebar.ariaLabel")}
            onKeyDown={onListKeyDown}
          >
            {sections
              .filter((section) => section.rows.length > 0)
              .map((section) => (
                <Fragment key={section.label}>
                  {!rail && (
                    <div className={styles["hb-sidebar-section-label"]}>{section.label}</div>
                  )}
                  {section.rows.map((chat) => (
                    <SidebarRow
                      key={chat.id}
                      chat={chat}
                      rail={rail}
                      locale={locale}
                      selected={chat.id === activeChatId}
                      isPinned={section.pinned}
                      onSelect={() => setActiveChatId(chat.id)}
                      onTogglePin={() => pins.togglePin(chat.id)}
                    />
                  ))}
                </Fragment>
              ))}
          </div>
        </>
      )}

      <div className={styles["hb-sidebar-footer"]}>
        {rail ? (
          <div className={styles["hb-sidebar-rail-footer"]}>
            <button
              type="button"
              className={`${styles["hb-sidebar-rail-footer-button"]} hb-no-drag`}
              aria-label={t("sidebar.newChat")}
              title={t("sidebar.newChat")}
              onClick={() => dialogs.openNewChatMenu()}
            >
              <Plus size={18} />
            </button>
            <button
              type="button"
              className={`${styles["hb-sidebar-rail-footer-button"]} hb-no-drag`}
              aria-label={t("sidebar.settings")}
              title={t("sidebar.settings")}
              onClick={() => dialogs.openSettings()}
            >
              <Settings size={16} />
            </button>
          </div>
        ) : (
          <button
            type="button"
            className={`${styles["hb-sidebar-footer-button"]} hb-no-drag`}
            aria-label={t("sidebar.settings")}
            onClick={() => dialogs.openSettings()}
          >
            <Settings size={16} />
            <span>{t("sidebar.settings")}</span>
          </button>
        )}
      </div>
    </nav>
  );
}
