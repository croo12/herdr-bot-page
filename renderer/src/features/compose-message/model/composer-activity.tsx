/** In-flight operations belong to the conversation even when its editor unmounts. */
export function createComposerActivity() {
  const sending = new Set<string>();
  const staging = new Map<string, number>();
  const attempts = new Map<string, { payload: string; nonce: string }>();
  const listeners = new Set<() => void>();
  function notify() {
    for (const listener of listeners) listener();
  }
  return {
    subscribe(listener: () => void) {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
    isSending: (chatId: string) => sending.has(chatId),
    isStaging: (chatId: string) => staging.has(chatId),
    beginSend(chatId: string) {
      if (sending.has(chatId) || staging.has(chatId)) return false;
      sending.add(chatId);
      notify();
      return true;
    },
    finishSend(chatId: string) {
      sending.delete(chatId);
      notify();
    },
    nonce(chatId: string, payload: string) {
      const previous = attempts.get(chatId);
      if (previous?.payload === payload) return previous.nonce;
      const nonce = crypto.randomUUID();
      attempts.set(chatId, { payload, nonce });
      return nonce;
    },
    sent(chatId: string) {
      attempts.delete(chatId);
    },
    beginStage(chatId: string) {
      if (sending.has(chatId)) return false;
      staging.set(chatId, (staging.get(chatId) ?? 0) + 1);
      notify();
      return true;
    },
    finishStage(chatId: string) {
      const remaining = (staging.get(chatId) ?? 1) - 1;
      if (remaining) staging.set(chatId, remaining);
      else staging.delete(chatId);
      notify();
    },
  };
}
