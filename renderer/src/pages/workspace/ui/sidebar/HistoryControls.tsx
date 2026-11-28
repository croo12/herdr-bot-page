import { useSyncExternalStore } from "react";
import { ArrowLeft, ArrowRight } from "lucide-react";
import { useT } from "#shared/i18n/TranslationProvider.tsx";
import { useShortcut } from "#shared/lib/shortcuts/ShortcutsProvider.tsx";
import { IconButton } from "#shared/ui/index.tsx";
import { useStoreContext } from "../../model/store/StoreProvider.tsx";
import { useChats } from "../../model/useChats.tsx";
import { closeNewMenu } from "../../model/dialogs/dialogs-store.tsx";

export function HistoryControls({ rail }: { rail: boolean }) {
  const { t } = useT();
  const { store } = useStoreContext();
  const state = useSyncExternalStore(store.subscribe, store.getState);
  const chats = useChats();
  const previous = state.previousChats.filter((id) => chats.some((chat) => chat.id === id));
  const next = state.nextChats.filter((id) => chats.some((chat) => chat.id === id));
  function move(back: boolean) {
    const from = back ? previous : next;
    const target = from.at(-1);
    if (!target) return;
    const onto = back ? next : previous;
    const trail = state.activeChatId ? [...onto, state.activeChatId] : onto;
    closeNewMenu();
    store.setState({
      ...state,
      activeChatId: target,
      previousChats: back ? from.slice(0, -1) : trail,
      nextChats: back ? trail : from.slice(0, -1),
    });
  }
  useShortcut("history.back", "alt+arrowleft", () => move(true));
  useShortcut("history.forward", "alt+arrowright", () => move(false));
  if (rail) return null;
  return (
    <div className="hb-no-drag mr-auto flex">
      <IconButton
        size="sm"
        disabled={!previous.length}
        aria-label={t("sidebar.back")}
        onClick={() => move(true)}
      >
        <ArrowLeft size={15} />
      </IconButton>
      <IconButton
        size="sm"
        disabled={!next.length}
        aria-label={t("sidebar.forward")}
        onClick={() => move(false)}
      >
        <ArrowRight size={15} />
      </IconButton>
    </div>
  );
}
