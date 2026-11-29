import { useEffect, useState } from "react";
import { useBridge } from "#shared/api/desktop/BridgeContext.tsx";
import { Dialog } from "#shared/ui/index.tsx";
import { useT } from "#shared/i18n/TranslationProvider.tsx";
import type { StagedAttachmentDraft } from "../model/draft-codec.tsx";

export function ImageDraftPreview({ file }: { file: StagedAttachmentDraft }) {
  const bridge = useBridge();
  const { t } = useT();
  const [src, setSrc] = useState("");
  const [open, setOpen] = useState(false);
  useEffect(() => {
    let active = true;
    void bridge.attachments
      .resolveMedia(file.path)
      .then((value) => {
        if (
          active &&
          value &&
          typeof value === "object" &&
          "kind" in value &&
          value.kind === "image" &&
          "dataUrl" in value &&
          typeof value.dataUrl === "string"
        )
          setSrc(value.dataUrl);
      })
      .catch(() => {});
    return () => {
      active = false;
    };
  }, [bridge, file.path]);
  if (!src) return null;
  return (
    <>
      <button
        type="button"
        aria-label={t("composer.imagePreview", { name: file.filename })}
        onClick={() => setOpen(true)}
      >
        <img src={src} alt="" className="size-10 rounded object-cover" />
      </button>
      {open && (
        <Dialog
          open
          title={file.filename}
          closeLabel={t("common.close")}
          onClose={() => setOpen(false)}
        >
          <img src={src} alt={file.filename} className="max-h-[65vh] max-w-full object-contain" />
        </Dialog>
      )}
    </>
  );
}
