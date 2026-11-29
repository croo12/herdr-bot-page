import { useEffect } from "react";
import type { Editor } from "@tiptap/core";
import type { AppApiClient } from "#shared/api/index.tsx";
import { useToast } from "#shared/ui/index.tsx";

/** Recall sent text from this chat, newest first. Editing a recalled draft exits browsing. */
export function usePromptRecall(editor: Editor, chatId: string, client: AppApiClient) {
  const toast = useToast();
  useEffect(() => {
    const element = editor.view.dom;
    let history: [number, string][] = [];
    let index = -1;
    let recalled = "";
    let more = true;
    let pending = false;
    let active = true;
    async function recall(previous: boolean) {
      if (pending) return;
      const before = editor.state.doc;
      const next = index + (previous ? 1 : -1);
      if (next >= history.length && more) {
        pending = true;
        try {
          const page = await client.call("chat.sentPrompts", {
            chatId,
            beforeSeq: history.at(-1)?.[0],
          });
          if (!active || editor.state.doc !== before || !editor.isFocused) return;
          history.push(...page);
          more = page.length === 50;
        } catch (error) {
          if (active) toast.show(String(error));
          return;
        } finally {
          pending = false;
        }
      }
      if (next >= history.length || next < -1) return;
      index = next;
      const text = history[index]?.[1] ?? "";
      const content = text
        .split(/\r?\n/)
        .flatMap((line, pos) => [
          ...(pos ? [{ type: "hardBreak" }] : []),
          ...(line ? [{ type: "text", text: line }] : []),
        ]);
      editor.commands.setContent({ type: "doc", content: [{ type: "paragraph", content }] });
      editor.commands.setTextSelection(editor.state.doc.content.size - 1);
      recalled = editor.getText();
    }
    function keydown(event: KeyboardEvent) {
      if (
        event.defaultPrevented ||
        event.isComposing ||
        editor.view.composing ||
        !editor.isEditable ||
        event.ctrlKey ||
        event.shiftKey ||
        event.altKey ||
        event.metaKey
      )
        return;
      if (event.key !== "ArrowUp" && event.key !== "ArrowDown") return;
      if (index >= 0 && editor.getText() !== recalled) index = -1;
      if (index < 0) {
        if (!editor.isEmpty || event.key !== "ArrowUp") return;
        history = [];
        more = true;
      }
      event.preventDefault();
      event.stopPropagation();
      void recall(event.key === "ArrowUp");
    }
    element.addEventListener("keydown", keydown, true);
    return () => {
      active = false;
      element.removeEventListener("keydown", keydown, true);
    };
  }, [editor, chatId, client, toast]);
}
