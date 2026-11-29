import { useEffect, useState } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { settingsQuery } from "../../model/store/queries.tsx";
import { useActiveChat } from "../../model/useActiveChat.tsx";
import { useStoreContext } from "../../model/store/StoreProvider.tsx";
import { useDialogHost } from "#shared/ui/DialogHost.tsx";
import { useT } from "#shared/i18n/TranslationProvider.tsx";
import { Button, Select, TextArea, TextField } from "#shared/ui/index.tsx";
import { providerSupportsPermissionMode, toAppApiError } from "#shared/api/index.tsx";
import { AdoptAgentSection } from "./AdoptAgentSection.tsx";
import { emptyBotFormState, isAdopting, validateBotForm } from "../../model/dialogs/bot-form.tsx";
import type { BotFormState, DirectoryCheck } from "../../model/dialogs/bot-form.tsx";
import { DirectoryField } from "./DirectoryField.tsx";
import { LaunchChoiceFields } from "./LaunchChoiceFields.tsx";
import { resolveBotFormDefaults } from "../../model/dialogs/quick-create-defaults.tsx";
import styles from "./NewDialog.module.css";

export function NewBotForm() {
  const { client } = useStoreContext();
  const cache = useQueryClient();
  const { setActiveChatId } = useActiveChat();
  const dialogHost = useDialogHost();
  const { t } = useT();

  const [state, setState] = useState<BotFormState | null>(null);
  const [cwdCheck, setCwdCheck] = useState<DirectoryCheck | null>(null);
  const [allowHomeCwd, setAllowHomeCwd] = useState(false);
  const [template, setTemplate] = useState("");
  const [isolatedWorktree, setIsolatedWorktree] = useState(false);
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    void Promise.all([
      client.call("bot.defaults", undefined),
      cache.fetchQuery(settingsQuery(client)),
    ]).then(([defaults, settings]) => {
      if (cancelled) return;
      setState(emptyBotFormState(resolveBotFormDefaults(defaults, settings)));
    });
    return () => {
      cancelled = true;
    };
  }, [cache, client]);

  if (state == null) return null;

  const adopting = isAdopting(state);
  const validation = validateBotForm(state, cwdCheck, allowHomeCwd);

  function patch(next: Partial<BotFormState>) {
    setState((current) => (current == null ? current : { ...current, ...next }));
    setError(null);
  }

  async function submit() {
    if (state == null || !validation.canSubmit) return;
    setSubmitting(true);
    setError(null);
    try {
      const { chat } = await client.call("bot.create", {
        name: state.name.trim(),
        description: state.persona.trim().length > 0 ? state.persona.trim() : undefined,
        ...(adopting && state.adoptPaneId != null
          ? { adoptPaneId: state.adoptPaneId }
          : { provider: state.provider }),
        cwd: adopting ? undefined : state.cwd,
        permissionMode:
          !adopting && providerSupportsPermissionMode(state.provider)
            ? (state.permissionMode ?? undefined)
            : undefined,
        model: adopting || state.model == null ? undefined : state.model,
        reasoningEffort:
          adopting || state.reasoningEffort == null ? undefined : state.reasoningEffort,
        allowHomeCwd,
        isolatedWorktree: !adopting && isolatedWorktree,
      });
      setActiveChatId(chat.id);
      dialogHost.close();
    } catch (err) {
      const apiError = toAppApiError(err);
      if (apiError.code === "home_cwd_requires_confirmation") setAllowHomeCwd(false);
      setError(apiError.message);
    } finally {
      setSubmitting(false);
    }
  }

  return (
    <div className={styles["hb-form"]}>
      <Select
        label={t("bot.template")}
        value={template}
        options={["", "reviewer", "tester", "release"].map((value) => ({
          value,
          label: t("bot." + (value || "blank")),
        }))}
        onChange={(value) => {
          setTemplate(value);
          patch({
            name: value ? t("bot." + value) : "",
            persona: value ? t("bot." + value + ".prompt") : "",
          });
        }}
      />
      <TextField
        label={t("dialogs.new.name")}
        placeholder={t("dialogs.new.namePlaceholder")}
        value={state.name}
        onChange={(event) => patch({ name: event.target.value })}
      />
      <TextArea
        label={t("dialogs.new.persona")}
        placeholder={t("dialogs.new.personaPlaceholder")}
        value={state.persona}
        onChange={(event) => patch({ persona: event.target.value })}
      />
      <LaunchChoiceFields
        value={{
          provider: state.provider,
          model: state.model,
          reasoningEffort: state.reasoningEffort,
        }}
        onChange={(choice) => patch(choice)}
        disabled={adopting}
      />

      {!adopting && (
        <DirectoryField
          label={t("dialogs.new.cwd")}
          value={state.cwd}
          onChange={(cwd) => {
            patch({ cwd });
            setAllowHomeCwd(false);
          }}
          onCheckChange={setCwdCheck}
          invalidMessage={validation.cwdError === "not-found" ? t("dialogs.new.cwdInvalid") : null}
        />
      )}

      {!adopting && (
        <label>
          <input
            type="checkbox"
            checked={isolatedWorktree}
            onChange={(event) => setIsolatedWorktree(event.target.checked)}
          />{" "}
          {t("worktree.new")}
          <small className="block">{t("worktree.help")}</small>
        </label>
      )}
      {validation.needsHomeConfirmation && (
        <div className={styles["hb-home-confirm"]}>
          <div className={styles["hb-home-confirm-text"]}>{t("dialogs.new.homeConfirmBody")}</div>
          <Button type="button" variant="secondary" onClick={() => setAllowHomeCwd(true)}>
            {t("dialogs.new.homeConfirmAction")}
          </Button>
        </div>
      )}

      {providerSupportsPermissionMode(state.provider) && (
        <Select
          label={t("dialogs.new.permissions")}
          value={state.permissionMode ?? ""}
          disabled={adopting}
          onChange={(value) =>
            patch({ permissionMode: value.length === 0 ? null : (value as "ask" | "auto") })
          }
          options={[
            { value: "", label: t("dialogs.new.permissions.agentDefault") },
            { value: "ask", label: t("dialogs.new.permissions.ask") },
            { value: "auto", label: t("dialogs.new.permissions.auto") },
          ]}
        />
      )}

      <AdoptAgentSection
        adoptPaneId={state.adoptPaneId}
        onChange={(adoptPaneId) => patch({ adoptPaneId })}
      />

      {error != null && <div className={styles["hb-form-error"]}>{error}</div>}

      <div className={styles["hb-form-footer"]}>
        <Button type="button" variant="secondary" onClick={dialogHost.close}>
          {t("common.cancel")}
        </Button>
        <Button
          type="button"
          variant="primary"
          disabled={!validation.canSubmit || submitting}
          onClick={submit}
        >
          {t("dialogs.new.startBot")}
        </Button>
      </div>
    </div>
  );
}
