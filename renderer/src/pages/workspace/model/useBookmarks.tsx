import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useStoreContext } from "./store/StoreProvider.tsx";
import { engineKey } from "./store/queries.tsx";
const key = [...engineKey, "bookmarks"] as const;
export function useBookmarks() {
  const { client } = useStoreContext();
  const cache = useQueryClient();
  const list = useQuery({
    queryKey: key,
    queryFn: () => client.call("bookmark.list", undefined),
    staleTime: 0,
  });
  const change = useMutation({
    mutationFn: (params: { chatId: string; entryId: string; saved: boolean }) =>
      client.call("bookmark.set", params),
    onSuccess: () => cache.invalidateQueries({ queryKey: key }),
  });
  return { list, change };
}
