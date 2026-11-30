import { useStoreContext } from "../../model/store/StoreProvider.tsx";
import { useT } from "#shared/i18n/TranslationProvider.tsx";
import { Badge } from "#shared/ui/index.tsx";
import { groupReactions } from "#shared/api/transcript/entry-shapes.tsx";
import type { EntryReaction } from "#shared/api/transcript/entry-shapes.tsx";
import styles from "./Reactions.module.css";

export interface ReactionsProps {
  readonly chatId: string;
  readonly entryId: string;
  readonly reactions: readonly EntryReaction[];
  readonly align: "start" | "end";
  readonly readOnly?: boolean;
}

/** The reaction pill row directly under a message bubble: emoji + count, mine
 * highlighted. Clicking a pill toggles your own reaction for that emoji. */
export function Reactions({ chatId, entryId, reactions, align, readOnly }: ReactionsProps) {
  const { client } = useStoreContext();
  const { t } = useT();
  const groups = groupReactions(reactions);
  if (groups.length === 0) return null;

  return (
    <div
      className={styles["hb-reactions"]}
      style={{ justifyContent: align === "end" ? "flex-end" : "flex-start" }}
    >
      {groups.map((group) => (
        <Badge
          key={group.emoji}
          as={readOnly ? "span" : "button"}
          tone={group.mine ? "accent-mine" : "accent"}
          aria-label={t("conversation.reactedAriaLabel", { emoji: group.emoji })}
          onClick={() => void client.call("message.react", { chatId, entryId, emoji: group.emoji })}
        >
          {group.emoji} {group.count}
        </Badge>
      ))}
    </div>
  );
}
