import { test as base, expect, type Page, type Locator } from "@playwright/test";

export const test = base.extend<{ openScene: (name: string) => Promise<void> }>({
  openScene: async ({ page, colorScheme }, provideScene) => {
    const errors: string[] = [];
    page.on("pageerror", (error) => errors.push(error.message));
    await page.clock.setFixedTime(new Date("2026-03-12T05:30:00Z"));
    await provideScene(async (name) => {
      await page.goto(
        "/test/visual/index.html?" +
          new URLSearchParams({ case: name, theme: colorScheme ?? "light", lang: "ko" }),
      );
    });
    expect(errors, "uncaught renderer errors").toEqual([]);
  },
});

export { expect };
export async function capture(
  page: Page,
  name: string,
  target: Page | Locator = page.getByTestId("scene"),
) {
  await page.evaluate(async () => {
    await document.fonts.ready;
    await Promise.all(
      Array.from(document.images)
        .filter(
          (image) => image.currentSrc || image.getAttribute("src") || image.getAttribute("srcset"),
        )
        .map((image) => image.decode()),
    );
  });
  await expect(target).toHaveScreenshot(name + ".png");
}
