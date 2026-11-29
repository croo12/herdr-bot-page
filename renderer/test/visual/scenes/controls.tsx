import type { ReactNode } from "react";
import { useState } from "react";
import { Plus, Settings } from "lucide-react";
import {
  Avatar,
  Badge,
  Button,
  Checkbox,
  IconButton,
  Kbd,
  ScrollArea,
  SegmentedControl,
  Select,
  Spinner,
  StatusDot,
  TextArea,
  TextField,
  Tooltip,
  useToast,
} from "#shared/ui/index.tsx";

function Row({ children }: { children: ReactNode }) {
  return (
    <div style={{ display: "flex", gap: 10, alignItems: "center", flexWrap: "wrap" }}>
      {children}
    </div>
  );
}

const options = [
  { value: "bot", label: "봇" },
  { value: "room", label: "그룹 채팅" },
];
function ChoiceFields() {
  const [value, setValue] = useState("bot");
  return (
    <>
      <SegmentedControl
        aria-label="대화 유형"
        options={options}
        value={value}
        onChange={setValue}
      />
      <Select
        label="대화 유형"
        options={[...options, { value: "archived", label: "보관됨", disabled: true }]}
        value={value}
        onChange={setValue}
      />
    </>
  );
}
function Feedback() {
  const toast = useToast();
  return (
    <Row>
      <Tooltip label="환경 설정 열기">
        <button type="button" aria-label="환경 설정">
          <Settings size={18} />
        </button>
      </Tooltip>
      <Button onClick={() => toast.show("변경 사항을 저장했습니다.", 60000)}>저장</Button>
    </Row>
  );
}
export const scenes = {
  avatars: () => (
    <Row>
      <Avatar kind="user" label="나" />
      <Avatar kind="bot" color="blue" name="Forge" size="sm" statusDot="blocked" />
      <Avatar kind="bot" color="orange" name="Atlas" size="lg" shape="circle" />
      <Avatar
        kind="room"
        meLabel="나"
        members={[
          { color: "blue", name: "Forge" },
          { color: "orange", name: "Atlas" },
          { color: "green", name: "Scout" },
        ]}
      />
    </Row>
  ),
  badges: () => (
    <Row>
      {(["neutral", "accent", "accent-mine", "late", "key"] as const).map((tone, i) => (
        <Badge tone={tone} key={tone}>
          {["대기", "반응 1", "반응 2", "늦은 답장", "A"][i]}
        </Badge>
      ))}
    </Row>
  ),
  buttons: () => (
    <Row>
      <Button variant="primary">실행</Button>
      <Button>취소</Button>
      <Button variant="danger">삭제</Button>
      <Button variant="ghost">보기</Button>
      <Button disabled>대기</Button>
      <IconButton aria-label="추가">
        <Plus size={16} />
      </IconButton>
    </Row>
  ),
  checkboxes: () => (
    <Row>
      <Checkbox>선택</Checkbox>
      <Checkbox defaultChecked>선택됨</Checkbox>
      <Checkbox disabled>사용 불가</Checkbox>
    </Row>
  ),
  indicators: () => (
    <Row>
      <StatusDot tone="blocked" />
      <StatusDot tone="working" />
      <StatusDot tone="unread" />
      <Spinner label="준비 중" />
      <Kbd>Ctrl</Kbd>
      <Kbd>K</Kbd>
    </Row>
  ),
  fields: () => (
    <div style={{ display: "grid", gap: 12 }}>
      <TextField label="봇 이름" defaultValue="코드 리뷰어" />
      <TextField
        label="작업 폴더"
        invalid
        helperText="폴더를 찾을 수 없습니다"
        defaultValue="Z:/repo"
      />
      <TextArea label="지침" defaultValue="변경 내용을 검토하고 근거를 알려주세요." />
      <ChoiceFields />
    </div>
  ),
  scrolling: () => (
    <ScrollArea style={{ height: 100 }}>
      {Array.from({ length: 10 }, (_, i) => (
        <p key={i}>검토할 메시지 {i + 1}</p>
      ))}
    </ScrollArea>
  ),
  feedback: Feedback,
};
