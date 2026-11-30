/**
 * Derives how a `prompt` transcript entry (an approval/question card) should render, given
 * the bot's *live* blocked-prompt state (`ChatSummary.bot.pendingPrompt`). The stored entry is historical
 * -- it is only safe to answer inline when its `signature` still matches the bot's current live prompt;
 * otherwise the card either shows what was actually answered (if we know), or the inert "Answered in the
 * terminal" placeholder, a real, deliberate fallback state (not a bug).
 *
 * Pure, DOM-free -- unit tested directly with `node --test`.
 */
import type { PendingPrompt } from "#shared/api/index.tsx";
import {
  getPrompt,
  getPromptAnswer,
  getPromptStatus,
} from "#shared/api/transcript/entry-shapes.tsx";
import type { PromptEntryAnswer } from "#shared/api/transcript/entry-shapes.tsx";
import type { TranscriptEntry } from "#shared/api/index.tsx";

export type PromptCardMode = "live" | "answered" | "inert" | "hidden" | "observed";

export interface PromptCardView {
  readonly mode: PromptCardMode;
  readonly prompt: PendingPrompt | null;
  readonly answer: PromptEntryAnswer | null;
}

const HIDDEN: PromptCardView = { mode: "hidden", prompt: null, answer: null };

/** `livePendingPrompt` is the chat's *current* `bot.pendingPrompt` (null if the chat isn't a bot, or the
 * bot isn't currently blocked on anything). */
export function derivePromptCardView(
  entry: TranscriptEntry,
  livePendingPrompt: PendingPrompt | null,
  readOnly = false,
): PromptCardView {
  const prompt = getPrompt(entry);
  if (prompt == null) return HIDDEN;
  const status = getPromptStatus(entry);
  if (status === "superseded") return HIDDEN;
  if (readOnly || entry.requestedReviewer != null)
    return { mode: "observed", prompt, answer: getPromptAnswer(entry) };

  if (
    status === "pending" &&
    livePendingPrompt != null &&
    livePendingPrompt.signature === prompt.signature
  ) {
    return { mode: "live", prompt: livePendingPrompt, answer: null };
  }

  const answer = getPromptAnswer(entry);
  if (status === "answered" && answer != null) {
    return { mode: "answered", prompt, answer };
  }
  // The host also tracks the chosen option directly on the stored prompt's own `options[].selected` --
  // use that as a second source for "what was answered" even if the entry's `answer` field is absent.
  if (status === "answered" && prompt.options.some((option) => option.selected)) {
    return { mode: "answered", prompt, answer: null };
  }

  return { mode: "inert", prompt, answer: null };
}

/** Seeds a multi-select question card's local checkbox state from `PendingPromptOption.checked` (`null`
 * for a single-select card, where there's nothing to seed). */
export function seedCheckedOptions(prompt: PendingPrompt): Record<string, boolean> {
  const seeded: Record<string, boolean> = {};
  if (!prompt.multiSelect) return seeded;
  for (const option of prompt.options) seeded[option.key] = option.checked === true;
  return seeded;
}

/** Labels options by display order. The original key is sent to prompt.answer. */
export function optionBadgeLabel(index: number): string {
  const letters = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
  if (index < letters.length) return letters[index]!;
  return letters[Math.floor(index / letters.length) - 1]! + letters[index % letters.length]!;
}
