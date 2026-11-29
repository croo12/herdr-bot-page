import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useStoreContext } from "../../model/store/StoreProvider.tsx";
import { engineKey } from "../../model/store/queries.tsx";
import { useT } from "#shared/i18n/TranslationProvider.tsx";
import { Button, Dialog, Spinner } from "#shared/ui/index.tsx";

export function WorkspaceChanges({ botId }: { botId: string }) {
  const { client } = useStoreContext();
  const { t } = useT();
  const [open, setOpen] = useState(false);
  const changes = useQuery({
    queryKey: [...engineKey, "workspace-changes", botId],
    queryFn: () => client.call("bot.workspaceChanges", { botId }),
    enabled: open,
    staleTime: 0,
    retry: false,
  });
  return (
    <>
      <Button variant="secondary" onClick={() => setOpen(true)}>
        {t("workspace.changes")}
      </Button>
      {open && (
        <Dialog
          open
          title={t("workspace.changes")}
          closeLabel={t("common.close")}
          onClose={() => setOpen(false)}
        >
          <Button disabled={changes.isFetching} onClick={() => void changes.refetch()}>
            {t("workspace.refresh")}
          </Button>
          {changes.isFetching && <Spinner />}
          {changes.error && <p role="alert">{changes.error.message}</p>}
          {changes.data && (
            <pre className="max-h-[60vh] overflow-auto p-2 text-xs">{changes.data}</pre>
          )}
        </Dialog>
      )}
    </>
  );
}
