import { defineConfig } from "@playwright/test";
import { fileURLToPath } from "node:url";

export default defineConfig({
  testDir: ".",
  testMatch: "*.spec.tsx",
  outputDir: "../../../.build/visual-results",
  snapshotPathTemplate:
    process.platform === "win32"
      ? "{testDir}/snapshots/{projectName}/{arg}{ext}"
      : "{testDir}/snapshots/{platform}/{projectName}/{arg}{ext}",
  fullyParallel: true,
  workers: 3,
  forbidOnly: !!process.env.CI,
  updateSnapshots: "none",
  use: {
    baseURL: "http://127.0.0.1:4186",
    viewport: { width: 1100, height: 800 },
    deviceScaleFactor: 1,
    locale: "ko-KR",
    timezoneId: "Asia/Seoul",
    reducedMotion: "reduce",
    launchOptions: { args: ["--disable-lcd-text"] },
    trace: "retain-on-failure",
  },
  expect: { toHaveScreenshot: { animations: "disabled", caret: "hide", maxDiffPixels: 0 } },
  projects: [
    { name: "light", use: { colorScheme: "light" } },
    { name: "dark", use: { colorScheme: "dark" } },
  ],
  webServer: {
    command:
      "npx --no-install vite --config test/visual/vite.config.tsx --host 127.0.0.1 --port 4186 --strictPort",
    cwd: fileURLToPath(new URL("../../", import.meta.url)),
    url: "http://127.0.0.1:4186/test/visual/index.html",
    reuseExistingServer: false,
  },
});
