import { test, capture, expect } from "./visual.tsx";

test("zero-bot onboarding, persona selection and resolved launch choices", async ({
  page,
  openScene,
}) => {
  await openScene("first-bot");
  const start = page.getByRole("button", { name: "시작하기" });
  await expect(start).toBeDisabled();
  await expect(page.getByText(/봇은 herdr 안에서/)).toBeVisible();
  await capture(page, "first-bot");
  const swatches = page.getByRole("radiogroup", { name: "색상 변경" });
  await swatches.getByRole("radio", { name: "violet" }).click();
  await expect(swatches.getByRole("radio", { name: "violet" })).toBeChecked();
  await capture(page, "persona-swatches", swatches);
  await page.getByRole("combobox", { name: "AI 프로바이더" }).click();
  await page.getByRole("option", { name: "Claude Code" }).click();
  const model = page.getByRole("combobox", { name: "모델", exact: true });
  await expect(model).toBeEnabled();
  await model.click();
  await page.getByRole("option", { name: "Sonnet" }).click();
  await page.getByRole("combobox", { name: "추론 강도" }).click();
  await page.getByRole("option", { name: "높음", exact: true }).click();
  await expect(start).toBeEnabled();
  await capture(page, "launch-choices", model.locator("xpath=../.."));
});

for (const [scene, message] of [
  ["onboarding-briefing", "에이전트에게 안내하는 중…"],
  ["onboarding-failed", "작업 폴더를 열 수 없습니다."],
] as const) {
  test(scene + " in the bot's direct conversation", async ({ page, openScene }) => {
    await openScene(scene);
    await page.getByRole("option", { name: /Atlas DM/ }).click();
    const banner = page.getByText(message, { exact: true });
    await expect(banner).toBeVisible();
    if (scene === "onboarding-failed")
      await expect(page.getByRole("button", { name: "다시 시도" })).toBeEnabled();
    await capture(page, scene, banner.locator(".."));
  });
}

test("invalid working directory and empty agent adoption", async ({ page, openScene }) => {
  await openScene("directory-invalid");
  const folder = page.getByRole("textbox", { name: "작업 폴더" });
  await expect(folder).toHaveAccessibleDescription("폴더를 찾을 수 없습니다");
  await capture(page, "directory-invalid");
  await openScene("adopt-agent");
  await page.getByRole("checkbox", { name: "실행 중인 에이전트 가져오기" }).check();
  await expect(page.getByText("가져올 수 있는 에이전트가 없습니다.")).toBeVisible();
  await capture(page, "adopt-agent-empty");
});

test("bot notification switch, relaunch confirmation and collapsed sidebar", async ({
  page,
  openScene,
}) => {
  await openScene("workspace");
  await page.getByRole("option", { name: /^Forge/ }).click();
  const notifications = page.getByRole("switch", { name: "알림" });
  await expect(notifications).toBeChecked();
  await capture(page, "notifications-on", notifications.locator(".."));
  await notifications.click();
  await expect(notifications).not.toBeChecked();
  await capture(page, "notifications-off", notifications.locator(".."));
  await page.getByRole("textbox", { name: "작업 폴더" }).fill("C:/projects/herdr");
  await page.getByRole("button", { name: "재시작하여 적용" }).click();
  const dialog = page.getByRole("dialog");
  await expect(dialog.getByRole("heading")).toContainText("Forge");
  await capture(page, "bot-relaunch-confirm", dialog);
  await dialog.getByRole("button", { name: "취소" }).click();
  await expect(dialog).toHaveCount(0);
  await page.keyboard.press("Control+b");
  const rail = page.getByRole("navigation", { name: "채팅 목록" });
  await expect(rail.getByRole("option", { name: "Forge", exact: true })).toBeVisible();
  await capture(page, "sidebar-rail", rail);
});
