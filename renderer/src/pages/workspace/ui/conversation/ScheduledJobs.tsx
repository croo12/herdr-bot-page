import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import type { Automation, ChatSummary } from "#shared/api/index.tsx";
import { useT } from "#shared/i18n/TranslationProvider.tsx";
import { Button, Select, TextArea, TextField } from "#shared/ui/index.tsx";
import { useChatMembers } from "../../model/useChat.tsx";
import { useStoreContext } from "../../model/store/StoreProvider.tsx";
import { engineKey } from "../../model/store/queries.tsx";
import { requestJumpToMessage } from "../../model/jump-target.tsx";

export function ScheduledJobs({ chat, close }: { chat: ChatSummary; close(): void }) {
  const { t } = useT();
  const { client } = useStoreContext();
  const cache = useQueryClient();
  const members = useChatMembers(chat);
  const [chosen, setChosen] = useState("");
  const botId = chosen || members[0]?.id || "";
  const [prompt, setPrompt] = useState("");
  const [time, setTime] = useState("");
  const [repeat, setRepeat] = useState("once");
  const [minutes, setMinutes] = useState("60");
  const queryKey = [...engineKey, "automations", chat.id];
  const list = useQuery({
    queryKey,
    queryFn: () => client.call("automation.list", { chatId: chat.id }),
    refetchInterval: 3000,
  });
  const create = useMutation({
    mutationFn: () =>
      client.call("automation.create", {
        chatId: chat.id,
        botId,
        prompt,
        firstAt: new Date(time).getTime(),
        intervalMinutes: repeat === "once" ? null : Number(minutes),
      }),
    onSuccess: () => {
      setPrompt("");
      return cache.invalidateQueries({ queryKey });
    },
  });
  return (
    <div className="grid max-h-[65vh] gap-4 overflow-y-auto">
      {members.length > 0 && !chat.archived ? (
        <form
          className="grid gap-2"
          onSubmit={(event) => {
            event.preventDefault();
            if (!create.isPending) create.mutate();
          }}
        >
          <Select
            label={t("schedule.bot")}
            value={botId}
            options={members.map((bot) => ({ value: bot.id, label: bot.name }))}
            onChange={setChosen}
          />
          <TextArea
            label={t("schedule.prompt")}
            required
            value={prompt}
            onChange={(event) => setPrompt(event.target.value)}
          />
          <TextField
            type="datetime-local"
            label={t("schedule.time")}
            required
            value={time}
            onChange={(event) => setTime(event.target.value)}
          />
          <Select
            label={t("schedule.repeat")}
            value={repeat}
            onChange={setRepeat}
            options={["once", "interval"].map((value) => ({
              value,
              label: t("schedule." + value),
            }))}
          />
          {repeat === "interval" && (
            <TextField
              type="number"
              min={1}
              max={525600}
              required
              label={t("schedule.minutes")}
              value={minutes}
              onChange={(event) => setMinutes(event.target.value)}
            />
          )}
          <Button type="submit" disabled={!prompt.trim() || !time || create.isPending}>
            {t("schedule.create")}
          </Button>
        </form>
      ) : (
        <p>{t("schedule.noMembers")}</p>
      )}
      {create.error && <p role="alert">{create.error.message}</p>}
      {list.error && <p role="alert">{list.error.message}</p>}
      {list.data?.length === 0 && <p>{t("schedule.none")}</p>}
      {list.data?.map((job) => (
        <Job
          key={job.id}
          job={job}
          name={members.find((member) => member.id === job.botId)?.name ?? job.botId}
          close={close}
        />
      ))}
    </div>
  );
}

function Job({ job, name, close }: { job: Automation; name: string; close(): void }) {
  const { client } = useStoreContext();
  const { t, locale } = useT();
  const cache = useQueryClient();
  const [expanded, setExpanded] = useState(false);
  const historyKey = [...engineKey, "automation-history", job.id];
  const history = useQuery({
    queryKey: historyKey,
    queryFn: () => client.call("automation.history", { id: job.id }),
    enabled: expanded,
    refetchInterval: expanded ? 3000 : false,
  });
  const action = useMutation({
    mutationFn: (command: "run" | "pause" | "delete") => {
      if (command === "pause")
        return client.call("automation.pause", { id: job.id, paused: !job.paused });
      return client.call(command === "run" ? "automation.run" : "automation.delete", {
        id: job.id,
      });
    },
    onSuccess: async () => {
      await Promise.all([
        cache.invalidateQueries({ queryKey: [...engineKey, "automations", job.chatId] }),
        cache.invalidateQueries({ queryKey: historyKey }),
      ]);
    },
  });
  const displayTime = (at: number) => new Date(at).toLocaleString(locale);
  return (
    <section className="grid gap-2 rounded border p-3">
      <strong>{name}</strong>
      <p className="whitespace-pre-wrap break-words">{job.prompt}</p>
      <small>
        {job.paused
          ? t("schedule.paused")
          : job.nextAt === null
            ? t("schedule.finished")
            : t("schedule.next") + " " + displayTime(job.nextAt)}
        {job.intervalMinutes !== null && " · " + t("schedule.minutes") + " " + job.intervalMinutes}
      </small>
      <div className="flex flex-wrap gap-2">
        <Button size="sm" disabled={action.isPending} onClick={() => action.mutate("run")}>
          {t("schedule.run")}
        </Button>
        {job.nextAt !== null && (
          <Button size="sm" disabled={action.isPending} onClick={() => action.mutate("pause")}>
            {t(job.paused ? "schedule.resume" : "schedule.pause")}
          </Button>
        )}
        <Button
          size="sm"
          variant="secondary"
          aria-expanded={expanded}
          onClick={() => setExpanded(!expanded)}
        >
          {t("schedule.history")}
        </Button>
        <Button
          size="sm"
          variant="ghost"
          disabled={action.isPending}
          onClick={() => action.mutate("delete")}
        >
          {t("schedule.delete")}
        </Button>
      </div>
      {action.error && <p role="alert">{action.error.message}</p>}
      {expanded && (
        <ul>
          {history.error && <li role="alert">{history.error.message}</li>}
          {history.data?.length === 0 && <li>{t("schedule.noHistory")}</li>}
          {history.data?.map((run, index) => (
            <li key={run.entryId ?? run.started + "-" + index}>
              {displayTime(run.started)}{" "}
              {run.entryId ? (
                <Button
                  size="sm"
                  onClick={() => {
                    close();
                    requestJumpToMessage(job.chatId, run.entryId!);
                  }}
                >
                  {t("schedule.jump")}
                </Button>
              ) : (
                t("schedule.missing")
              )}
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
