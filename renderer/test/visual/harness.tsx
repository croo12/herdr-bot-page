import type { ComponentType } from "react";
import { createRoot } from "react-dom/client";
import { App } from "../../src/app/App.tsx";
import { createFakeBridge } from "../../src/app/dev/fake-bridge.tsx";
import { observerApi } from "./observer-fixture.tsx";
import { BridgeProvider } from "#shared/api/desktop/BridgeContext.tsx";
import { TranslationProvider } from "#shared/i18n/TranslationProvider.tsx";
import { ShortcutsProvider } from "#shared/lib/shortcuts/ShortcutsProvider.tsx";
import { PanelHost } from "#shared/ui/PanelHost.tsx";
import { DialogHost } from "#shared/ui/DialogHost.tsx";
import { ToastProvider } from "#shared/ui/index.tsx";
import { StoreProvider } from "../../src/pages/workspace/model/store/StoreProvider.tsx";
import "../../src/app/styles/shadcn.css";
import "../../src/app/styles/tokens.css";
import "./stage.css";

const bridge = createFakeBridge();
const visualBridge = {
  ...bridge,
  platform: "win32" as const,
  attachments: {
    ...bridge.attachments,
    resolveMedia: async (path: string) =>
      path.endsWith(".png")
        ? {
            kind: "image",
            dataUrl: new URL(
              "../../src/shared/assets/persona-avatars/blue-bot.png",
              import.meta.url,
            ).href,
          }
        : null,
  },
};
const groups = import.meta.glob<Record<string, ComponentType>>("./scenes/*.tsx", {
  eager: true,
  import: "scenes",
});
const scenes = Object.assign({}, ...Object.values(groups)) as Record<string, ComponentType>;
const name = new URLSearchParams(location.search).get("case") ?? "workspace";
const Scene = scenes[name];
document.documentElement.dataset.theme = bridge.theme.initial.resolved;
const root = createRoot(document.getElementById("root")!);
if (name === "workspace") root.render(<App bridge={visualBridge} />);
else if (name === "workspace-observer")
  root.render(<App bridge={{ ...visualBridge, api: observerApi() }} />);
else if (!Scene) throw new Error("Unknown visual scene: " + name);
else
  root.render(
    <BridgeProvider bridge={visualBridge}>
      <TranslationProvider>
        <ShortcutsProvider>
          <ToastProvider>
            <StoreProvider>
              <DialogHost>
                <PanelHost>
                  <main data-testid="scene">
                    <Scene />
                  </main>
                </PanelHost>
              </DialogHost>
            </StoreProvider>
          </ToastProvider>
        </ShortcutsProvider>
      </TranslationProvider>
    </BridgeProvider>,
  );
