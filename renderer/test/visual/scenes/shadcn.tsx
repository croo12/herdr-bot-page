import { Archive, Plus } from "lucide-react";
import { Avatar } from "#shared/ui/Avatar.tsx";
import { Button } from "#shared/ui/shadcn/button.tsx";
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from "#shared/ui/shadcn/dialog.tsx";
import {
  Select,
  SelectContent,
  SelectGroup,
  SelectItem,
  SelectLabel,
  SelectSeparator,
  SelectTrigger,
  SelectValue,
} from "#shared/ui/shadcn/select.tsx";
import { Bubble, BubbleContent, BubbleGroup, BubbleReactions } from "#shared/ui/shadcn/bubble.tsx";
import {
  Message,
  MessageAvatar,
  MessageContent,
  MessageFooter,
  MessageGroup,
  MessageHeader,
} from "#shared/ui/shadcn/message.tsx";

function Messages() {
  return (
    <MessageGroup>
      <Message align="end">
        <MessageAvatar>
          <Avatar kind="user" label="나" size="sm" />
        </MessageAvatar>
        <MessageContent>
          <MessageHeader>나</MessageHeader>
          <Bubble align="end">
            <BubbleContent>작업 결과를 알려주세요.</BubbleContent>
          </Bubble>
          <MessageFooter>오후 2:25</MessageFooter>
        </MessageContent>
      </Message>
      <Message>
        <MessageAvatar>
          <Avatar kind="bot" color="blue" name="Forge" size="sm" />
        </MessageAvatar>
        <MessageContent>
          <MessageHeader>Forge</MessageHeader>
          <BubbleGroup>
            <Bubble variant="secondary">
              <BubbleContent>두 파일을 검토했습니다.</BubbleContent>
            </Bubble>
            <Bubble variant="outline">
              <BubbleContent>변경 사항을 확인해 주세요.</BubbleContent>
              <BubbleReactions align="end">✓ 2</BubbleReactions>
            </Bubble>
          </BubbleGroup>
          <MessageFooter>오후 2:30</MessageFooter>
        </MessageContent>
      </Message>
    </MessageGroup>
  );
}

function Actions() {
  return (
    <div style={{ display: "flex", gap: 10, flexWrap: "wrap", alignItems: "center" }}>
      <Button>저장</Button>
      <Button variant="outline" size="sm">
        편집
      </Button>
      <Button variant="secondary">미리보기</Button>
      <Button variant="destructive">
        <Archive />
        보관
      </Button>
      <Button variant="link">도움말</Button>
      <Button variant="ghost" size="icon" aria-label="추가">
        <Plus />
      </Button>
      <Button disabled>대기 중</Button>
    </div>
  );
}

function BubbleVariants() {
  return (
    <BubbleGroup>
      <Bubble variant="tinted">
        <BubbleContent>예정된 작업</BubbleContent>
      </Bubble>
      <Bubble variant="muted">
        <BubbleContent render={<button type="button" aria-label="이전 버전" />}>
          이전 버전
        </BubbleContent>
      </Bubble>
      <Bubble variant="destructive">
        <BubbleContent>실행 실패</BubbleContent>
      </Bubble>
      <Bubble variant="ghost">
        <BubbleContent>답변 대기</BubbleContent>
      </Bubble>
    </BubbleGroup>
  );
}

function Confirmation() {
  return (
    <Dialog>
      <DialogTrigger render={<Button variant="outline" />}>작업 보관</DialogTrigger>
      <DialogContent closeLabel="닫기">
        <DialogHeader>
          <DialogTitle>작업을 보관할까요?</DialogTitle>
          <DialogDescription>보관한 작업은 작업 목록에서 다시 열 수 있습니다.</DialogDescription>
        </DialogHeader>
        <DialogFooter>
          <DialogClose render={<Button variant="outline" />}>취소</DialogClose>
          <DialogClose render={<Button />}>보관</DialogClose>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

const activeBots = ["Forge", "Lens", "Writer"];
const archivedBots = ["Atlas", "Luna", "Orion", "Nova", "Iris", "Vega"];

function GroupedSelect() {
  return (
    <Select defaultValue="Forge">
      <SelectTrigger aria-label="담당자">
        <SelectValue />
      </SelectTrigger>
      <SelectContent align="start" alignItemWithTrigger={false}>
        <SelectGroup>
          <SelectLabel>작업 가능</SelectLabel>
          {activeBots.map((name) => (
            <SelectItem key={name} value={name}>
              {name}
            </SelectItem>
          ))}
        </SelectGroup>
        <SelectSeparator />
        <SelectGroup>
          <SelectLabel>보관됨</SelectLabel>
          {archivedBots.map((name) => (
            <SelectItem key={name} value={name} disabled>
              {name}
            </SelectItem>
          ))}
        </SelectGroup>
      </SelectContent>
    </Select>
  );
}

export const scenes = {
  "shadcn-messages": Messages,
  "shadcn-buttons": Actions,
  "shadcn-bubble-variants": BubbleVariants,
  "shadcn-confirmation": Confirmation,
  "shadcn-grouped-select": GroupedSelect,
};
