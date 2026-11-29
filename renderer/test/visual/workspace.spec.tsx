import { test, capture, expect } from "./visual.tsx";

test("workspace with room, sidebar, history, presence, transcript and composer", async ({
  page,
  openScene,
}) => {
  await openScene("workspace");
  const room = page.getByRole("option", { name: /Checkout rate limits/ });
  await expect(room).toBeVisible();
  await capture(page, "workspace-empty", page);
  await room.click();
  await expect(page.getByRole("textbox", { name: "메시지 입력창" })).toBeVisible();
  await expect(page.getByText("Ship it.", { exact: false }).last()).toBeInViewport();
  await page.mouse.move(0, 0);
  await capture(page, "workspace-room", page);
  const header = page.getByRole("button", { name: /에이전트 설정 보기/ });
  await capture(page, "conversation-header", header.locator(".."));
  await capture(
    page,
    "conversation-tools",
    page.getByRole("button", { name: "예약 작업" }).locator(".."),
  );
  await capture(page, "sidebar-selected-room", room);
  await page.getByRole("option", { name: /Release 2.4/ }).click();
  const back = page.getByRole("button", { name: "이전 대화" });
  await expect(back).toBeEnabled();
  await back.click();
  await expect(room).toHaveAttribute("aria-selected", "true");
  const forward = page.getByRole("button", { name: "다음 대화" });
  await expect(forward).toBeEnabled();
  await capture(page, "workspace-history", back.locator(".."));
  await page.mouse.move(0, 0);
  await page.setViewportSize({ width: 760, height: 650 });
  await expect(page.getByRole("button", { name: "보내기", exact: true })).toBeInViewport();
  await capture(page, "workspace-room-compact", page);
});

test("sidebar row menu and delete confirmation", async ({ page, openScene }) => {
  await openScene("workspace");
  await page.getByRole("option", { name: /^Forge/ }).click({ button: "right" });
  const menu = page.getByRole("menu", { name: "Forge" });
  await capture(page, "sidebar-row-menu", menu);
  await menu.getByRole("menuitem", { name: /삭제/ }).click();
  await expect(page.getByRole("dialog")).toContainText("Forge");
  await capture(page, "delete-confirm", page.getByRole("dialog"));
});

test("workspace inbox and search palette", async ({ page, openScene }) => {
  await openScene("workspace");
  await page.getByRole("button", { name: "작업함" }).click();
  await expect(page.getByRole("dialog")).toContainText("현재 해당 항목이 없습니다");
  await capture(page, "workspace-inbox", page.getByRole("dialog"));
  await page.keyboard.press("Escape");
  await page.getByRole("button", { name: "검색", exact: true }).click();
  const palette = page.getByRole("dialog");
  await expect(palette.getByRole("combobox")).toBeVisible();
  await palette.getByRole("combobox").fill("Forge");
  await expect(
    palette.getByRole("option").filter({ hasText: "client retries" }).first(),
  ).toBeVisible();
  await capture(page, "palette-search", palette);
});

test("bot profile and worktree diff", async ({ page, openScene }) => {
  await openScene("workspace");
  await page.getByRole("option", { name: /^Forge/ }).click();
  const diff = page.getByRole("button", { name: "작업 폴더 변경 사항" });
  await expect(diff).toBeVisible();
  await capture(page, "bot-profile", page);
  await diff.click();
  await expect(page.getByRole("dialog").locator("pre")).toBeVisible();
  await capture(page, "worktree-diff", page.getByRole("dialog"));
});

test("room profile and adding members", async ({ page, openScene }) => {
  await openScene("workspace");
  await page.getByRole("option", { name: /Checkout rate limits/ }).click();
  await page.getByRole("button", { name: /에이전트 설정 보기/ }).click();
  const panel = page.getByRole("complementary");
  await expect(panel.getByText("Forge")).toBeVisible();
  await capture(page, "room-info-panel", panel);
  await panel.getByRole("button", { name: "추가", exact: true }).click();
  await expect(page.getByRole("dialog")).toContainText("Scout");
  await capture(page, "add-members", page.getByRole("dialog"));
});

test("new chat, quick creation, advanced bot form and room form", async ({ page, openScene }) => {
  await openScene("workspace");
  await page.getByRole("button", { name: "새 채팅" }).click();
  const quick = page.getByRole("button", { name: /새 Bot 만들기/ });
  await expect(quick).toBeVisible();
  await capture(page, "new-chat-menu", page);
  await quick.click();
  await expect(page.getByRole("button", { name: "시작하기" })).toBeVisible();
  await capture(page, "quick-create-bot", page);
  await page.getByRole("button", { name: "고급 설정" }).click();
  const dialog = page.getByRole("dialog");
  await expect(dialog.getByRole("combobox", { name: "역할 템플릿" })).toBeVisible();
  await capture(page, "new-bot-form", dialog);
  await dialog.getByRole("combobox", { name: "AI 프로바이더" }).click();
  await capture(page, "provider-options", page.getByRole("listbox").last());
  await page.keyboard.press("Escape");
  await dialog.getByRole("tab", { name: "방", exact: true }).click();
  await expect(dialog).toContainText("Atlas");
  await capture(page, "new-room-form", dialog);
});

test("settings with resolved preferences", async ({ page, openScene }) => {
  await openScene("workspace");
  await page.getByRole("button", { name: "설정", exact: true }).click();
  const dialog = page.getByRole("dialog");
  await expect(dialog.getByText(/0\.0\.0-demo/)).toBeVisible();
  await capture(page, "settings", dialog);
});
