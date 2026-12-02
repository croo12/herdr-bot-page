use crate::domain::prompt::{Navigation, PendingPrompt, PromptKind, PromptOption};
use crate::infrastructure::herdr::prompt_signature;
use regex::Regex;
use std::sync::LazyLock;

static BADGE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\?\s+[1-9]\d* questions?$").unwrap());
static PROGRESS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d+ of \d+$").unwrap());
static CHOICE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s*(›)?\s*(\d+)\.\s+(.+)$").unwrap());

/// Use only the visible viewport. A menu in scrollback must never authorize a key press.
pub(super) fn parse(screen: &str) -> Option<PendingPrompt> {
    parse_with_draft(screen, None)
}

pub(super) fn draft_matches(screen: &str, prompt: &PendingPrompt, text: &str) -> bool {
    parse_with_draft(screen, Some((prompt, text)))
        .is_some_and(|current| current.signature == prompt.signature)
}

fn parse_with_draft(screen: &str, draft: Option<(&PendingPrompt, &str)>) -> Option<PendingPrompt> {
    let lines: Vec<_> = screen.lines().map(str::trim_end).collect();
    if let Some(hint) = lines.iter().rposition(|line| {
        matches!(
            line.trim(),
            "shift+← to answer" | "⇧← to answer" | "shift+left to answer"
        )
    }) {
        let mut below = lines[hint + 1..]
            .iter()
            .copied()
            .map(str::trim)
            .filter(|line| !line.is_empty());
        if below
            .next()
            .is_some_and(|line| line.starts_with('›') && !CHOICE.is_match(line))
            && below.all(|line| {
                !line.starts_with('›') && (line.contains(" · ") || line.contains("for shortcuts"))
            })
        {
            if let Some(badge) = lines[..hint]
                .iter()
                .rev()
                .map(|line| line.trim())
                .find(|line| BADGE.is_match(line))
            {
                return Some(form(badge, badge, vec![], None, Navigation::QuestionQueue));
            }
        }
    }

    let footer = lines.iter().rposition(|line| {
        line.trim_start()
            .to_ascii_lowercase()
            .starts_with("enter submit")
    })?;
    let hints = lines[footer..].join(" ").to_ascii_lowercase();
    if !(hints.contains("ctrl+] skip") || hints.contains("⌃] skip"))
        || !(hints.contains("main prompt") || hints.contains("prev question"))
    {
        return None;
    }
    // A composer below this menu means the question no longer has keyboard focus.
    if lines[footer + 1..]
        .iter()
        .any(|line| line.trim_start().starts_with('›'))
    {
        return None;
    }
    let above = &lines[..footer];
    let last = above.iter().rposition(|line| !line.is_empty())?;
    let mut options = Vec::<PromptOption>::new();
    let text_start = match draft {
        Some((prompt, text)) if prompt.free_text_key.as_deref() == Some("text") => {
            // The composer can wrap pasted text across several visible rows.
            let mut start = last;
            let mut value = above[last].trim().to_owned();
            while value.len() < text.len() && start > 0 {
                start -= 1;
                value = format!("{} {value}", above[start].trim());
            }
            (value == text).then_some(start)
        }
        None if above[last].trim() == "Type your answer" => Some(last),
        _ => None,
    };
    let (start, free_text_key) = if let Some(start) = text_start {
        options.push(PromptOption {
            key: "text".into(),
            label: "Type your answer".into(),
            detail: None,
            checked: None,
            selected: false,
        });
        (start, Some("text".into()))
    } else {
        let start = above[..=last]
            .iter()
            .rposition(|line| CHOICE.captures(line).is_some_and(|row| &row[2] == "1"))?;
        for line in &above[start..=last] {
            if let Some(row) = CHOICE.captures(line) {
                if row[2].parse::<usize>().ok()? != options.len() + 1 {
                    return None;
                }
                options.push(PromptOption {
                    key: row[2].to_owned(),
                    label: row[3].trim().into(),
                    detail: None,
                    checked: None,
                    selected: row.get(1).is_some(),
                });
            } else if line.starts_with("    ") {
                let option = options.last_mut()?;
                option.label.push(' ');
                option.label.push_str(line.trim());
            } else if !line.is_empty() {
                return None;
            }
        }
        if options.iter().filter(|option| option.selected).count() != 1 {
            return None;
        }
        let other = options.last_mut()?;
        if let Some((expected, text)) = draft {
            if !other.selected || other.label != text {
                return None;
            }
            other.label = expected.options.last()?.label.clone();
        }
        if !matches!(other.label.as_str(), "Other" | "Other (write an answer)") {
            return None;
        }
        (start, Some(other.key.clone()))
    };
    let before = &above[..start];
    let end = before.iter().rposition(|line| !line.is_empty())?;
    let progress = before[..end]
        .iter()
        .rposition(|line| PROGRESS.is_match(line.trim()));
    let start = progress.map_or_else(
        || {
            before[..end]
                .iter()
                .rposition(|line| line.is_empty() || !line.starts_with("  "))
                .map_or(0, |index| index + 1)
        },
        |index| index + 1,
    );
    let question = before[start..=end]
        .iter()
        .map(|line| line.trim())
        .collect::<Vec<_>>()
        .join(" ")
        .trim()
        .to_owned();
    if question.is_empty() {
        return None;
    }
    Some(form(
        progress.map_or("async question", |index| before[index].trim()),
        &question,
        options,
        free_text_key,
        Navigation::AsyncQuestion,
    ))
}

fn form(
    header: &str,
    question: &str,
    options: Vec<PromptOption>,
    free_text_key: Option<String>,
    navigation: Navigation,
) -> PendingPrompt {
    PendingPrompt {
        signature: prompt_signature::codex_menu(header, question, &[], &options),
        kind: PromptKind::Question,
        title: None,
        header: None,
        progress: None,
        question: question.to_owned(),
        body: vec![],
        options,
        multi_select: false,
        free_text_key,
        navigation: Some(navigation),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const FOOTER: &str = "  enter submit   ctrl+] skip   shift+→ main prompt";

    #[test]
    fn verifies_the_pasted_answer_in_the_same_focused_question() {
        for (form, edited) in [
            ("  Type your answer", "  another answer"),
            (
                "  › 1. Linux\n    2. Other",
                "    1. Linux\n  › 2. another answer",
            ),
        ] {
            let screen = |body: &str| format!("  Which platform?\n\n{body}\n\n{FOOTER}");
            let prompt = parse(&screen(form)).unwrap();
            let draft = screen(edited);
            assert!(draft_matches(&draft, &prompt, "another answer"));
            assert!(!draft_matches(&draft, &prompt, "different answer"));
            assert!(!draft_matches(
                &draft.replace("Which platform?", "New question?"),
                &prompt,
                "another answer"
            ));
            assert!(!draft_matches(
                &format!("{draft}\n› Ask Codex to do anything"),
                &prompt,
                "another answer"
            ));
        }
    }

    #[test]
    fn requires_an_active_question_badge_shortcut_and_composer() {
        let badge = "? 1 question\n• Queued follow-up inputs\nshift+← to answer\n› Ask Codex to do anything";
        assert!(parse(badge).is_some());
        assert!(parse(&badge.replace("? 1 question", "")).is_none());
        assert!(parse(&badge.replace("shift+← to answer", "")).is_none());
        assert!(parse(&format!("{badge}\nold terminal output\n› New composer")).is_none());
    }
}
