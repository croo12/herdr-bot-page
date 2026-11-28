/** Opens the command palette from elsewhere in the workspace. */

export interface PaletteOpenRequest {
  readonly initialQuery: string;
  readonly chatId?: string;
}

type Listener = (request: PaletteOpenRequest) => void;

const listeners = new Set<Listener>();

/** Called by the sidebar's Search button / row. `initialQuery` lets a future "search within this
 * chat" entry point pre-fill the palette; the plain Search button passes "". */
export function requestPaletteOpen(initialQuery = "", chatId?: string): void {
  for (const listener of listeners) listener({ initialQuery, chatId });
}

export function onPaletteOpenRequested(listener: Listener): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}
