import { useEffect, useState } from "react";
import { useBridge } from "#shared/api/desktop/BridgeContext.tsx";
import { useSettings } from "../../model/useSettings.tsx";
import { useRegisteredShortcuts } from "#shared/lib/shortcuts/ShortcutsProvider.tsx";
import { useChatPreference } from "#shared/lib/chat-preferences.tsx";
import { useTheme } from "#shared/lib/theme/useTheme.tsx";
import type { UpdateStatus } from "#shared/api/desktop/bridge.tsx";
import type { Terminal } from "#shared/api/index.tsx";
import { useT } from "#shared/i18n/TranslationProvider.tsx";
import { Button, Select } from "#shared/ui/index.tsx";
import { DirectoryField } from "./DirectoryField.tsx";
import { PROVIDERS } from "../../model/dialogs/provider-catalog.tsx";
import styles from "./SettingsDialog.module.css";

/** The Settings dialog: Language, Appearance, Defaults, and app version + "Check for updates" (there's
 * no env var to force an update-available state for testing, so this was added as a deliberate
 * addition). Every field commits immediately -- there is no Save button. */
export function SettingsDialog() {
  const bridge = useBridge();
  const { locale, setLocale } = useT();
  const theme = useTheme();
  const shortcuts = useRegisteredShortcuts();
  const shortcutLabels: Record<string, string> = {
    "palette.open": "sidebar.search",
    "palette.find": "conversation.find",
    "dialogs.new": "sidebar.newChat",
    "dialogs.settings": "sidebar.settings",
    "workspace.inbox": "sidebar.inbox",
    "history.back": "sidebar.back",
    "history.forward": "sidebar.forward",
    "dialogs.info": "conversation.viewSettings",
    "shell.toggleSidebar": "dialogs.settings.sidebarToggle",
  };
  const size = useChatPreference("messageSize");
  const sendKey = useChatPreference("sendKey");
  const { settings, update } = useSettings();
  const { t } = useT();

  const [version, setVersion] = useState<string | null>(null);
  const [status, setStatus] = useState<UpdateStatus | null>(null);
  const [checking, setChecking] = useState(false);

  useEffect(() => {
    void bridge.version.get().then(setVersion);
    void bridge.version.update.getStatus().then(setStatus);
    return bridge.version.update.onStatusChanged(setStatus);
  }, [bridge]);

  async function checkForUpdates() {
    setChecking(true);
    try {
      setStatus(await bridge.version.update.check());
    } finally {
      setChecking(false);
    }
  }

  const state = status?.state ?? null;

  return (
    <div className={styles["hb-settings"]}>
      <Select
        layout="inline"
        label={t("dialogs.settings.language")}
        value={locale}
        onChange={(value) => setLocale(value as "en" | "ko")}
        options={[
          { value: "en", label: "English" },
          { value: "ko", label: "한국어" },
        ]}
      />
      <Select
        layout="inline"
        label={t("dialogs.settings.appearance")}
        value={theme.preference}
        onChange={(value) => theme.setPreference(value as typeof theme.preference)}
        options={[
          { value: "system", label: t("dialogs.settings.appearance.system") },
          { value: "light", label: t("dialogs.settings.appearance.light") },
          { value: "dark", label: t("dialogs.settings.appearance.dark") },
        ]}
      />

      <Select
        layout="inline"
        label={t("dialogs.settings.messageSize")}
        value={size.value}
        onChange={size.set}
        options={size.options.map((value) => ({
          value,
          label: t(`dialogs.settings.messageSize.${value}`),
        }))}
      />
      <Select
        layout="inline"
        label={t("dialogs.settings.sendKey")}
        value={sendKey.value}
        onChange={sendKey.set}
        options={sendKey.options.map((value) => ({
          value,
          label:
            value === "modifier"
              ? bridge.platform === "darwin"
                ? "⌘+Enter"
                : "Ctrl+Enter"
              : "Enter",
        }))}
      />
      <div className={styles["hb-settings-section-header"]}>{t("dialogs.settings.defaults")}</div>

      <DirectoryField
        label={t("dialogs.settings.defaultWorkingFolder")}
        value={settings?.defaultWorkingFolder ?? ""}
        placeholder={t("dialogs.settings.defaultWorkingFolderPlaceholder")}
        onChange={(value) => void update({ defaultWorkingFolder: value.length > 0 ? value : null })}
      />
      <p className={styles["hb-settings-help"]}>{t("dialogs.settings.defaultWorkingFolderHelp")}</p>

      <Select
        layout="inline"
        label={t("dialogs.settings.defaultProvider")}
        value={settings?.defaultProvider ?? ""}
        onChange={(value) => void update({ defaultProvider: value.length > 0 ? value : null })}
        options={[
          { value: "", label: t("dialogs.new.model.default") },
          ...PROVIDERS.map((provider) => ({ value: provider.id, label: provider.label })),
        ]}
      />
      <Select
        layout="inline"
        label={t("dialogs.settings.defaultPermissionMode")}
        value={settings?.defaultPermissionMode ?? ""}
        onChange={(value) =>
          void update({
            defaultPermissionMode: value.length > 0 ? (value as "ask" | "auto") : null,
          })
        }
        options={[
          { value: "", label: t("dialogs.new.permissions.agentDefault") },
          { value: "ask", label: t("dialogs.new.permissions.ask") },
          { value: "auto", label: t("dialogs.new.permissions.auto") },
        ]}
      />
      {bridge.platform === "darwin" && bridge.runtime !== "tauri" && (
        <>
          <Select
            layout="inline"
            label={t("dialogs.settings.terminal")}
            value={settings?.terminal ?? ""}
            onChange={(value) =>
              void update({ terminal: value.length > 0 ? (value as Terminal) : null })
            }
            options={[
              { value: "", label: t("dialogs.settings.terminal.auto") },
              { value: "kaku", label: "Kaku" },
              { value: "wezterm", label: "WezTerm" },
              { value: "ghostty", label: "Ghostty" },
              { value: "iterm", label: "iTerm2" },
              { value: "terminal", label: "Terminal" },
            ]}
          />
          <p className={styles["hb-settings-help"]}>{t("dialogs.settings.terminalHelp")}</p>
        </>
      )}

      <details>
        <summary>{t("dialogs.settings.shortcuts")}</summary>
        <dl className="grid grid-cols-[1fr_auto] gap-2 pt-2">
          {shortcuts
            .filter((item) => shortcutLabels[item.id])
            .map((item) => (
              <div key={item.id} className="contents">
                <dt>{t(shortcutLabels[item.id]!)}</dt>
                <dd>
                  <kbd>
                    {item.combo
                      .replace("mod", bridge.platform === "darwin" ? "⌘" : "Ctrl")
                      .replace("shift", "Shift")
                      .replace("alt", "Alt")
                      .replace("arrowleft", "←")
                      .replace("arrowright", "→")
                      .replace(/\b[a-z]\b/g, (key) => key.toUpperCase())}
                  </kbd>
                </dd>
              </div>
            ))}
        </dl>
      </details>
      <div className={styles["hb-settings-version-row"]}>
        <span>{t("dialogs.settings.version", { version: version ?? "…" })}</span>
        <UpdateControl
          state={state}
          checking={checking}
          onCheck={checkForUpdates}
          onInstall={() => void bridge.version.update.install()}
        />
      </div>
      {!checking && state?.type === "idle" && state.lastCheck && (
        <p role="status" className={styles["hb-settings-help"]}>
          {state.lastCheck.result === "error"
            ? t("dialogs.settings.updateFailed", { message: state.lastCheck.errorMessage ?? "" })
            : t("dialogs.settings.upToDate")}
        </p>
      )}
      {state?.type === "available" && state.installError != null && (
        <p className={styles["hb-settings-help"]}>
          {t("dialogs.settings.updateFailed", { message: state.installError })}
        </p>
      )}
    </div>
  );
}

interface UpdateControlProps {
  readonly state: UpdateStatus["state"] | null;
  readonly checking: boolean;
  readonly onCheck: () => void;
  readonly onInstall: () => void;
}

/** The version row's right side: check, install a newer version, or that install's progress. */
function UpdateControl({ state, checking, onCheck, onInstall }: UpdateControlProps) {
  const { t } = useT();
  if (state?.type === "downloading")
    return (
      <span>
        {t("dialogs.settings.updateDownloading", {
          percent: String(Math.round(state.progress * 100)),
        })}
      </span>
    );
  if (state?.type === "restarting") return <span>{t("dialogs.settings.updateRestarting")}</span>;
  if (state?.type === "available") {
    return (
      <button type="button" className={styles["hb-settings-update-available"]} onClick={onInstall}>
        {t("dialogs.settings.updateAvailable", { version: state.version })}
      </button>
    );
  }
  return (
    <Button variant="secondary" size="sm" disabled={checking} onClick={onCheck}>
      {t("dialogs.settings.checkForUpdates")}
    </Button>
  );
}
