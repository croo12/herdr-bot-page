use std::{env, fs, path::PathBuf, time::Duration};

fn main() {
    let args: Vec<_> = env::args().skip(3).collect();
    let home = PathBuf::from(env::var_os("HERDR_BOT_HOME").unwrap());
    let blocked = home.join("blocked");
    let question = home.join("async-question");
    let status = if blocked.exists() { "blocked" } else if question.exists() || home.join("worker-still-running").exists() { "working" } else { "idle" };
    let worker = format!(
        r#"{{"name":"worker","pane_id":"p1","agent":"codex","agent_status":"{status}","cwd":"."}}"#
    );
    let peer_status = if home.join("reviewer-finishing").exists() { "working" } else { "idle" };
    let reviewer = format!(r#"{{"name":"peer","pane_id":"p2","agent":"codex","agent_status":"{peer_status}","cwd":"."}}"#);
    match (args[0].as_str(),args[1].as_str()) {
        ("session","list") => println!(r#"{{"sessions":[{{"name":"review-test","running":true}}]}}"#),
        ("agent","list") => println!(r#"{{"result":{{"agents":[{worker},{reviewer}]}}}}"#),
        ("agent","get") => println!(r#"{{"result":{{"agent":{}}}}}"#,if args[2]=="p1" {&worker} else {&reviewer}),
        ("agent","read") if home.join("unreadable-screen").exists() => {
            fs::write(home.join("read-failed"), "").unwrap();
            std::process::exit(1);
        }
        ("agent","read") if args.iter().any(|arg| arg == "visible") => {
            if args[2] == "p1" && question.exists() {
                match fs::read_to_string(question).unwrap().as_str() {
                    "closed" => println!("? 1 question\n• Waiting for background terminal (4m 01s · esc to interrupt)\n• Queued follow-up inputs\nshift+← to answer\n› Ask Codex to do anything\n← for agents · ? for shortcuts"),
                    "open" => println!("  Which suite?\n\n  › 1. Library\n    2. Windows\n    3. Other\n\n  enter submit   ctrl+] skip   shift+→ main prompt"),
                    "moved" => println!("  Which suite?\n\n    1. Library\n  › 2. Windows\n    3. Other\n\n  enter submit   ctrl+] skip   shift+→ main prompt"),
                    _ => panic!("unexpected question state"),
                }
            }
        }
        ("agent","read") if home.join("worker-question").exists() => println!("Question 1/1 (1 unanswered)\nWhich suite?\n  › 1. Library\n    2. All\n  tab to add notes | enter to submit answer\n  ←/→ to navigate questions | esc to interrupt"),
        ("agent","read") => println!("Would you like to run the following command?\n$ cargo test {}\n› 1. Yes, proceed (y)\n  2. Yes, always allow (p)\n  3. No (esc)\nPress enter to confirm or esc to cancel",fs::read_to_string(&blocked).unwrap()),
        ("agent","prompt") if args[2]=="p1" && args[3].contains("The permission request was denied") => {
            if home.join("reviewer-finishing").exists() {
                assert!(args[3].contains("Use the test worktree"));
                fs::File::create_new(home.join("denial-follow-up")).unwrap();
            }
            let room = fs::read_to_string(home.join("room")).unwrap();
            let cli = home.join("bin").join(format!("herdr-bot{}",env::consts::EXE_SUFFIX));
            assert!(std::process::Command::new(cli).env("HERDR_PANE_ID","p1")
                .args(["say",&room,"I will request permission for the corrected worktree."]).output().unwrap().status.success());
            println!(r#"{{"result":{{"agent":{worker}}}}}"#);
        }
        ("agent","prompt") if args[2]=="p1" => {
            if home.join("interrupt-worker-wait").exists() {
                fs::write(home.join("worker-still-running"), "").unwrap();
                eprintln!(r#"{{"error":{{"code":"connection_lost","message":"lost the prompt response"}}}}"#);
                std::process::exit(1);
            }
            if home.join("delegation-failure").exists() {
                eprintln!(r#"{{"error":{{"code":"agent_unavailable","message":"test worker is unavailable"}}}}"#);
                std::process::exit(1);
            }
            if home.join("delegation-room").exists() {
                let chat = args[3].split_once("arguments: say ").unwrap().1.split_whitespace().next().unwrap();
                fs::write(home.join("delegation-target"), chat).unwrap();
                if args[3].contains("Current request:\nCheck the delegated build\n") {
                    let cli = home.join("bin").join(format!("herdr-bot{}",env::consts::EXE_SUFFIX));
                    assert!(std::process::Command::new(cli).env("HERDR_PANE_ID","p1")
                        .args(["say",chat,"Which build should I check?"]).output().unwrap().status.success());
                    println!(r#"{{"result":{{"agent":{worker}}}}}"#);
                    return;
                }
            }
            fs::write(&blocked,"--lib").unwrap();
            println!(r#"{{"result":{{"agent":{}}}}}"#,worker.replace("idle","blocked"));
        }
        ("agent","wait") => {
            for _ in 0..1200 {
                if !blocked.exists() { break; }
                std::thread::sleep(Duration::from_millis(25));
            }
            if home.join("delegation-room").exists() {
                let cli = home.join("bin").join(format!("herdr-bot{}", env::consts::EXE_SUFFIX));
                assert!(std::process::Command::new(cli).env("HERDR_PANE_ID","p1")
                    .args(["say",&fs::read_to_string(home.join("delegation-target")).unwrap(),"Verified the delegated build"]).output().unwrap().status.success());
            }
            println!(r#"{{"result":{{"agent":{}}}}}"#,worker.replace("blocked","done"));
        }
        ("agent","prompt") if args[2]=="p2" => {
            assert_eq!(peer_status,"idle");
            if let Some((_,args)) = args[3].split_once("arguments: say --reply-to ") {
                fs::write(home.join("ticket"),args.split_whitespace().next().unwrap()).unwrap();
                println!(r#"{{"result":{{"agent":{reviewer}}}}}"#);
                return;
            }
            if home.join("delegation-room").exists() {
                let chat = args[3].split_once("arguments: say ").unwrap().1.split_whitespace().next().unwrap();
                let cli = home.join("bin").join(format!("herdr-bot{}", env::consts::EXE_SUFFIX));
                let mut command = std::process::Command::new(cli);
                command.env("HERDR_PANE_ID","p2");
                let marker = if home.join("delegation-failure").exists() { "delegated-again" } else { "delegated-once" };
                let origin = fs::read_to_string(home.join("delegation-room")).unwrap();
                if args[3].contains("Current request:\nWhich build should I check?") {
                    command.args(["say",chat,"Check the library build"]);
                } else if args[3].contains("Current request:\nVerified the delegated build") {
                    assert!(args[3].contains(&format!("your own answer with say {origin} ")));
                    command.args(["say",&origin,"I checked the result. The library build passes."]);
                } else if origin == chat && fs::File::create_new(home.join(marker)).is_ok() {
                    command.args(["message","worker","Check the delegated build"]);
                } else {
                    command.args(["pass",chat]);
                }
                assert!(command.output().unwrap().status.success());
            }
            println!(r#"{{"result":{{"agent":{reviewer}}}}}"#);
        }
        ("agent","send-keys") => {
            assert_eq!(args[2],"p1");
            if question.exists() {
                match (fs::read_to_string(&question).unwrap().as_str(), args[3].as_str()) {
                    ("closed", "shift+left") => fs::write(question, "open").unwrap(),
                    ("open", "down") => fs::write(question, "moved").unwrap(),
                    ("moved", "enter") => fs::remove_file(question).unwrap(),
                    _ => panic!("unexpected key for asynchronous question"),
                }
                println!(r#"{{"result":{{}}}}"#);
                return;
            }
            fs::write(home.join("key"),&args[3]).unwrap();
            fs::remove_file(blocked).unwrap();
            println!(r#"{{"result":{{}}}}"#);
        }
        _ => println!(r#"{{"result":{{}}}}"#),
    }
}
