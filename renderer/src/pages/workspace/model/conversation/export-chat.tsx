import type { AppApiClient, ChatSummary, TranscriptEntry } from "#shared/api/index.tsx";
import { getAuthor, getRawText, getPrompt } from "#shared/api/transcript/entry-shapes.tsx";

export async function readConversation(client: AppApiClient, chatId: string) {
  const pages: TranscriptEntry[][] = [];
  let beforeSeq: number | undefined;
  do {
    const page = await client.call("transcript.page", { chatId, beforeSeq, limit: 200 });
    pages.push([...page.entries]);
    if (page.nextBeforeSeq == null) break;
    if (beforeSeq != null && page.nextBeforeSeq >= beforeSeq)
      throw Error("Invalid transcript cursor");
    beforeSeq = page.nextBeforeSeq;
  } while (beforeSeq !== undefined);
  return pages.reverse().flat();
}

export function exportConversation(
  chat: ChatSummary,
  entries: readonly TranscriptEntry[],
  format: "md" | "json",
  me: string,
) {
  if (format === "json") return JSON.stringify({ chat, entries }, null, 2);
  const messages = entries.map((entry) => {
    const speaker = getAuthor(entry)?.name ?? (entry.kind === "message" ? me : entry.kind);
    const body = getRawText(entry) ?? getPrompt(entry)?.question ?? "";
    return (
      "## " +
      speaker +
      " · " +
      new Date(entry.timestampMs).toISOString() +
      "\n\n" +
      body +
      (entry.task
        ? "\n\n- [" + (entry.task.status === "completed" ? "x" : " ") + "] " + entry.task.criteria
        : "")
    );
  });
  return ["# " + chat.name, ...messages].join("\n\n") + "\n";
}
