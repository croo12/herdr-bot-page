import { useSyncExternalStore } from "react";

const defaults = { messageSize: "standard", sendKey: "enter" } as const;
const options = {
  messageSize: ["small", "standard", "large"],
  sendKey: ["enter", "modifier"],
} as const;
const listeners = new Set<() => void>();
type Key = keyof typeof defaults;
type Value<K extends Key> = (typeof options)[K][number];
const fallback = new Map<Key, string>();

export function readChatPreference<K extends Key>(key: K): Value<K> {
  let value = fallback.get(key);
  try {
    value = localStorage.getItem("herdr-bot." + key) ?? value;
  } catch {
    /* in-memory mode */
  }
  return (options[key] as readonly string[]).includes(value ?? "")
    ? (value as Value<K>)
    : defaults[key];
}

function subscribe(listener: () => void) {
  listeners.add(listener);
  window.addEventListener("storage", listener);
  return () => {
    listeners.delete(listener);
    window.removeEventListener("storage", listener);
  };
}

export function useChatPreference<K extends Key>(key: K) {
  const value = useSyncExternalStore(subscribe, () => readChatPreference(key));
  function set(next: string) {
    if (!(options[key] as readonly string[]).includes(next)) return;
    fallback.set(key, next);
    try {
      localStorage.setItem("herdr-bot." + key, next);
    } catch {
      /* in-memory mode */
    }
    listeners.forEach((listener) => listener());
  }
  return { value, set, options: options[key] };
}
