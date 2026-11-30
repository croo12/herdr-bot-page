import type { ChatSummary, TranscriptEntry } from "#shared/api/index.tsx";
import { DEMO_CHATS } from "../../src/app/dev/demo-data.tsx";
import { createFakeAppApi } from "../../src/app/dev/fake-app-api.tsx";

export function observerApi() {
  const scout = DEMO_CHATS.find((chat) => chat.id === "scout")!;
  const forge = DEMO_CHATS.find((chat) => chat.id === "forge")!;
  const conversation: ChatSummary = {
    ...forge,
    id: "direct-scout-forge",
    name: "Scout ↔ Forge",
    kind: "direct",
    includesUser: false,
    memberIds: [scout.id, forge.id],
    awaitingUserResponse: null,
    lastMessagePreview: "테스트 실행 승인을 요청했습니다.",
    bot: null,
  };
  const entries: TranscriptEntry[] = [
    {
      id: "request",
      kind: "send-message",
      seq: 1,
      timestampMs: forge.lastActivityAt,
      author: { id: scout.id, name: scout.name },
      message: { type: "text", content: "변경한 테스트를 실행해 주세요." },
    },
    {
      id: "permission",
      kind: "prompt",
      seq: 2,
      timestampMs: forge.lastActivityAt,
      author: { id: forge.id, name: forge.name },
      requestedReviewer: scout.id,
      prompt: {
        ...forge.bot!.pendingPrompt!,
        question: "테스트를 실행할까요?",
        body: ["cargo test"],
      },
      status: "pending",
      replyTo: "request",
    },
  ];
  return createFakeAppApi(
    [
      scout,
      { ...forge, awaitingUserResponse: null, bot: { ...forge.bot!, pendingPrompt: null } },
      conversation,
    ],
    { [conversation.id]: entries },
  );
}
