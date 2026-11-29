import { useState } from "react";
import { QueryClientProvider } from "@tanstack/react-query";
import { DEMO_CHATS } from "../../../src/app/dev/demo-data.tsx";
import type { ChatSummary } from "#shared/api/index.tsx";
import { useT } from "#shared/i18n/TranslationProvider.tsx";
import {
  chatsKey,
  createWorkspaceQueryClient,
} from "../../../src/pages/workspace/model/store/queries.tsx";
import { WorkspaceLayout } from "../../../src/pages/workspace/ui/WorkspaceLayout.tsx";
import { DirectoryField } from "../../../src/pages/workspace/ui/dialogs/DirectoryField.tsx";
import { AdoptAgentSection } from "../../../src/pages/workspace/ui/dialogs/AdoptAgentSection.tsx";
import { OnboardingEmptyState } from "../../../src/pages/workspace/ui/dialogs/OnboardingEmptyState.tsx";

function OnboardingConversation({ stage }: { stage: "briefing" | "failed" }) {
  const [cache] = useState(() => {
    const client = createWorkspaceQueryClient();
    const bot = DEMO_CHATS.find((chat) => chat.id === "atlas")!;
    const direct: ChatSummary = {
      ...bot,
      id: "onboarding-direct",
      kind: "direct",
      name: "Atlas DM",
      memberIds: [bot.id],
      includesUser: true,
      bot: null,
      lastMessagePreview: null,
    };
    const roster: ChatSummary[] = [
      direct,
      {
        ...bot,
        bot: {
          ...bot.bot!,
          onboarding: {
            stage,
            requestId: "visual-onboarding",
            locale: "ko",
            error: stage === "failed" ? "작업 폴더를 열 수 없습니다." : null,
          },
        },
      },
    ];
    client.setQueryData(chatsKey, roster);
    return client;
  });
  return (
    <QueryClientProvider client={cache}>
      <WorkspaceLayout />
    </QueryClientProvider>
  );
}

function InvalidDirectory() {
  const { t } = useT();
  const [value, setValue] = useState("C:/projects/missing");
  return (
    <DirectoryField
      label={t("dialogs.new.cwd")}
      value={value}
      onChange={setValue}
      invalidMessage={t("dialogs.new.cwdInvalid")}
    />
  );
}

function AdoptAgent() {
  const [paneId, setPaneId] = useState<string | null>(null);
  return <AdoptAgentSection adoptPaneId={paneId} onChange={setPaneId} />;
}

export const scenes = {
  "first-bot": OnboardingEmptyState,
  "onboarding-briefing": () => <OnboardingConversation stage="briefing" />,
  "onboarding-failed": () => <OnboardingConversation stage="failed" />,
  "directory-invalid": InvalidDirectory,
  "adopt-agent": AdoptAgent,
};
