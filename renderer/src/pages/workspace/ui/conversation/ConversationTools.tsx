import { useState } from "react";
import { useMutation, useQuery } from "@tanstack/react-query";
import { ScheduledJobs } from "./ScheduledJobs.tsx";
import { isBotConversation } from "../../model/useChat.tsx";
import { CalendarClock, Download, ListChecks, Search } from "lucide-react";
import { useBridge } from "#shared/api/desktop/BridgeContext.tsx";
import type { ChatSummary } from "#shared/api/index.tsx";
import { useT } from "#shared/i18n/TranslationProvider.tsx";
import { Button, Dialog, IconButton, Select, Spinner } from "#shared/ui/index.tsx";
import { useStoreContext } from "../../model/store/StoreProvider.tsx";
import { engineKey } from "../../model/store/queries.tsx";
import { exportConversation, readConversation } from "../../model/conversation/export-chat.tsx";
import { requestPaletteOpen } from "../../model/palette/palette-bus.tsx";
import { requestJumpToMessage } from "../../model/jump-target.tsx";

export function ConversationTools({ chat }: { chat: ChatSummary }) {
  const { t } = useT();
  const [view, setView] = useState<"tasks" | "export" | "schedule" | null>(null);
  return (
    <>
      <IconButton
        size="sm"
        aria-label={t("conversation.find")}
        onClick={() => requestPaletteOpen("", chat.id)}
      >
        <Search size={16} />
      </IconButton>
      {!chat.archived && !isBotConversation(chat) && (
        <IconButton size="sm" aria-label={t("schedule.title")} onClick={() => setView("schedule")}>
          <CalendarClock size={16} />
        </IconButton>
      )}
      {chat.kind === "room" && (
        <IconButton size="sm" aria-label={t("conversation.tasks")} onClick={() => setView("tasks")}>
          <ListChecks size={16} />
        </IconButton>
      )}
      <IconButton size="sm" aria-label={t("conversation.export")} onClick={() => setView("export")}>
        <Download size={16} />
      </IconButton>
      {view && (
        <Dialog
          open
          onClose={() => setView(null)}
          closeLabel={t("common.close")}
          title={t(
            view === "schedule"
              ? "schedule.title"
              : view === "tasks"
                ? "conversation.tasks"
                : "conversation.export",
          )}
        >
          {view === "schedule" ? (
            <ScheduledJobs chat={chat} close={() => setView(null)} />
          ) : view === "tasks" ? (
            <TaskList chat={chat} close={() => setView(null)} />
          ) : (
            <ExportChat chat={chat} close={() => setView(null)} />
          )}
        </Dialog>
      )}
    </>
  );
}

function ExportChat({ chat, close }: { chat: ChatSummary; close(): void }) {
  const { client } = useStoreContext();
  const bridge = useBridge();
  const { t } = useT();
  const [format, setFormat] = useState<"md" | "json">("md");
  const save = useMutation({
    mutationFn: async () => {
      const entries = await readConversation(client, chat.id);
      const name = chat.name.replace(/[<>:"/\\|?*]/g, "_").slice(0, 100) || "conversation";
      return bridge.saveTextFile(
        name + "." + format,
        exportConversation(chat, entries, format, t("common.me")),
      );
    },
    onSuccess: (saved) => {
      if (saved) close();
    },
  });
  return (
    <div className="grid gap-4">
      <Select
        label={t("conversation.fileFormat")}
        value={format}
        onChange={(value) => setFormat(value === "json" ? "json" : "md")}
        options={[
          { value: "md", label: "Markdown" },
          { value: "json", label: "JSON" },
        ]}
      />
      <Button disabled={save.isPending} onClick={() => save.mutate()}>
        {t("conversation.export")}
      </Button>
      {save.error && <p role="alert">{save.error.message}</p>}
    </div>
  );
}

function TaskList({ chat, close }: { chat: ChatSummary; close(): void }) {
  const { client } = useStoreContext();
  const { t } = useT();
  const [filter, setFilter] = useState("all");
  const query = useQuery({
    queryKey: [...engineKey, "tasks", chat.id],
    queryFn: () => client.call("task.list", { chatId: chat.id }),
    staleTime: 0,
  });
  const entries = query.data?.filter((entry) => filter === "all" || entry.task?.status === filter);
  return (
    <div className="grid gap-3">
      <Select
        label={t("conversation.taskStatus")}
        value={filter}
        onChange={setFilter}
        options={[
          { value: "all", label: t("palette.tab.all") },
          ...(["open", "in_progress", "completed"] as const).map((value) => ({
            value,
            label: t(`conversation.taskStatus.${value}`),
          })),
        ]}
      />
      {query.isPending && <Spinner />}
      {query.error && (
        <p role="alert">
          {query.error.message}{" "}
          <Button onClick={() => void query.refetch()}>{t("common.retry")}</Button>
        </p>
      )}
      {entries?.length === 0 && <p>{t("conversation.noTasks")}</p>}
      {entries?.map((entry) => (
        <button
          className="grid gap-1 rounded border p-2 text-left"
          type="button"
          key={entry.id}
          onClick={() => {
            close();
            requestJumpToMessage(chat.id, entry.id);
          }}
        >
          <strong>{entry.task?.criteria}</strong>
          <span>
            {entry.task && t(`conversation.taskStatus.${entry.task.status}`)} ·{" "}
            {entry.task?.assigneeId ?? t("conversation.taskUnassigned")}
          </span>
        </button>
      ))}
    </div>
  );
}
