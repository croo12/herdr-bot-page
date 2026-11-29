# Renderer 스크린샷 테스트

아래에서 컴포넌트의 소스와 기준 이미지를 열 수 있습니다. 독립적으로 표시되는 컨트롤은 해당 영역을 캡처합니다. 메시지 도구 모음, 포털, 레이아웃처럼 부모의 배치에 따라 모양이 달라지는 컴포넌트는 실제 대화창이나 대화상자 안에서 비교합니다. 한 컴포넌트에 여러 상태가 있으면 표에는 대표 이미지를 연결했습니다.

## 실행

Windows에서 저장소 루트의 다음 명령을 실행합니다.

```powershell
npm ci
npx playwright install chromium --only-shell
npm run test:visual
```

Playwright는 테스트 전용 Vite 서버를 열고 실제 renderer 컴포넌트와 앱의 CSS를 로드합니다. 각 테스트에는 별도의 브라우저 컨텍스트와 메모리 브리지를 사용합니다. 한국어, 서울 시간, 고정 날짜, 배율 1과 Windows 단축키를 적용합니다. 기본 화면은 1100×800이며 작은 창에서도 대화 입력과 사이드바를 확인합니다. 스크린샷의 시스템 글꼴은 Windows의 Segoe UI와 맑은 고딕을 사용합니다.

일반 실행은 기준 이미지가 없거나 화면이 달라지면 실패합니다. 실패한 이미지와 픽셀 차이, 실행 추적은 저장소 루트의 `.build/visual-results/`에서 볼 수 있습니다. 의도한 변경을 반영할 때는 테스트 파일이나 이름으로 범위를 좁히고, 두 테마의 PNG를 검토합니다.

```powershell
npm run test:visual -- workspace.spec.tsx --update-snapshots=changed
npm run test:visual -- workspace.spec.tsx
```

운영체제별 시스템 글꼴과 브라우저 렌더링 차이 때문에 Windows 기준 이미지는 Windows에서 비교합니다. [Playwright 시각 비교 문서](https://playwright.dev/docs/test-snapshots)

## 컴포넌트별 기준 이미지

| 소스 파일 | 대표 스크린샷 |
| --- | --- |
| [app/App.tsx](../../src/app/App.tsx) | [라이트](snapshots/light/workspace-empty.png) · [다크](snapshots/dark/workspace-empty.png) |
| [features/answer-prompt/ui/PromptCard.tsx](../../src/features/answer-prompt/ui/PromptCard.tsx) | [라이트](snapshots/light/approval.png) · [다크](snapshots/dark/approval.png) |
| [features/compose-message/ui/AttachmentChips.tsx](../../src/features/compose-message/ui/AttachmentChips.tsx) | [라이트](snapshots/light/attachment-chips.png) · [다크](snapshots/dark/attachment-chips.png) |
| [features/compose-message/ui/ImageDraftPreview.tsx](../../src/features/compose-message/ui/ImageDraftPreview.tsx) | [라이트](snapshots/light/image-preview.png) · [다크](snapshots/dark/image-preview.png) |
| [features/compose-message/ui/MentionList.tsx](../../src/features/compose-message/ui/MentionList.tsx) | [라이트](snapshots/light/mention-list.png) · [다크](snapshots/dark/mention-list.png) |
| [features/compose-message/ui/MessageComposer.tsx](../../src/features/compose-message/ui/MessageComposer.tsx) | [라이트](snapshots/light/composer-mention.png) · [다크](snapshots/dark/composer-mention.png) |
| [features/compose-message/ui/ReplyPreviewBar.tsx](../../src/features/compose-message/ui/ReplyPreviewBar.tsx) | [라이트](snapshots/light/reply-preview.png) · [다크](snapshots/dark/reply-preview.png) |
| [features/compose-message/ui/SavedPrompts.tsx](../../src/features/compose-message/ui/SavedPrompts.tsx) | [라이트](snapshots/light/saved-prompts.png) · [다크](snapshots/dark/saved-prompts.png) |
| [features/compose-message/ui/mention-extension.tsx](../../src/features/compose-message/ui/mention-extension.tsx) | [라이트](snapshots/light/composer-mention.png) · [다크](snapshots/dark/composer-mention.png) |
| [pages/workspace/ui/WorkspaceComposer.tsx](../../src/pages/workspace/ui/WorkspaceComposer.tsx) | [라이트](snapshots/light/composer-mention.png) · [다크](snapshots/dark/composer-mention.png) |
| [pages/workspace/ui/WorkspaceLayout.tsx](../../src/pages/workspace/ui/WorkspaceLayout.tsx) | [라이트](snapshots/light/workspace-empty.png) · [다크](snapshots/dark/workspace-empty.png) |
| [pages/workspace/ui/WorkspacePage.tsx](../../src/pages/workspace/ui/WorkspacePage.tsx) | [라이트](snapshots/light/workspace-empty.png) · [다크](snapshots/dark/workspace-empty.png) |
| [pages/workspace/ui/conversation/Attachments.tsx](../../src/pages/workspace/ui/conversation/Attachments.tsx) | [라이트](snapshots/light/sent-attachments.png) · [다크](snapshots/dark/sent-attachments.png) |
| [pages/workspace/ui/conversation/ConversationTools.tsx](../../src/pages/workspace/ui/conversation/ConversationTools.tsx) | [라이트](snapshots/light/conversation-tools.png) · [다크](snapshots/dark/conversation-tools.png) |
| [pages/workspace/ui/conversation/DateSeparator.tsx](../../src/pages/workspace/ui/conversation/DateSeparator.tsx) | [라이트](snapshots/light/date-separator.png) · [다크](snapshots/dark/date-separator.png) |
| [pages/workspace/ui/conversation/EmptyChat.tsx](../../src/pages/workspace/ui/conversation/EmptyChat.tsx) | [라이트](snapshots/light/empty-chat.png) · [다크](snapshots/dark/empty-chat.png) |
| [pages/workspace/ui/conversation/HeaderSlot.tsx](../../src/pages/workspace/ui/conversation/HeaderSlot.tsx) | [라이트](snapshots/light/conversation-header.png) · [다크](snapshots/dark/conversation-header.png) |
| [pages/workspace/ui/conversation/HoverActions.tsx](../../src/pages/workspace/ui/conversation/HoverActions.tsx) | [라이트](snapshots/light/reply-bubble.png) · [다크](snapshots/dark/reply-bubble.png) |
| [pages/workspace/ui/conversation/MarkdownView.tsx](../../src/pages/workspace/ui/conversation/MarkdownView.tsx) | [라이트](snapshots/light/markdown.png) · [다크](snapshots/dark/markdown.png) |
| [pages/workspace/ui/conversation/MarkerBadges.tsx](../../src/pages/workspace/ui/conversation/MarkerBadges.tsx) | [라이트](snapshots/light/message-markers.png) · [다크](snapshots/dark/message-markers.png) |
| [pages/workspace/ui/conversation/MentionChip.tsx](../../src/pages/workspace/ui/conversation/MentionChip.tsx) | [라이트](snapshots/light/inline-mention.png) · [다크](snapshots/dark/inline-mention.png) |
| [pages/workspace/ui/conversation/MessageBubble.tsx](../../src/pages/workspace/ui/conversation/MessageBubble.tsx) | [라이트](snapshots/light/reply-bubble.png) · [다크](snapshots/dark/reply-bubble.png) |
| [pages/workspace/ui/conversation/MessageTaskPanel.tsx](../../src/pages/workspace/ui/conversation/MessageTaskPanel.tsx) | [라이트](snapshots/light/task-blocked.png) · [다크](snapshots/dark/task-blocked.png) |
| [pages/workspace/ui/conversation/Notice.tsx](../../src/pages/workspace/ui/conversation/Notice.tsx) | [라이트](snapshots/light/notice.png) · [다크](snapshots/dark/notice.png) |
| [pages/workspace/ui/conversation/PresenceStrip.tsx](../../src/pages/workspace/ui/conversation/PresenceStrip.tsx) | [라이트](snapshots/light/presence-strip.png) · [다크](snapshots/dark/presence-strip.png) |
| [pages/workspace/ui/conversation/QuoteSelection.tsx](../../src/pages/workspace/ui/conversation/QuoteSelection.tsx) | [라이트](snapshots/light/quote-selected.png) · [다크](snapshots/dark/quote-selected.png) |
| [pages/workspace/ui/conversation/ReactionPicker.tsx](../../src/pages/workspace/ui/conversation/ReactionPicker.tsx) | [라이트](snapshots/light/reaction-picker.png) · [다크](snapshots/dark/reaction-picker.png) |
| [pages/workspace/ui/conversation/Reactions.tsx](../../src/pages/workspace/ui/conversation/Reactions.tsx) | [라이트](snapshots/light/message-reaction.png) · [다크](snapshots/dark/message-reaction.png) |
| [pages/workspace/ui/conversation/ReplyQuote.tsx](../../src/pages/workspace/ui/conversation/ReplyQuote.tsx) | [라이트](snapshots/light/reply-quote.png) · [다크](snapshots/dark/reply-quote.png) |
| [pages/workspace/ui/conversation/ScheduledJobs.tsx](../../src/pages/workspace/ui/conversation/ScheduledJobs.tsx) | [라이트](snapshots/light/schedule-paused-history.png) · [다크](snapshots/dark/schedule-paused-history.png) |
| [pages/workspace/ui/conversation/ThreadDialog.tsx](../../src/pages/workspace/ui/conversation/ThreadDialog.tsx) | [라이트](snapshots/light/thread.png) · [다크](snapshots/dark/thread.png) |
| [pages/workspace/ui/conversation/Transcript.tsx](../../src/pages/workspace/ui/conversation/Transcript.tsx) | [라이트](snapshots/light/workspace-room.png) · [다크](snapshots/dark/workspace-room.png) |
| [pages/workspace/ui/conversation/TranscriptSlot.tsx](../../src/pages/workspace/ui/conversation/TranscriptSlot.tsx) | [라이트](snapshots/light/workspace-room.png) · [다크](snapshots/dark/workspace-room.png) |
| [pages/workspace/ui/conversation/WorkingIndicator.tsx](../../src/pages/workspace/ui/conversation/WorkingIndicator.tsx) | [라이트](snapshots/light/working-indicator.png) · [다크](snapshots/dark/working-indicator.png) |
| [pages/workspace/ui/dialogs/AddMembersDialog.tsx](../../src/pages/workspace/ui/dialogs/AddMembersDialog.tsx) | [라이트](snapshots/light/add-members.png) · [다크](snapshots/dark/add-members.png) |
| [pages/workspace/ui/dialogs/AdoptAgentSection.tsx](../../src/pages/workspace/ui/dialogs/AdoptAgentSection.tsx) | [라이트](snapshots/light/adopt-agent-empty.png) · [다크](snapshots/dark/adopt-agent-empty.png) |
| [pages/workspace/ui/dialogs/BotInfoPanel.tsx](../../src/pages/workspace/ui/dialogs/BotInfoPanel.tsx) | [라이트](snapshots/light/bot-profile.png) · [다크](snapshots/dark/bot-profile.png) |
| [pages/workspace/ui/dialogs/BotOnboardingBanner.tsx](../../src/pages/workspace/ui/dialogs/BotOnboardingBanner.tsx) | [라이트](snapshots/light/onboarding-failed.png) · [다크](snapshots/dark/onboarding-failed.png) |
| [pages/workspace/ui/dialogs/ColorSwatches.tsx](../../src/pages/workspace/ui/dialogs/ColorSwatches.tsx) | [라이트](snapshots/light/persona-swatches.png) · [다크](snapshots/dark/persona-swatches.png) |
| [pages/workspace/ui/dialogs/DeleteConfirmDialog.tsx](../../src/pages/workspace/ui/dialogs/DeleteConfirmDialog.tsx) | [라이트](snapshots/light/delete-confirm.png) · [다크](snapshots/dark/delete-confirm.png) |
| [pages/workspace/ui/dialogs/DialogsPanelSync.tsx](../../src/pages/workspace/ui/dialogs/DialogsPanelSync.tsx) | [라이트](snapshots/light/room-info-panel.png) · [다크](snapshots/dark/room-info-panel.png) |
| [pages/workspace/ui/dialogs/DirectoryField.tsx](../../src/pages/workspace/ui/dialogs/DirectoryField.tsx) | [라이트](snapshots/light/directory-invalid.png) · [다크](snapshots/dark/directory-invalid.png) |
| [pages/workspace/ui/dialogs/LaunchChoiceFields.tsx](../../src/pages/workspace/ui/dialogs/LaunchChoiceFields.tsx) | [라이트](snapshots/light/launch-choices.png) · [다크](snapshots/dark/launch-choices.png) |
| [pages/workspace/ui/dialogs/MemberChecklist.tsx](../../src/pages/workspace/ui/dialogs/MemberChecklist.tsx) | [라이트](snapshots/light/add-members.png) · [다크](snapshots/dark/add-members.png) |
| [pages/workspace/ui/dialogs/NewBotForm.tsx](../../src/pages/workspace/ui/dialogs/NewBotForm.tsx) | [라이트](snapshots/light/new-bot-form.png) · [다크](snapshots/dark/new-bot-form.png) |
| [pages/workspace/ui/dialogs/NewChatMenu.tsx](../../src/pages/workspace/ui/dialogs/NewChatMenu.tsx) | [라이트](snapshots/light/new-chat-menu.png) · [다크](snapshots/dark/new-chat-menu.png) |
| [pages/workspace/ui/dialogs/NewDialog.tsx](../../src/pages/workspace/ui/dialogs/NewDialog.tsx) | [라이트](snapshots/light/new-bot-form.png) · [다크](snapshots/dark/new-bot-form.png) |
| [pages/workspace/ui/dialogs/NewRoomForm.tsx](../../src/pages/workspace/ui/dialogs/NewRoomForm.tsx) | [라이트](snapshots/light/new-room-form.png) · [다크](snapshots/dark/new-room-form.png) |
| [pages/workspace/ui/dialogs/OnboardingEmptyState.tsx](../../src/pages/workspace/ui/dialogs/OnboardingEmptyState.tsx) | [라이트](snapshots/light/first-bot.png) · [다크](snapshots/dark/first-bot.png) |
| [pages/workspace/ui/dialogs/ProviderSelect.tsx](../../src/pages/workspace/ui/dialogs/ProviderSelect.tsx) | [라이트](snapshots/light/provider-options.png) · [다크](snapshots/dark/provider-options.png) |
| [pages/workspace/ui/dialogs/QuickCreateBot.tsx](../../src/pages/workspace/ui/dialogs/QuickCreateBot.tsx) | [라이트](snapshots/light/quick-create-bot.png) · [다크](snapshots/dark/quick-create-bot.png) |
| [pages/workspace/ui/dialogs/RelaunchConfirmDialog.tsx](../../src/pages/workspace/ui/dialogs/RelaunchConfirmDialog.tsx) | [라이트](snapshots/light/bot-relaunch-confirm.png) · [다크](snapshots/dark/bot-relaunch-confirm.png) |
| [pages/workspace/ui/dialogs/RoomInfoPanel.tsx](../../src/pages/workspace/ui/dialogs/RoomInfoPanel.tsx) | [라이트](snapshots/light/room-info-panel.png) · [다크](snapshots/dark/room-info-panel.png) |
| [pages/workspace/ui/dialogs/SettingsDialog.tsx](../../src/pages/workspace/ui/dialogs/SettingsDialog.tsx) | [라이트](snapshots/light/settings.png) · [다크](snapshots/dark/settings.png) |
| [pages/workspace/ui/dialogs/ToggleSwitch.tsx](../../src/pages/workspace/ui/dialogs/ToggleSwitch.tsx) | [라이트](snapshots/light/notifications-on.png) · [다크](snapshots/dark/notifications-on.png) |
| [pages/workspace/ui/dialogs/WorkspaceChanges.tsx](../../src/pages/workspace/ui/dialogs/WorkspaceChanges.tsx) | [라이트](snapshots/light/worktree-diff.png) · [다크](snapshots/dark/worktree-diff.png) |
| [pages/workspace/ui/dialogs/useDialogs.tsx](../../src/pages/workspace/ui/dialogs/useDialogs.tsx) | [라이트](snapshots/light/settings.png) · [다크](snapshots/dark/settings.png) |
| [pages/workspace/ui/dialogs/useMainColumnOverride.tsx](../../src/pages/workspace/ui/dialogs/useMainColumnOverride.tsx) | [라이트](snapshots/light/new-chat-menu.png) · [다크](snapshots/dark/new-chat-menu.png) |
| [pages/workspace/ui/palette/PaletteResultRow.tsx](../../src/pages/workspace/ui/palette/PaletteResultRow.tsx) | [라이트](snapshots/light/palette-search.png) · [다크](snapshots/dark/palette-search.png) |
| [pages/workspace/ui/palette/PaletteSlot.tsx](../../src/pages/workspace/ui/palette/PaletteSlot.tsx) | [라이트](snapshots/light/palette-search.png) · [다크](snapshots/dark/palette-search.png) |
| [pages/workspace/ui/sidebar/HistoryControls.tsx](../../src/pages/workspace/ui/sidebar/HistoryControls.tsx) | [라이트](snapshots/light/workspace-history.png) · [다크](snapshots/dark/workspace-history.png) |
| [pages/workspace/ui/sidebar/SidebarRow.tsx](../../src/pages/workspace/ui/sidebar/SidebarRow.tsx) | [라이트](snapshots/light/sidebar-selected-room.png) · [다크](snapshots/dark/sidebar-selected-room.png) |
| [pages/workspace/ui/sidebar/SidebarRowMenu.tsx](../../src/pages/workspace/ui/sidebar/SidebarRowMenu.tsx) | [라이트](snapshots/light/sidebar-row-menu.png) · [다크](snapshots/dark/sidebar-row-menu.png) |
| [pages/workspace/ui/sidebar/SidebarSlot.tsx](../../src/pages/workspace/ui/sidebar/SidebarSlot.tsx) | [라이트](snapshots/light/sidebar-rail.png) · [다크](snapshots/dark/sidebar-rail.png) |
| [pages/workspace/ui/sidebar/WorkspaceInbox.tsx](../../src/pages/workspace/ui/sidebar/WorkspaceInbox.tsx) | [라이트](snapshots/light/workspace-inbox.png) · [다크](snapshots/dark/workspace-inbox.png) |
| [shared/ui/Avatar.tsx](../../src/shared/ui/Avatar.tsx) | [라이트](snapshots/light/avatars.png) · [다크](snapshots/dark/avatars.png) |
| [shared/ui/Badge.tsx](../../src/shared/ui/Badge.tsx) | [라이트](snapshots/light/badges.png) · [다크](snapshots/dark/badges.png) |
| [shared/ui/Button.tsx](../../src/shared/ui/Button.tsx) | [라이트](snapshots/light/buttons.png) · [다크](snapshots/dark/buttons.png) |
| [shared/ui/Checkbox.tsx](../../src/shared/ui/Checkbox.tsx) | [라이트](snapshots/light/checkboxes.png) · [다크](snapshots/dark/checkboxes.png) |
| [shared/ui/ContextMenu.tsx](../../src/shared/ui/ContextMenu.tsx) | [라이트](snapshots/light/sidebar-row-menu.png) · [다크](snapshots/dark/sidebar-row-menu.png) |
| [shared/ui/Dialog.tsx](../../src/shared/ui/Dialog.tsx) | [라이트](snapshots/light/workspace-inbox.png) · [다크](snapshots/dark/workspace-inbox.png) |
| [shared/ui/DialogHost.tsx](../../src/shared/ui/DialogHost.tsx) | [라이트](snapshots/light/settings.png) · [다크](snapshots/dark/settings.png) |
| [shared/ui/IconButton.tsx](../../src/shared/ui/IconButton.tsx) | [라이트](snapshots/light/buttons.png) · [다크](snapshots/dark/buttons.png) |
| [shared/ui/Kbd.tsx](../../src/shared/ui/Kbd.tsx) | [라이트](snapshots/light/indicators.png) · [다크](snapshots/dark/indicators.png) |
| [shared/ui/Menu.tsx](../../src/shared/ui/Menu.tsx) | [라이트](snapshots/light/sidebar-row-menu.png) · [다크](snapshots/dark/sidebar-row-menu.png) |
| [shared/ui/PanelHost.tsx](../../src/shared/ui/PanelHost.tsx) | [라이트](snapshots/light/room-info-panel.png) · [다크](snapshots/dark/room-info-panel.png) |
| [shared/ui/Popover.tsx](../../src/shared/ui/Popover.tsx) | [라이트](snapshots/light/sidebar-row-menu.png) · [다크](snapshots/dark/sidebar-row-menu.png) |
| [shared/ui/ScrollArea.tsx](../../src/shared/ui/ScrollArea.tsx) | [라이트](snapshots/light/scrolling.png) · [다크](snapshots/dark/scrolling.png) |
| [shared/ui/SegmentedControl.tsx](../../src/shared/ui/SegmentedControl.tsx) | [라이트](snapshots/light/fields.png) · [다크](snapshots/dark/fields.png) |
| [shared/ui/Select.tsx](../../src/shared/ui/Select.tsx) | [라이트](snapshots/light/fields.png) · [다크](snapshots/dark/fields.png) |
| [shared/ui/Spinner.tsx](../../src/shared/ui/Spinner.tsx) | [라이트](snapshots/light/indicators.png) · [다크](snapshots/dark/indicators.png) |
| [shared/ui/StatusDot.tsx](../../src/shared/ui/StatusDot.tsx) | [라이트](snapshots/light/indicators.png) · [다크](snapshots/dark/indicators.png) |
| [shared/ui/TextArea.tsx](../../src/shared/ui/TextArea.tsx) | [라이트](snapshots/light/fields.png) · [다크](snapshots/dark/fields.png) |
| [shared/ui/TextField.tsx](../../src/shared/ui/TextField.tsx) | [라이트](snapshots/light/fields.png) · [다크](snapshots/dark/fields.png) |
| [shared/ui/Toast.tsx](../../src/shared/ui/Toast.tsx) | [라이트](snapshots/light/toast.png) · [다크](snapshots/dark/toast.png) |
| [shared/ui/Tooltip.tsx](../../src/shared/ui/Tooltip.tsx) | [라이트](snapshots/light/tooltip.png) · [다크](snapshots/dark/tooltip.png) |
| [shared/ui/shadcn/bubble.tsx](../../src/shared/ui/shadcn/bubble.tsx) | [라이트](snapshots/light/shadcn-messages.png) · [다크](snapshots/dark/shadcn-messages.png) |
| [shared/ui/shadcn/button.tsx](../../src/shared/ui/shadcn/button.tsx) | [라이트](snapshots/light/shadcn-buttons.png) · [다크](snapshots/dark/shadcn-buttons.png) |
| [shared/ui/shadcn/dialog.tsx](../../src/shared/ui/shadcn/dialog.tsx) | [라이트](snapshots/light/shadcn-confirmation.png) · [다크](snapshots/dark/shadcn-confirmation.png) |
| [shared/ui/shadcn/message.tsx](../../src/shared/ui/shadcn/message.tsx) | [라이트](snapshots/light/shadcn-messages.png) · [다크](snapshots/dark/shadcn-messages.png) |
| [shared/ui/shadcn/select.tsx](../../src/shared/ui/shadcn/select.tsx) | [라이트](snapshots/light/shadcn-grouped-select.png) · [다크](snapshots/dark/shadcn-grouped-select.png) |
