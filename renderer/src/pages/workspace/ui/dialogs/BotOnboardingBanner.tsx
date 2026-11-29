import { useState } from "react";
import { useChat } from "../../model/useChat.tsx";
import { useStoreContext } from "../../model/store/StoreProvider.tsx";
import { useT } from "#shared/i18n/TranslationProvider.tsx";
import { Spinner } from "#shared/ui/index.tsx";
import { toAppApiError } from "#shared/api/index.tsx";
import styles from "./BotOnboardingBanner.module.css";

export interface BotOnboardingBannerProps {
  readonly botId: string;
}

/** Shows the DM peer's setup progress and lets the user retry a failed setup. */
export function BotOnboardingBanner({ botId }: BotOnboardingBannerProps) {
  const chat = useChat(botId);
  const { client } = useStoreContext();
  const { t } = useT();
  const [retrying, setRetrying] = useState(false);
  const [retryError, setRetryError] = useState<string | null>(null);

  const onboarding = chat?.kind === "bot" ? chat.bot?.onboarding : null;
  if (onboarding == null || onboarding.stage === "ready") return null;

  async function retry() {
    setRetrying(true);
    setRetryError(null);
    try {
      await client.call("bot.retrySetup", { botId });
    } catch (err) {
      setRetryError(toAppApiError(err).message);
    } finally {
      setRetrying(false);
    }
  }

  if (onboarding.stage === "failed") {
    return (
      <div
        className={`${styles["hb-onboarding-banner"]} ${styles["hb-onboarding-banner--failed"]}`}
      >
        <span className={styles["hb-onboarding-banner-message"]}>
          {retryError ?? onboarding.error ?? t("dialogs.onboarding.setupFailed")}
        </span>
        <button
          type="button"
          className={styles["hb-onboarding-banner-retry"]}
          disabled={retrying}
          onClick={retry}
        >
          {t("dialogs.onboarding.retry")}
        </button>
      </div>
    );
  }

  return (
    <div className={styles["hb-onboarding-banner"]}>
      <Spinner />
      <span className={styles["hb-onboarding-banner-message"]}>
        {t(`dialogs.onboarding.stage.${onboarding.stage}`)}
      </span>
    </div>
  );
}
