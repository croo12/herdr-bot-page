use herdr_engine::Engine;
use serde_json::json;
use std::{
    fs,
    path::Path,
    process::Command,
    time::{Duration, Instant},
};

#[track_caller]
fn wait(mut condition: impl FnMut() -> bool) {
    let start = Instant::now();
    while !condition() {
        assert!(start.elapsed() < Duration::from_secs(15));
        std::thread::sleep(Duration::from_millis(30));
    }
}

#[test]
fn only_assigned_peer_can_decide_the_current_request() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path();
    let fake = home.join(format!("fake-herdr{}", std::env::consts::EXE_SUFFIX));
    assert!(Command::new("rustc")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/review_herdr.rs"))
        .arg("-o")
        .arg(&fake)
        .status()
        .unwrap()
        .success());
    std::env::set_var("HERDR_BIN_PATH", fake);
    std::env::set_var("HERDR_BOT_SESSION", "review-test");
    let cli = Path::new(env!("CARGO_BIN_EXE_herdr-bot-cli"));
    let engine = Engine::start(home.into(), cli, |_| {}).unwrap();
    for (id, pane) in [("worker", "p1"), ("peer", "p2")] {
        engine
            .call("bot.create", json!({"id":id,"name":id,"adoptPaneId":pane}))
            .unwrap();
    }
    let room = engine
        .call(
            "room.create",
            json!({"name":"Project","memberIds":["worker","peer"]}),
        )
        .unwrap()["chat"]["id"]
        .as_str()
        .unwrap()
        .to_string();
    fs::write(home.join("room"), &room).unwrap();
    for decision in ["approve", "deny", "human"] {
        let reason = if decision == "deny" {
            "Use the test worktree"
        } else {
            "Test scope checked"
        };
        engine
            .call(
                "message.send",
                json!({"chatId":room,"clientNonce":decision,"text":"Run the library tests"}),
            )
            .unwrap();
        let ticket_path = home.join("ticket");
        wait(|| ticket_path.exists());
        let ticket = fs::read_to_string(&ticket_path).unwrap();
        fs::remove_file(ticket_path).unwrap();
        let decide = |pane: &str| {
            Command::new(cli)
                .env("HERDR_BOT_HOME", home)
                .env("HERDR_PANE_ID", pane)
                .args([
                    "say",
                    "--reply-to",
                    &ticket,
                    "--decision",
                    decision,
                    &room,
                    reason,
                ])
                .output()
                .unwrap()
        };
        assert!(!decide("p1").status.success());
        if decision == "approve" {
            fs::write(home.join("blocked"), "--all-targets").unwrap();
            assert!(!decide("p2").status.success());
            assert!(!home.join("key").exists());
            fs::write(home.join("blocked"), "--lib").unwrap();
        }
        if decision == "deny" {
            fs::write(home.join("reviewer-finishing"), "").unwrap();
        }
        let result = decide("p2");
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert!(!decide("p2").status.success());
        let transcript = engine
            .call("transcript.page", json!({"chatId":room}))
            .unwrap();
        let card = transcript["entries"]
            .as_array()
            .unwrap()
            .iter()
            .rev()
            .find(|entry| entry["kind"] == "prompt")
            .unwrap();
        let replies: Vec<_> = transcript["entries"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|entry| entry["replyTo"] == card["id"])
            .collect();
        assert_eq!(replies.len(), 1);
        assert_eq!(replies[0]["message"]["content"], reason);
        assert_eq!(replies[0]["author"]["id"], "peer");
        assert_eq!(replies[0]["permissionDecision"], decision);
        assert_eq!(card["permissionReview"]["decision"], decision);
        assert_eq!(card["permissionReview"]["reviewerId"], "peer");
        assert_eq!(card["permissionReview"]["reason"], reason);
        if decision == "human" {
            assert_eq!(card["status"], "pending");
            assert!(!home.join("key").exists());
            engine.call("prompt.answer",json!({"botId":"worker","signature":card["prompt"]["signature"],"action":"cancel"})).unwrap();
        } else {
            assert_eq!(card["status"], "answered");
            assert_eq!(
                fs::read_to_string(home.join("key")).unwrap(),
                if decision == "approve" {
                    "enter"
                } else {
                    "esc"
                }
            );
        }
        if decision == "deny" || decision == "human" {
            wait(|| engine.call("host.status", json!({})).unwrap()["runningChatIds"] == json!([]));
            let page = engine
                .call("transcript.page", json!({"chatId":room}))
                .unwrap();
            let entries = page["entries"].as_array().unwrap();
            let mut after_denial = entries
                .iter()
                .filter(|entry| entry["seq"].as_i64().unwrap() > card["seq"].as_i64().unwrap());
            assert_eq!(
                after_denial
                    .clone()
                    .filter(|entry| entry["author"]["id"] == "worker"
                        && entry["message"]["content"]
                            == "I will request permission for the corrected worktree.")
                    .count(),
                1
            );
            if decision == "deny" {
                assert!(!after_denial.any(|entry| entry["kind"] == "notice"));
                assert!(home.join("denial-follow-up").exists());
                fs::remove_file(home.join("reviewer-finishing")).unwrap();
            }
        }
        fs::remove_file(home.join("key")).unwrap();
        // Let the mirror observe the end of this request before repeating it.
        wait(|| {
            let bots = engine.call("chat.list", json!({})).unwrap();
            bots.as_array()
                .unwrap()
                .iter()
                .any(|bot| bot["id"] == "worker" && bot["bot"]["status"] == "idle")
        });
    }
    verify_async_question_while_working(&engine, home);
    verify_delegation_thread(&engine, home);
}

fn verify_async_question_while_working(engine: &std::sync::Arc<Engine>, home: &Path) {
    let question = home.join("async-question");
    fs::write(&question, "closed").unwrap();
    let locations = || engine.call("prompt.pendingLocations", json!({})).unwrap();
    let worker = || {
        engine
            .call("chat.list", json!({}))
            .unwrap()
            .as_array()
            .unwrap()
            .iter()
            .find(|chat| chat["id"] == "worker")
            .unwrap()
            .clone()
    };
    wait(|| worker()["bot"]["pendingPrompt"]["navigation"] == "questionqueue");
    assert_eq!(worker()["bot"]["status"], "working");
    let location = locations()[0].clone();
    let queued = worker()["bot"]["pendingPrompt"]["signature"].clone();
    let answer = |action, signature: &serde_json::Value, key| {
        engine.call(
            "prompt.answer",
            json!({"botId":"worker","action":action,"signature":signature,"key":key}),
        )
    };
    assert!(answer("cancel", &queued, "").is_err());
    assert_eq!(fs::read_to_string(&question).unwrap(), "closed");
    answer("open", &queued, "").unwrap();
    wait(|| worker()["bot"]["pendingPrompt"]["question"] == "Which suite?");
    assert_eq!(locations()[0]["entryId"], location["entryId"]);
    assert!(answer("option", &queued, "2").is_err());
    let signature = worker()["bot"]["pendingPrompt"]["signature"].clone();
    answer("option", &signature, "2").unwrap();
    assert!(!question.exists());
    wait(|| locations().as_array().unwrap().is_empty());
    let page = engine
        .call("transcript.page", json!({"chatId":location["chatId"]}))
        .unwrap();
    let card = page["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["id"] == location["entryId"])
        .unwrap();
    assert_eq!(card["answer"]["label"], "Windows");
}

fn verify_delegation_thread(engine: &std::sync::Arc<Engine>, home: &Path) {
    let room = engine
        .call(
            "room.create",
            json!({"name":"Delegation","memberIds":["peer"]}),
        )
        .unwrap()["chat"]["id"]
        .clone();
    fs::write(home.join("delegation-room"), room.as_str().unwrap()).unwrap();
    let private = engine
        .call("chat.openDirect", json!({"botId":"worker","paneId":"p2"}))
        .unwrap()["id"]
        .clone();
    let page = |chat: &serde_json::Value, pane: Option<&str>| {
        engine
            .call("transcript.page", json!({"chatId":chat,"paneId":pane}))
            .unwrap()["entries"]
            .clone()
    };
    let listed = engine.call("chat.list", json!({})).unwrap();
    let pair = listed
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["id"] == private)
        .unwrap();
    assert_eq!(pair["name"], "peer ↔ worker");
    assert_eq!(pair["includesUser"], false);
    assert_eq!(page(&private, None), page(&private, Some("p2")));
    assert!(
        herdr_engine::ipc::request(home, "transcript.page", &json!({"chatId":private})).is_err()
    );
    assert!(engine
        .call(
            "message.send",
            json!({"chatId":private, "text":"observer write"})
        )
        .is_err());
    assert!(engine
        .call(
            "transcript.page",
            json!({"chatId":private, "paneId":"unknown"})
        )
        .is_err());

    for (index, decision) in ["approve", "human", "answer"].into_iter().enumerate() {
        if decision == "answer" {
            fs::write(home.join("worker-question"), "").unwrap();
        }
        let _ = fs::remove_file(home.join("ticket"));
        let _ = fs::remove_file(home.join("delegated-once"));
        let question = engine
            .call(
                "message.send",
                json!({"chatId":room,"text":"Delegate build verification"}),
            )
            .unwrap()["entryId"]
            .clone();
        let thread = || {
            engine
                .call(
                    "transcript.thread",
                    json!({"chatId":room,"rootId":question}),
                )
                .unwrap()["entries"]
                .clone()
        };
        wait(|| home.join("ticket").exists());
        let ticket = fs::read_to_string(home.join("ticket")).unwrap();
        let private_entries = page(&private, Some("p2"));
        let card = private_entries
            .as_array()
            .unwrap()
            .iter()
            .rev()
            .find(|entry| entry["kind"] == "prompt")
            .unwrap();
        assert_eq!(card["permissionReview"]["reviewerId"], "peer");
        let observed = engine
            .call(
                "transcript.thread",
                json!({"chatId":private, "rootId":card["id"]}),
            )
            .unwrap();
        assert_eq!(observed["entries"][0]["id"], card["id"]);
        assert!(engine
            .call(
                "message.react",
                json!({"chatId":private, "entryId":card["id"], "emoji":"ok"})
            )
            .is_err());
        let bots = engine.call("chat.list", json!({})).unwrap();
        let worker = bots
            .as_array()
            .unwrap()
            .iter()
            .find(|chat| chat["id"] == "worker")
            .unwrap();
        assert!(worker["awaitingUserResponse"].is_null());
        assert!(worker["bot"]["pendingPrompt"].is_null());
        assert_eq!(thread().as_array().unwrap().len(), 1);
        assert!(engine
            .call(
                "prompt.answer",
                json!({"botId":"worker","signature":card["prompt"]["signature"],"action":"cancel"})
            )
            .is_err());
        let decide = |pane| {
            let reason = if decision == "answer" {
                "1"
            } else {
                "I need this build checked."
            };
            engine.call("cli.say",json!({"paneId":pane,"chatId":private,"replyTo":ticket,"decision":decision,"text":reason}))
        };
        assert!(decide("p1").is_err());
        let missing_decision = engine.call(
            "cli.say",
            json!({"paneId":"p2","chatId":private,"replyTo":ticket,"text":"I am reviewing this."}),
        ).unwrap_err();
        assert!(missing_decision.to_string().contains("--decision"));
        assert_eq!(thread().as_array().unwrap().len(), 1);
        decide("p2").unwrap();
        if decision == "human" {
            let referred = thread();
            let bots = engine.call("chat.list", json!({})).unwrap();
            let worker = bots
                .as_array()
                .unwrap()
                .iter()
                .find(|chat| chat["id"] == "worker")
                .unwrap();
            assert_eq!(
                worker["bot"]["pendingPrompt"]["signature"],
                card["prompt"]["signature"]
            );
            assert_eq!(referred[1]["author"]["id"], "peer");
            assert_eq!(referred[1]["promptTargetId"], "worker");
            assert_eq!(
                referred[1]["permissionReview"]["reason"],
                "I need this build checked."
            );
            engine.call("prompt.answer",json!({"botId":"worker","signature":card["prompt"]["signature"],"action":"option","key":card["prompt"]["options"][0]["key"]})).unwrap();
        }
        wait(|| {
            thread().as_array().unwrap().iter().any(|entry| {
                entry["message"]["content"] == "I checked the result. The library build passes."
            })
        });
        let visible = page(&room, None);
        assert!(visible
            .as_array()
            .unwrap()
            .iter()
            .all(|entry| entry["author"]["id"] != "worker" && entry.get("delegation").is_none()));
        let messages = page(&private, Some("p2"));
        let search = json!({"chatId":private, "query":"Verified the delegated build"});
        assert_eq!(
            engine.call("message.search", search.clone()).unwrap()[0]["chatName"],
            pair["name"]
        );
        assert_eq!(
            herdr_engine::ipc::request(home, "message.search", &search).unwrap(),
            json!([])
        );
        assert_eq!(page(&private, None), messages);
        for text in [
            "Check the delegated build",
            "Which build should I check?",
            "Check the library build",
            "Verified the delegated build",
        ] {
            let count = |entries: &serde_json::Value| {
                entries
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|entry| entry["message"]["content"] == text)
                    .count()
            };
            assert_eq!(count(&visible), 0);
            assert_eq!(count(&messages), index + 1);
        }
        wait(|| engine.call("host.status", json!({})).unwrap()["runningChatIds"] == json!([]));
    }
    fs::write(home.join("delegation-failure"), "").unwrap();
    engine
        .call("message.send", json!({"chatId":room,"text":"Check again"}))
        .unwrap();
    let inbox = || engine.call("cli.inbox", json!({"paneId":"p1"})).unwrap();
    wait(|| {
        inbox()
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["chatId"] == private && item["state"] == "unconfirmed")
    });
    let deliveries = inbox();
    let failed = deliveries
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["chatId"] == private && item["state"] == "unconfirmed")
        .unwrap();
    engine
        .call(
            "cli.inbox",
            json!({"paneId":"p1","ack":failed["messageId"]}),
        )
        .unwrap();
    assert!(inbox()
        .as_array()
        .unwrap()
        .iter()
        .all(|item| item["messageId"] != failed["messageId"]));

    // The pane keeps working when Herdr loses its wait response. Its first
    // approval can appear after the worker has already released its in-memory turn.
    fs::remove_file(home.join("delegation-failure")).unwrap();
    fs::remove_file(home.join("delegated-once")).unwrap();
    fs::remove_file(home.join("ticket")).ok();
    fs::write(home.join("interrupt-worker-wait"), "").unwrap();
    engine
        .call(
            "message.send",
            json!({"chatId":room,"text":"Verify the build again"}),
        )
        .unwrap();
    wait(|| {
        home.join("worker-still-running").exists()
            && inbox()
                .as_array()
                .unwrap()
                .iter()
                .any(|entry| entry["chatId"] == private && entry["state"] == "unconfirmed")
    });
    fs::write(home.join("blocked"), "--lib").unwrap();
    wait(|| home.join("ticket").exists());
    let ticket = fs::read_to_string(home.join("ticket")).unwrap();
    let entries = page(&private, Some("p2"));
    let card = entries
        .as_array()
        .unwrap()
        .iter()
        .rev()
        .find(|entry| entry["kind"] == "prompt")
        .unwrap();
    assert_eq!(card["requestedReviewer"], "peer");
    assert!(engine
        .call(
            "prompt.answer",
            json!({"botId":"worker","signature":card["prompt"]["signature"],"action":"cancel"})
        )
        .is_err());
    fs::write(home.join("unreadable-screen"), "").unwrap();
    wait(|| home.join("read-failed").exists());
    let worker = || {
        engine
            .call("chat.list", json!({}))
            .unwrap()
            .as_array()
            .unwrap()
            .iter()
            .find(|chat| chat["id"] == "worker")
            .unwrap()
            .clone()
    };
    assert!(worker()["awaitingUserResponse"].is_null());
    fs::remove_file(home.join("unreadable-screen")).unwrap();
    fs::remove_file(home.join("worker-still-running")).unwrap();
    engine.call("cli.say", json!({"paneId":"p2","chatId":private,"replyTo":ticket,"decision":"deny","text":"I have enough information."})).unwrap();
}
