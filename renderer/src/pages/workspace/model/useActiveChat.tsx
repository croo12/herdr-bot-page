import { useCallback, useSyncExternalStore } from "react";
import { closeNewMenu } from "./dialogs/dialogs-store.tsx";
import { useStoreContext } from "./store/StoreProvider.tsx";

export function useActiveChat() {
  const { store } = useStoreContext();
  const activeChatId = useSyncExternalStore(store.subscribe, () => store.getState().activeChatId);
  const setActiveChatId = useCallback(
    (chatId: string | null) => {
      const state = store.getState();
      closeNewMenu();
      if (state.activeChatId !== chatId)
        store.setState({
          ...state,
          activeChatId: chatId,
          previousChats: state.activeChatId
            ? [...state.previousChats, state.activeChatId].slice(-100)
            : state.previousChats,
          nextChats: [],
        });
    },
    [store],
  );
  return { activeChatId, setActiveChatId };
}
