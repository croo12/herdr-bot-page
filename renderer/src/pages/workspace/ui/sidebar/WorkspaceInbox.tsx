import { draftPreview } from "#features/compose-message";
import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { Inbox } from "lucide-react";
import { useT } from "#shared/i18n/TranslationProvider.tsx";
import { Button, Dialog, IconButton, Select, Spinner } from "#shared/ui/index.tsx";
import { useBookmarks } from "../../model/useBookmarks.tsx";
import { useActiveChat } from "../../model/useActiveChat.tsx";
import { useChats } from "../../model/useChats.tsx";
import { useStoreContext } from "../../model/store/StoreProvider.tsx";
import { engineKey } from "../../model/store/queries.tsx";
import { requestJumpToMessage } from "../../model/jump-target.tsx";
import { useShortcut } from "#shared/lib/shortcuts/ShortcutsProvider.tsx";

export function WorkspaceInbox() {
  const { t } = useT();
  const [open, setOpen] = useState(false);
  useShortcut("workspace.inbox", "mod+shift+i", () => setOpen(true));
  return (
    <>
      <IconButton size="sm" aria-label={t("sidebar.inbox")} onClick={() => setOpen(true)}>
        <Inbox size={16} />
      </IconButton>
      {open && (
        <Dialog
          open
          title={t("sidebar.inbox")}
          closeLabel={t("common.close")}
          onClose={() => setOpen(false)}
        >
          <InboxItems close={() => setOpen(false)} />
        </Dialog>
      )}
    </>
  );
}

function InboxItems({ close }: { close(): void }) {
  const { t } = useT();
  const { client, drafts } = useStoreContext();
  const chats = useChats();
  const { setActiveChatId } = useActiveChat();
  const [view, setView] = useState("requests");
  const prompts = useQuery({
    queryKey: [...engineKey, "pending-prompts"],
    queryFn: () => client.call("prompt.pendingLocations", undefined),
    staleTime: 0,
  });
  const { list: bookmarks } = useBookmarks();
  const list = view === "saved" ? bookmarks : prompts;
  const remote = view === "saved" || view === "requests";
  const rows =
    view === "saved"
      ? (bookmarks.data ?? []).flatMap((item) => {
          const chat = chats.find((chat) => chat.id === item.chatId);
          return chat ? [{ ...item, label: chat.name, text: item.preview }] : [];
        })
      : view === "requests"
        ? (prompts.data ?? []).map((item) => ({
            chatId: item.chatId,
            entryId: item.entryId,
            label: item.botName,
            text: item.question,
          }))
        : chats
            .filter((chat) =>
              view === "drafts"
                ? !!drafts.get(chat.id)
                : view === "working"
                  ? chat.kind === "bot" && (chat.isRunning || !!chat.currentActivity)
                  : chat.hasUnread,
            )
            .map((chat) => ({
              chatId: chat.id,
              entryId: null,
              label: chat.name,
              text:
                view === "drafts"
                  ? draftPreview(drafts.get(chat.id))
                  : view === "working"
                    ? chat.bot?.cwd
                    : chat.lastMessagePreview,
            }));
  return (
    <div className="grid gap-3">
      <Select
        label={t("sidebar.filter")}
        value={view}
        onChange={setView}
        options={["requests", "working", "unread", "drafts", "saved"].map((value) => ({
          value,
          label: t("sidebar.inbox." + value),
        }))}
      />
      {remote && list.isPending ? (
        <Spinner />
      ) : remote && list.error ? (
        <p role="alert">
          {list.error.message}{" "}
          <Button onClick={() => void list.refetch()}>{t("common.retry")}</Button>
        </p>
      ) : rows.length === 0 ? (
        <p>{t("sidebar.inbox.empty")}</p>
      ) : (
        rows.map((row) => (
          <button
            type="button"
            key={row.entryId ?? row.chatId}
            className="grid gap-1 rounded border p-2 text-left"
            onClick={() => {
              close();
              setActiveChatId(row.chatId);
              if (row.entryId) requestJumpToMessage(row.chatId, row.entryId);
            }}
          >
            <strong>{row.label}</strong>
            <span className="truncate">{row.text}</span>
          </button>
        ))
      )}
    </div>
  );
}
