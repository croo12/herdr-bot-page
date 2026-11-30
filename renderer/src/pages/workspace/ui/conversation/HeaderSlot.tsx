import { ExternalLink } from "lucide-react";
import { isBotConversation, useChat, useChatMembers } from "../../model/useChat.tsx";
import { useStatus } from "../../model/useStatus.tsx";
import { useStoreContext } from "../../model/store/StoreProvider.tsx";
import { resolvePersonaColor } from "#shared/ui/avatar-colors.tsx";
import { useT } from "#shared/i18n/TranslationProvider.tsx";
import { useInfoPanel } from "#shared/ui/PanelHost.tsx";
import { Avatar, IconButton, useToast } from "#shared/ui/index.tsx";
import { useDialogs } from "../dialogs/useDialogs.tsx";
import { ConversationTools } from "./ConversationTools.tsx";
import { PresenceStrip } from "./PresenceStrip.tsx";
import styles from "./ConversationSlot.module.css";

export function HeaderSlot({ chatId }: { chatId: string }) {
  const chat = useChat(chatId);
  const members = useChatMembers(chat);
  const status = useStatus(chat);
  const { client } = useStoreContext();
  const { t } = useT();
  const toast = useToast();
  const info = useInfoPanel();
  const dialogs = useDialogs();
  if (!chat) return null;
  const observing = isBotConversation(chat);
  const peer = chat.kind === "direct" && !observing && !chat.archived ? members[0] : undefined;
  const subtitle = chat.archived
    ? t("conversation.archived")
    : observing
      ? t("conversation.observer")
      : status.presence
          .map(
            (member) =>
              member.phrase && t(`conversation.status.${member.phrase}`, { name: member.name }),
          )
          .filter(Boolean)
          .join(" · ");
  const identity = (
    <>
      {chat.kind === "direct" && !observing ? (
        <Avatar
          kind="bot"
          color={resolvePersonaColor(peer?.avatarColor)}
          name={chat.name}
          size="sm"
        />
      ) : (
        <Avatar
          kind="room"
          members={members.map((member) => ({
            color: resolvePersonaColor(member.avatarColor),
            name: member.name,
          }))}
          size="sm"
        />
      )}
      <span className={styles["hb-conversation-title"]}>{chat.name}</span>
      {chat.kind === "direct" && subtitle && (
        <span className={styles["hb-conversation-subtitle"]}>{subtitle}</span>
      )}
    </>
  );
  return (
    <>
      <div className={styles["hb-conversation-header-row"]}>
        {observing ? (
          <div className={styles["hb-conversation-header"]}>{identity}</div>
        ) : (
          <button
            type="button"
            className={styles["hb-conversation-header"]}
            disabled={chat.kind === "direct" && !peer}
            aria-label={t("conversation.viewSettings") + " · " + chat.name}
            onClick={() => {
              if (info.isOpen) info.close();
              else if (peer) dialogs.openBotInfo(peer.id);
              else dialogs.openRoomInfo(chat.id);
            }}
          >
            {identity}
          </button>
        )}
        <div className={styles["hb-conversation-header-actions"]}>
          <ConversationTools key={chat.id} chat={chat} />
          {peer && (
            <IconButton
              size="sm"
              aria-label={t("conversation.openInHerdr")}
              onClick={() =>
                void client
                  .call("bot.focus", { botId: peer.id })
                  .catch((error) => toast.show(String(error)))
              }
            >
              <ExternalLink size={16} />
            </IconButton>
          )}
        </div>
      </div>
      {chat.kind === "room" && <PresenceStrip members={members} presence={status.presence} />}
    </>
  );
}
