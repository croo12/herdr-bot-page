import { DEMO_CHATS, DEMO_TRANSCRIPTS } from "../../../src/app/dev/demo-data.tsx";
import { useStoreContext } from "../../../src/pages/workspace/model/store/StoreProvider.tsx";
import { PromptCard } from "../../../src/features/answer-prompt/ui/PromptCard.tsx";
import { AttachmentChips } from "../../../src/features/compose-message/ui/AttachmentChips.tsx";
import { ReplyPreviewBar } from "../../../src/features/compose-message/ui/ReplyPreviewBar.tsx";
import { Attachments } from "../../../src/pages/workspace/ui/conversation/Attachments.tsx";
import { EmptyChat } from "../../../src/pages/workspace/ui/conversation/EmptyChat.tsx";
import { Notice } from "../../../src/pages/workspace/ui/conversation/Notice.tsx";
import { MessageBubble } from "../../../src/pages/workspace/ui/conversation/MessageBubble.tsx";
import { MessageTaskPanel } from "../../../src/pages/workspace/ui/conversation/MessageTaskPanel.tsx";
import { QuoteSelection } from "../../../src/pages/workspace/ui/conversation/QuoteSelection.tsx";
import { WorkingIndicator } from "../../../src/pages/workspace/ui/conversation/WorkingIndicator.tsx";
import { DateSeparator } from "../../../src/pages/workspace/ui/conversation/DateSeparator.tsx";
import { MarkdownView } from "../../../src/pages/workspace/ui/conversation/MarkdownView.tsx";
import { PresenceStrip } from "../../../src/pages/workspace/ui/conversation/PresenceStrip.tsx";
import { presenceMembers } from "../../../src/pages/workspace/model/status.tsx";
import { useState } from "react";
import { createAppClient, type PendingPrompt } from "#shared/api/index.tsx";

const room = DEMO_CHATS.find((chat) => chat.id === "room-checkout")!;
const forge = DEMO_CHATS.find((chat) => chat.id === "forge")!;
const entries = DEMO_TRANSCRIPTS[room.id]!;
const original = entries[0]!;
const sessionTime = Date.now();
const reply = {
  ...entries[1]!,
  replyTo: original.id,
  heldFor: ["forge"],
  late: true,
  lateAfterMs: 90000,
  reactions: [{ emoji: "👍", by: "me" }],
};
const members = DEMO_CHATS.filter((chat) => room.memberIds.includes(chat.id));
const prompt = DEMO_TRANSCRIPTS.forge!.find((entry) => entry.kind === "prompt")!;
function Approval({ answered = false }: { answered?: boolean }) {
  const { client } = useStoreContext();
  return (
    <PromptCard
      client={client}
      entry={answered ? { ...prompt, status: "answered" } : prompt}
      botChat={answered ? null : forge}
      showAuthor
    />
  );
}
function Reply() {
  return (
    <>
      <MessageBubble
        chat={room}
        entry={reply}
        grouped={false}
        showAuthorLabel
        members={members}
        entriesById={new Map([[original.id, original]])}
      />
      <QuoteSelection chatId={room.id} />
    </>
  );
}

function MultiSelectQuestion() {
  const { client } = useStoreContext();
  const question: PendingPrompt = {
    kind: "question",
    title: "검토 범위",
    header: null,
    progress: { done: 1, total: 3 },
    question: "어떤 화면을 검토할까요?",
    body: [],
    signature: "review-scope",
    multiSelect: true,
    freeTextKey: "other",
    options: [
      { key: "chat", label: "대화창", detail: "메시지와 답장", checked: true, selected: false },
      { key: "sidebar", label: "사이드바", detail: null, checked: false, selected: false },
      { key: "other", label: "직접 입력", detail: null, checked: null, selected: false },
    ],
  };
  return (
    <PromptCard
      client={client}
      entry={{ ...prompt, prompt: question }}
      botChat={{ ...forge, bot: { ...forge.bot!, pendingPrompt: question } }}
      showAuthor
    />
  );
}

function BackgroundQuestion() {
  const [opened, setOpened] = useState(false);
  const [selected, setSelected] = useState("");
  const question: PendingPrompt = {
    kind: "question",
    title: null,
    header: null,
    progress: null,
    body: [],
    multiSelect: false,
    navigation: opened ? "asyncquestion" : "questionqueue",
    signature: opened ? "platform" : "queued",
    question: opened ? "Which platform?" : "? 1 question",
    freeTextKey: null,
    options: opened
      ? [{ key: "1", label: "Windows", checked: null, selected: true, detail: null }]
      : [],
  };
  const client = createAppClient({
    subscribe: () => () => {},
    async call(method, params) {
      if (method !== "prompt.answer") throw new Error(method);
      const action = params as { action: string; signature: string; key?: string };
      if (action.action === "open" && action.signature === "queued") setOpened(true);
      if (action.action === "option" && action.signature === "platform")
        setSelected(action.key ?? "");
      return { chat: forge };
    },
  });
  return (
    <>
      <PromptCard
        client={client}
        entry={{ ...prompt, prompt: question }}
        botChat={{ ...forge, bot: { ...forge.bot!, status: "working", pendingPrompt: question } }}
      />
      <output>{selected}</output>
    </>
  );
}

function TaskState({ state }: { state: "running" | "blocked" }) {
  const entry = {
    ...original,
    task: {
      status: "in_progress" as const,
      assigneeId: forge.id,
      criteria: "변경한 화면의 검증 결과를 남겨주세요.",
      updatedAt: sessionTime,
      execution: {
        version: "v2",
        state,
        checkpoint: "대화창의 첫 번째 검사를 마쳤습니다.",
        detail: state === "blocked" ? "사용자 확인이 필요합니다." : null,
      },
    },
  };
  return <MessageTaskPanel chatId={room.id} entry={entry} members={members} onClose={() => {}} />;
}

const markdown = [
  "### 검토 결과",
  "@Forge 변경 사항을 **확인했습니다**.",
  "",
  "> 승인 후 다음 단계로 진행합니다.",
  "",
  "| 화면 | 결과 |",
  "| --- | --- |",
  "| 대화창 | 통과 |",
  "",
  "```rust",
  "let count = messages.len();",
  "```",
].join("\n");

export const scenes = {
  "empty-chat": EmptyChat,
  approval: Approval,
  "answered-approval": () => <Approval answered />,
  reply: Reply,
  question: MultiSelectQuestion,
  "background-question": BackgroundQuestion,
  "task-running": () => <TaskState state="running" />,
  "task-blocked": () => <TaskState state="blocked" />,
  markdown: () => <MarkdownView text={markdown} members={members} />,
  presence: () => <PresenceStrip members={members} presence={presenceMembers(members)} />,
  task: () => (
    <MessageTaskPanel chatId={room.id} entry={original} members={members} onClose={() => {}} />
  ),
  notice: () => (
    <Notice entry={DEMO_TRANSCRIPTS.scout!.find((entry) => entry.kind === "notice")!} />
  ),
  activity: () => (
    <>
      <DateSeparator timestampMs={sessionTime} />
      <WorkingIndicator workingBots={members.slice(0, 2)} />
    </>
  ),
  "attachment-chips": () => (
    <AttachmentChips
      attachments={[
        { path: "preview.png", filename: "preview.png", size: 12000 },
        { path: "notes.md", filename: "notes.md", size: 512 },
      ]}
      onRemove={() => {}}
    />
  ),
  "sent-attachments": () => <Attachments paths={["preview.png", "notes.md"]} />,
  "reply-preview": () => (
    <ReplyPreviewBar
      target={{ entryId: original.id, authorName: "Forge", preview: "변경 사항을 확인해 주세요." }}
      onClear={() => {}}
    />
  ),
};
