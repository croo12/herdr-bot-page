import { test, capture, expect } from "./visual.tsx";

test("open a background question and submit a choice from the conversation", async ({
  page,
  openScene,
}) => {
  await openScene("background-question");
  await page.getByRole("button", { name: "질문 보기" }).click();
  await expect(page.getByText("Which platform?")).toBeVisible();
  await page.getByRole("button", { name: /Windows/ }).click();
  await expect(page.locator("output")).toHaveText("1");
});

for (const [name, content] of [
  ["empty-chat", "아직 메시지가 없어요"],
  ["approval", "Do you want to proceed?"],
  ["answered-approval", "터미널에서 답변됨"],
  ["task", "완료 조건"],
  ["notice", "Forge"],
  ["activity", "Forge 작업 중"],
  ["reply-preview", "변경 사항을 확인해 주세요."],
] as const) {
  test(name, async ({ page, openScene }) => {
    await openScene(name);
    await expect(page.getByTestId("scene")).toContainText(content);
    await capture(page, name);
  });
}
test("received media, file chip and enlarged draft media", async ({ page, openScene }) => {
  await openScene("sent-attachments");
  await expect(page.getByRole("img", { name: "preview.png" })).toBeVisible();
  await capture(page, "sent-attachments");
  await openScene("attachment-chips");
  const preview = page.getByRole("button", { name: "preview.png 미리보기" });
  await expect(preview).toBeVisible();
  await capture(page, "attachment-chips");
  await preview.click();
  await expect(page.getByRole("dialog").getByRole("img")).toBeVisible();
  await capture(page, "image-preview", page.getByRole("dialog"));
});
test("reply bubble, quote, markers, hovered actions and reaction picker", async ({
  page,
  openScene,
}) => {
  await openScene("reply");
  const scene = page.getByTestId("scene");
  await expect(scene).toContainText("Forge 응답 대기 중");
  const quotation = scene.getByRole("button", { name: /Ray We're seeing bursts/ });
  // A long quote must fit the bubble so its own text can render an ellipsis.
  await expect
    .poll(() =>
      quotation.evaluate(
        (button) =>
          button.getBoundingClientRect().right <=
          button.closest('[data-slot="bubble-content"]')!.getBoundingClientRect().right,
      ),
    )
    .toBe(true);
  await capture(page, "reply-quote", quotation);
  await capture(page, "message-reaction", scene.getByRole("button", { name: /👍 반응을/ }));
  await capture(page, "message-markers", scene.getByText("Forge 응답 대기 중").locator(".."));
  await scene.getByText("Plan:", { exact: true }).hover();
  await capture(page, "reply-bubble");
  await scene.getByRole("button", { name: "반응 추가" }).click();
  const reactions = page.getByRole("dialog", { name: "반응 추가" });
  await reactions.getByRole("button", { name: "이모지 더 보기" }).click();
  await capture(page, "reaction-picker", reactions);
  await page.keyboard.press("Escape");
  await scene.getByText("Plan:", { exact: true }).selectText();
  await expect(scene.getByRole("button", { name: "선택한 부분을 입력창에 인용" })).toBeVisible();
  await capture(page, "quote-selected");
});
test("scheduled jobs, task list, export and saved prompt editor", async ({ page, openScene }) => {
  await openScene("workspace");
  await page.getByRole("option", { name: /Checkout rate limits/ }).click();
  const dialog = page.getByRole("dialog");
  for (const [button, snapshot, ready] of [
    ["예약 작업", "scheduled-jobs", "이 대화에는 예약 작업이 없습니다."],
    ["방의 작업 목록", "task-list", "조건에 맞는 작업이 없습니다"],
    ["대화 내보내기", "export-chat", "파일 형식"],
    ["저장한 프롬프트", "saved-prompts", "프롬프트 만들기"],
  ] as const) {
    await page.getByRole("button", { name: button, exact: true }).click();
    await expect(dialog).toContainText(ready);
    if (button === "저장한 프롬프트")
      await dialog.getByRole("button", { name: "프롬프트 만들기" }).click();
    await capture(page, snapshot, dialog);
    await page.keyboard.press("Escape");
  }
});
test("mention suggestions, inline composer mention and thread", async ({ page, openScene }) => {
  await openScene("workspace");
  await page.getByRole("option", { name: /Checkout rate limits/ }).click();
  const editor = page.getByRole("textbox", { name: "메시지 입력창" });
  await editor.pressSequentially("@Fo");
  const suggestions = page.getByRole("listbox", { name: "Mentions" });
  await expect(suggestions).toBeVisible();
  await capture(page, "mention-list", suggestions);
  await editor.press("Enter");
  await expect(editor).toContainText("Forge");
  await capture(page, "composer-mention", editor.locator("xpath=ancestor::form"));
  const last = page.locator("[data-entry-id]").last();
  await last.hover();
  await last.getByRole("button", { name: "메시지 옵션 더 보기" }).click();
  await page.getByRole("menuitem", { name: "스레드 보기" }).click();
  await expect(page.getByRole("dialog")).toContainText("Ship it.");
  await capture(page, "thread", page.getByRole("dialog"));
});

test("multiple-choice prompt and typed answer", async ({ page, openScene }) => {
  await openScene("question");
  const scene = page.getByTestId("scene");
  await expect(scene.getByRole("button", { name: "다음" })).toBeEnabled();
  await capture(page, "question-multiple-choice");
  await scene.getByRole("button", { name: /직접 입력/ }).click();
  await scene.getByRole("textbox").fill("예약 화면도 확인해 주세요.");
  await expect(scene.getByRole("button", { name: "제출" })).toBeEnabled();
  await capture(page, "question-typed-answer");
});

test("task checkpoint and blocked recovery", async ({ page, openScene }) => {
  await openScene("task-running");
  const task = page.getByRole("region", { name: "작업" });
  await expect(task.getByRole("combobox", { name: "담당 봇" })).toBeDisabled();
  await expect(task.getByRole("button", { name: "현재 단계 후 일시 정지" })).toBeEnabled();
  await capture(page, "task-running", task);
  await openScene("task-blocked");
  await expect(task.getByRole("status")).toHaveText("확인 필요");
  await expect(task.getByRole("button", { name: "이어서 실행" })).toBeEnabled();
  await capture(page, "task-blocked", task);
});

test("room presence, date separator and working indicator", async ({ page, openScene }) => {
  await openScene("presence");
  await expect(page.getByTestId("scene")).toContainText("Forge 승인 대기 · Lens 작업 중");
  await capture(page, "presence-strip");
  await openScene("activity");
  const scene = page.getByTestId("scene");
  await expect(scene).toContainText("Forge 작업 중");
  await capture(page, "date-separator", scene.locator(":scope > :first-child"));
  await capture(page, "working-indicator", scene.locator(":scope > :last-child"));
});

test("markdown blocks, inline mention and collapsed code", async ({ page, openScene }) => {
  await openScene("markdown");
  const scene = page.getByTestId("scene");
  await expect(scene.getByRole("cell", { name: "통과" })).toBeVisible();
  const mention = scene.getByText("Forge", { exact: true });
  await expect(mention.getByRole("img", { name: "Forge" })).toBeVisible();
  await capture(page, "inline-mention", mention);
  await capture(page, "markdown");
  const toggle = scene.getByRole("button", { name: "코드 접기 또는 펼치기" });
  await toggle.click();
  await expect(toggle).toHaveAttribute("aria-expanded", "false");
  await capture(page, "markdown-collapsed");
});

test("populated schedule, paused state and dispatch history", async ({ page, openScene }) => {
  await openScene("workspace");
  await page.getByRole("option", { name: /Checkout rate limits/ }).click();
  await page.getByRole("button", { name: "예약 작업" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByRole("combobox", { name: "담당 봇" }).click();
  await page.getByRole("option", { name: "Forge", exact: true }).click();
  await dialog.getByLabel("작업 지시").fill("오늘 변경된 화면을 검토해 주세요.");
  await dialog.getByLabel("첫 실행 (현지 시각)").fill("2026-04-01T09:00");
  await dialog.getByRole("combobox", { name: "반복", exact: true }).click();
  await page.getByRole("option", { name: "일정 간격으로" }).click();
  await dialog.getByLabel("반복 간격 (분)").fill("30");
  await capture(page, "schedule-recurring-form", dialog.locator("form"));
  await dialog.getByRole("button", { name: "예약 등록" }).click();
  const job = dialog.locator("section").filter({ hasText: "오늘 변경된 화면" });
  await job.getByRole("button", { name: "지금 실행" }).click();
  await job.getByRole("button", { name: "예약 일시정지" }).click();
  await job.getByRole("button", { name: "실행 요청 기록" }).click();
  await expect(job.getByRole("button", { name: "요청 메시지 열기" })).toBeVisible();
  await expect(job.getByRole("button", { name: "예약 재개" })).toBeEnabled();
  await capture(page, "schedule-paused-history", job);
});
