import { useState } from "react";
import { MessageSquarePlus, MoreHorizontal, Reply, SmilePlus } from "lucide-react";
import { useStoreContext } from "../../model/store/StoreProvider.tsx";
import { useT } from "#shared/i18n/TranslationProvider.tsx";
import { IconButton, Menu, MenuItem, useToast } from "#shared/ui/index.tsx";
import { setReplyTarget } from "#features/compose-message";
import { useBookmarks } from "../../model/useBookmarks.tsx";
import { ThreadDialog } from "./ThreadDialog.tsx";
import { ReactionPicker } from "./ReactionPicker.tsx";
import styles from "./HoverActions.module.css";

function BookmarkItem({
  chatId,
  entryId,
  close,
}: {
  chatId: string;
  entryId: string;
  close(): void;
}) {
  const { list, change } = useBookmarks();
  const { t } = useT();
  const toast = useToast();
  const saved = list.data?.some((item) => item.chatId === chatId && item.entryId === entryId);
  return (
    <MenuItem
      disabled={list.isPending || change.isPending}
      onSelect={() => {
        if (list.error) {
          toast.show(list.error.message);
          void list.refetch();
          return;
        }
        change.mutate(
          { chatId, entryId, saved: !saved },
          { onSuccess: close, onError: (error) => toast.show(error.message) },
        );
      }}
    >
      {t(saved ? "conversation.unsave" : "conversation.save")}
    </MenuItem>
  );
}

export interface HoverActionsProps {
  readonly chatId: string;
  readonly entryId: string;
  readonly authorName: string;
  /** Plain-text (already markdown-stripped-ish is fine, a raw preview is good enough) preview for the
   * composer's quote strip and for "Copy". */
  readonly previewText: string;
  /** Whose message this is -- picks between the two aria-label variants ("Reply to
   * Agent message" / "Reply to your message"). */
  readonly isMine: boolean;
  /** Whether the owning row is currently hovered/focused -- visibility is driven from here rather than a
   * CSS `:hover` on this subtree directly, since a popover opened from inside it portals to
   * `document.body` and would otherwise fall outside any `:hover`-based reveal the moment the pointer
   * moves onto the popover itself. */
  readonly hovered: boolean;
  readonly threadRootId: string;
  readonly readOnly?: boolean;
  readonly onTrack?: () => void;
}

/** The floating 3-icon toolbar revealed on hover over a message bubble: react, reply, and a
 * "more" menu (Start a thread / Copy). Visibility is pure CSS (`:hover`/`:focus-within` in the row's own
 * stylesheet) -- this component only owns the popovers' open/closed state. */
export function HoverActions({
  chatId,
  entryId,
  authorName,
  previewText,
  isMine,
  hovered,
  threadRootId,
  onTrack,
  readOnly,
}: HoverActionsProps) {
  const toast = useToast();
  const { client } = useStoreContext();
  const { t } = useT();
  const [threadOpen, setThreadOpen] = useState(false);
  const [openPopover, setOpenPopover] = useState<{
    kind: "react" | "more";
    anchor: HTMLButtonElement;
  } | null>(null);

  function reply() {
    setReplyTarget(chatId, { entryId, authorName, preview: previewText });
  }

  async function copyText() {
    try {
      await navigator.clipboard.writeText(previewText);
      toast.show(t("conversation.copied"));
    } catch (error) {
      toast.show(String(error));
    }
  }

  const visible = hovered || openPopover != null;

  return (
    <div
      className={`${styles["hb-hover-actions"]} ${visible ? styles["hb-hover-actions--visible"] : ""}`}
    >
      {!readOnly && (
        <>
          <span className={styles["hb-hover-actions-anchor"]}>
            <IconButton
              size="sm"
              aria-label={t("conversation.addReaction")}
              onClick={(event) => setOpenPopover({ kind: "react", anchor: event.currentTarget })}
            >
              <SmilePlus size={15} />
            </IconButton>
          </span>
          <IconButton
            size="sm"
            aria-label={t(isMine ? "conversation.replyToYou" : "conversation.replyToAgent")}
            onClick={reply}
          >
            <Reply size={15} />
          </IconButton>
        </>
      )}
      <span className={styles["hb-hover-actions-anchor"]}>
        <IconButton
          size="sm"
          aria-label={t("conversation.moreActions")}
          onClick={(event) => setOpenPopover({ kind: "more", anchor: event.currentTarget })}
        >
          <MoreHorizontal size={15} />
        </IconButton>
      </span>

      {threadOpen && (
        <ThreadDialog chatId={chatId} rootId={threadRootId} onClose={() => setThreadOpen(false)} />
      )}
      {openPopover?.kind === "react" && (
        <ReactionPicker
          open
          anchor={{ kind: "element", element: openPopover.anchor, placement: "bottom-end" }}
          onClose={() => setOpenPopover(null)}
          onPick={(emoji) =>
            void client
              .call("message.react", { chatId, entryId, emoji })
              .catch((error) => toast.show(String(error)))
          }
        />
      )}
      {openPopover?.kind === "more" && (
        <Menu
          open
          onClose={() => setOpenPopover(null)}
          anchor={{ kind: "element", element: openPopover.anchor, placement: "bottom-end" }}
          aria-label={t("conversation.moreActions")}
        >
          {!readOnly && (
            <BookmarkItem chatId={chatId} entryId={entryId} close={() => setOpenPopover(null)} />
          )}
          {onTrack && (
            <MenuItem
              onSelect={() => {
                setOpenPopover(null);
                onTrack();
              }}
            >
              {t("conversation.trackTask")}
            </MenuItem>
          )}
          <MenuItem
            icon={<MessageSquarePlus size={14} />}
            onSelect={() => {
              setOpenPopover(null);
              setThreadOpen(true);
            }}
          >
            {t("conversation.openThread")}
          </MenuItem>
          <MenuItem
            onSelect={() => {
              setOpenPopover(null);
              void copyText();
            }}
          >
            {t("conversation.copy")}
          </MenuItem>
        </Menu>
      )}
    </div>
  );
}
