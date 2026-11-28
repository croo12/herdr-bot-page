import { useState } from "react";
import { BookOpen } from "lucide-react";
import { Button, Dialog, IconButton, TextArea, TextField } from "#shared/ui/index.tsx";
import { useT } from "#shared/i18n/TranslationProvider.tsx";

interface Template {
  id: string;
  name: string;
  text: string;
}
const storageKey = "herdr-bot.prompt-templates";
function readTemplates(): Template[] {
  const data: unknown = JSON.parse(localStorage.getItem(storageKey) ?? "[]");
  return Array.isArray(data)
    ? data.filter(
        (item): item is Template =>
          item &&
          typeof item.id === "string" &&
          typeof item.name === "string" &&
          typeof item.text === "string",
      )
    : [];
}

export function SavedPrompts({
  insert,
  disabled,
}: {
  insert: (text: string) => void;
  disabled: boolean;
}) {
  const { t } = useT();
  const [open, setOpen] = useState(false);
  return (
    <>
      <IconButton
        aria-label={t("composer.templates")}
        disabled={disabled}
        onClick={() => setOpen(true)}
      >
        <BookOpen size={17} />
      </IconButton>
      {open && (
        <Dialog
          open
          title={t("composer.templates")}
          closeLabel={t("common.close")}
          onClose={() => setOpen(false)}
        >
          <Library
            onInsert={(text) => {
              setOpen(false);
              insert(text);
            }}
          />
        </Dialog>
      )}
    </>
  );
}
function Library({ onInsert }: { onInsert: (text: string) => void }) {
  const { t } = useT();
  const [templates, setTemplates] = useState(() => {
    try {
      return readTemplates();
    } catch {
      return [];
    }
  });
  const [editing, setEditing] = useState<Template | null>(null);
  const [error, setError] = useState("");
  function persist(next: Template[]) {
    try {
      localStorage.setItem(storageKey, JSON.stringify(next));
      setTemplates(next);
      setEditing(null);
      setError("");
    } catch (reason) {
      setError(String(reason));
    }
  }
  return (
    <div className="grid gap-3">
      {!editing ? (
        <>
          {templates.map((item) => (
            <div key={item.id} className="flex items-center justify-between gap-2">
              <button
                type="button"
                className="min-w-0 truncate text-left"
                onClick={() => onInsert(item.text)}
              >
                {item.name}
              </button>
              <Button variant="secondary" onClick={() => setEditing(item)}>
                {t("composer.templateEdit")}
              </Button>
            </div>
          ))}
          <Button onClick={() => setEditing({ id: crypto.randomUUID(), name: "", text: "" })}>
            {t("composer.templateNew")}
          </Button>
        </>
      ) : (
        <form
          className="grid gap-3"
          onSubmit={(event) => {
            event.preventDefault();
            event.stopPropagation();
            if (!editing.name.trim() || !editing.text.trim()) return;
            const next = templates.filter((item) => item.id !== editing.id);
            persist([...next, { ...editing, name: editing.name.trim() }]);
          }}
        >
          <TextField
            required
            label={t("composer.templateName")}
            value={editing.name}
            onChange={(event) => setEditing({ ...editing, name: event.target.value })}
          />
          <TextArea
            required
            label={t("composer.templateText")}
            value={editing.text}
            onChange={(event) => setEditing({ ...editing, text: event.target.value })}
          />
          <div className="flex gap-2">
            <Button type="submit" disabled={!editing.name.trim() || !editing.text.trim()}>
              {t("composer.templateSave")}
            </Button>
            <Button type="button" variant="secondary" onClick={() => setEditing(null)}>
              {t("common.cancel")}
            </Button>
            {templates.some((item) => item.id === editing.id) && (
              <Button
                type="button"
                variant="secondary"
                onClick={() => persist(templates.filter((item) => item.id !== editing.id))}
              >
                {t("composer.templateDelete")}
              </Button>
            )}
          </div>
        </form>
      )}
      {error && <p role="alert">{error}</p>}
    </div>
  );
}
