# Rust 작성과 리뷰

`native/`의 Rust 코드를 작성하거나 리뷰할 때는 프로젝트에 설치한 [Apollo Rust Best Practices](../.agents/skills/rust-best-practices/SKILL.md)를 적용한다. 변경과 관련된 장을 읽고 실제 호출부를 확인한다. 예를 들어 함수 시그니처를 바꿀 때는 누가 값을 소유하는지, 호출 이후에도 원래 값이 필요한지를 보고 대여·이동·복사 중에서 선택한다.

리뷰 결과에는 직접 읽은 코드의 위치와 판단 근거를 적는다. Clippy와 테스트는 실행한 명령과 결과를 별도로 기록한다. 저장소 API를 다룰 때는 [저장소의 Serde 경계](src/storage/AGENTS.md)도 적용한다.

IPC 요청의 파싱과 응답 형식은 `controller`가 소유한다. 기능 함수는 작업에 필요한 타입을 인자로 받고 호출자가 사용할 결과를 반환한다. 예를 들어 방 생성 컨트롤러는 `CreateRoomRequest`를 파싱한 뒤 `RoomDraft`로 변환해 방 생성 함수에 넘긴다.

도메인 생성자는 전달받은 값으로 객체를 생성하고 그 객체의 불변조건을 검증한다. 기존 pane을 채택할지, 새 에이전트를 실행할지, 생성 후 인사를 보낼지는 생성자를 호출하는 쪽에서 결정한다.

SQLite 접근은 `storage`가 담당한다. 도메인 운영 코드에서는 타입으로 작업하고, JSON 형식 검증은 테스트에서 수행한다. `npm run check:architecture`는 저장소 API에 `serde_json::Value`가 노출되면 실패한다. 도메인의 기존 JSON 사용 모듈은 [예외 목록](tests/architecture/json_exceptions.txt)과 대조한다. 마지막 사용을 제거할 때 해당 항목도 삭제한다.

프로젝트 스킬의 원본은 [Apollo 저장소의 고정 리비전](https://github.com/apollographql/skills/tree/8d0129fdc96a1b80d999a6682e48fc11e137dc09/skills/rust-best-practices)이다.
