import { test, capture, expect } from "./visual.tsx";

for (const name of [
  "avatars",
  "badges",
  "buttons",
  "checkboxes",
  "indicators",
  "fields",
  "scrolling",
]) {
  test(name, async ({ page, openScene }) => {
    await openScene(name);
    const scene = page.getByTestId("scene");
    await expect(scene.locator(":scope > *").first()).toBeVisible();
    await capture(page, name, scene);
  });
}
test("toast and tooltip portals", async ({ page, openScene }) => {
  await openScene("feedback");
  await page.getByRole("button", { name: "환경 설정" }).hover();
  await capture(page, "tooltip", page.getByRole("tooltip"));
  await page.getByRole("button", { name: "저장" }).click();
  await capture(page, "toast", page.getByText("변경 사항을 저장했습니다.", { exact: true }));
});

test("message slots align the two authors and keep the reaction attached to its bubble", async ({
  page,
  openScene,
}) => {
  await openScene("shadcn-messages");
  const scene = page.getByTestId("scene");
  const request = scene.getByText("작업 결과를 알려주세요.");
  const reply = scene.getByText("변경 사항을 확인해 주세요.");
  await expect(reply).toBeVisible();
  const requestBox = await request.boundingBox();
  const replyBox = await reply.boundingBox();
  expect(requestBox!.x).toBeGreaterThan(replyBox!.x);
  await capture(page, "shadcn-messages", scene);
});

test("shadcn button variants and keyboard focus", async ({ page, openScene }) => {
  await openScene("shadcn-buttons");
  const save = page.getByRole("button", { name: "저장" });
  await expect(save).toBeVisible();
  await page.keyboard.press("Tab");
  await expect(save).toBeFocused();
  await expect(page.getByRole("button", { name: "대기 중" })).toBeDisabled();
  await capture(page, "shadcn-buttons");
  const preview = page.getByRole("button", { name: "미리보기" });
  await preview.hover();
  await expect(preview).not.toHaveCSS("background-color", "rgba(0, 0, 0, 0)");
});

test("tinted, muted, destructive and ghost bubble variants", async ({ page, openScene }) => {
  await openScene("shadcn-bubble-variants");
  const muted = page.getByRole("button", { name: "이전 버전" });
  await muted.hover();
  await expect(muted).not.toHaveCSS("background-color", "rgba(0, 0, 0, 0)");
  await expect(page.getByText("예정된 작업")).not.toHaveCSS("background-color", "rgba(0, 0, 0, 0)");
  await capture(page, "shadcn-bubble-variants");
});

test("dialog title, description, footer and dismissal", async ({ page, openScene }) => {
  await openScene("shadcn-confirmation");
  const trigger = page.getByRole("button", { name: "작업 보관" });
  await trigger.click();
  const dialog = page.getByRole("dialog", { name: "작업을 보관할까요?" });
  await expect(dialog).toHaveAccessibleDescription(
    "보관한 작업은 작업 목록에서 다시 열 수 있습니다.",
  );
  await capture(page, "shadcn-confirmation", page);
  await dialog.getByRole("button", { name: "취소" }).click();
  await expect(dialog).toBeHidden();
  await expect(trigger).toBeFocused();
});

test("grouped select displays checked and disabled options and accepts a keyboard choice", async ({
  page,
  openScene,
}) => {
  await openScene("shadcn-grouped-select");
  const field = page.getByRole("combobox", { name: "담당자" });
  await field.click();
  const list = page.getByRole("listbox");
  await expect(list.getByRole("option", { name: "Forge" })).toHaveAttribute(
    "aria-selected",
    "true",
  );
  await expect(list.getByRole("option", { name: "Atlas" })).toBeDisabled();
  await capture(page, "shadcn-grouped-select", page.locator('[data-slot="select-content"]'));
  await page.keyboard.press("ArrowDown");
  await page.keyboard.press("Enter");
  await expect(field.locator('[data-slot="select-value"]')).toHaveText("Lens");
  await expect(list).toBeHidden();
});

test("a long select keeps both ends accessible in a short window", async ({ page, openScene }) => {
  await page.setViewportSize({ width: 640, height: 300 });
  await openScene("shadcn-grouped-select");
  await page.getByRole("combobox", { name: "담당자" }).click();
  const popup = page.locator('[data-slot="select-content"]');
  const down = popup.locator('[data-slot="select-scroll-down-button"]');
  const up = popup.locator('[data-slot="select-scroll-up-button"]');
  await expect(down).toBeInViewport();
  await capture(page, "select-scroll-top", popup);
  await page.getByRole("option", { name: "Vega" }).scrollIntoViewIfNeeded();
  await expect(up).toBeInViewport();
  await capture(page, "select-scroll-bottom", popup);
});
