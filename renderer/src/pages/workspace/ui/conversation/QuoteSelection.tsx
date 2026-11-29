import { useEffect, useState } from "react";
import { quoteInDraft } from "#features/compose-message";
import { useT } from "#shared/i18n/TranslationProvider.tsx";
import { Button } from "#shared/ui/index.tsx";
import { useStoreContext } from "../../model/store/StoreProvider.tsx";

export function QuoteSelection({ chatId }: { chatId: string }) {
  const { drafts } = useStoreContext();
  const { t } = useT();
  const [selected, setSelected] = useState("");
  useEffect(() => {
    function read() {
      const selection = document.getSelection();
      const node = selection?.rangeCount ? selection.getRangeAt(0).commonAncestorContainer : null;
      const element = node instanceof Element ? node : node?.parentElement;
      setSelected(
        element?.closest("[data-quote-chat]")?.getAttribute("data-quote-chat") === chatId
          ? (selection?.toString().trim() ?? "")
          : "",
      );
    }
    document.addEventListener("selectionchange", read);
    return () => document.removeEventListener("selectionchange", read);
  }, [chatId]);
  return selected ? (
    <div className="sticky bottom-2 z-10 text-center">
      <Button
        size="sm"
        onMouseDown={(event) => event.preventDefault()}
        onClick={() => {
          drafts.set(chatId, quoteInDraft(drafts.get(chatId), selected));
          document.getSelection()?.removeAllRanges();
          document.querySelector<HTMLElement>('[contenteditable="true"].tiptap')?.focus();
        }}
      >
        {t("schedule.quote")}
      </Button>
    </div>
  ) : null;
}
