use crate::domain::prompt::{Navigation, PendingPrompt, PromptKind, PromptOption};
use crate::infrastructure::herdr::prompt_signature;
use anyhow::{anyhow, bail, Result};
use regex::Regex;
use std::{sync::LazyLock, thread, time::Duration};
static ROW: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s*(❯|›)?\s*(\d+)\.\s+(?:\[([ ✔✓xX])\]\s*)?(.+)$").unwrap());
static LETTER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s*(❯|›)?\s*([A-Z])\s+()(.+)$").unwrap());
static QUESTION_HEADER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^Question (\d+)/(\d+)\b").unwrap());

fn codex_menu(raw: &str) -> Option<PendingPrompt> {
    let lines: Vec<_> = raw
        .lines()
        .map(str::trim_end)
        .filter(|line| !line.is_empty())
        .collect();
    let end = lines.len();
    let footer_start = lines.iter().rposition(|line| {
        let normalized_line = line.trim_start().to_ascii_lowercase();
        normalized_line.starts_with("press enter to confirm")
            || normalized_line.starts_with("enter continue")
            || normalized_line.contains("enter to submit answer")
            || normalized_line.contains("enter to submit all")
    })?;
    let footer = lines[footer_start..].join(" ").to_ascii_lowercase();
    if !footer.contains("esc ") || end - footer_start > 3 {
        return None;
    }
    let above = &lines[..footer_start];
    let is_update = footer.trim_start().starts_with("enter continue");
    let is_permission = footer.trim_start().starts_with("press enter to confirm");
    let heading = above.iter().rposition(|line| {
        let text = line.trim();
        if is_update {
            text.starts_with("Update available")
        } else if is_permission {
            text.starts_with("Would you like to ") || text.starts_with("Do you want to ")
        } else {
            QUESTION_HEADER.is_match(text)
        }
    })?;
    let form = &above[heading..];
    let header = form[0].trim();
    let first = form.iter().position(|line| {
        ROW.captures(line)
            .is_some_and(|captures| &captures[2] == "1")
    });
    let input = form
        .iter()
        .position(|line| line.trim().starts_with("› Type your answer"));
    let start = first.or(input)?;
    let context: Vec<_> = form[1..start].iter().map(|line| line.trim()).collect();
    let (question, body) = if is_permission || is_update {
        (header.to_owned(), context)
    } else {
        (context.join(" "), vec![])
    };
    if question.is_empty() {
        return None;
    }
    let mut options = vec![];
    let mut free_text_key = None;
    let navigation = if first.is_some() {
        for line in &form[start..] {
            if let Some(row) = ROW.captures(line) {
                if row[2].parse::<usize>().ok()? != options.len() + 1 {
                    return None;
                }
                options.push(PromptOption {
                    key: row[2].to_owned(),
                    label: row[4].trim().to_owned(),
                    detail: None,
                    checked: None,
                    selected: row.get(1).is_some(),
                });
            } else if line.starts_with("    ") {
                let last = options.last_mut()?;
                last.label.push(' ');
                last.label.push_str(line.trim());
            } else {
                return None;
            }
        }
        if options.iter().filter(|option| option.selected).count() != 1 {
            return None;
        }
        Navigation::Cursor
    } else {
        if is_permission || is_update || start + 1 != form.len() {
            return None;
        }
        free_text_key = Some("text".into());
        options.push(PromptOption {
            key: "text".into(),
            label: form[start].trim().trim_start_matches('›').trim().to_owned(),
            detail: None,
            checked: None,
            selected: false,
        });
        Navigation::Text
    };
    let signature = prompt_signature::codex_menu(header, &question, &body, &options);
    Some(PendingPrompt {
        signature,
        kind: if is_permission {
            PromptKind::Permission
        } else {
            PromptKind::Question
        },
        title: None,
        header: (!is_permission && !is_update).then(|| header.to_owned()),
        question,
        body: body.into_iter().map(str::to_owned).collect(),
        progress: None,
        options,
        multi_select: false,
        free_text_key,
        navigation: Some(navigation),
    })
}
pub(super) fn parse_screen(raw: &str, provider: &str) -> PendingPrompt {
    if provider == "codex" {
        if let Some(menu) = codex_menu(raw) {
            return menu;
        }
    }
    let sections: Vec<Vec<&str>> = raw
        .lines()
        .collect::<Vec<_>>()
        .split(|line| line.trim().starts_with("────────"))
        .map(|section| section.to_vec())
        .collect();
    for lines in sections.iter().rev() {
        if provider == "codex" {
            break;
        }
        let compact = lines
            .iter()
            .any(|line| line.contains("overrides auto mode for this command"));
        let rx = if compact && !lines.iter().any(|line| ROW.is_match(line)) {
            &*LETTER
        } else {
            &*ROW
        };
        let Some(first) = lines.iter().position(|line| rx.is_match(line)) else {
            continue;
        };
        let before: Vec<_> = lines[..first]
            .iter()
            .map(|line| line.trim())
            .filter(|line| !line.is_empty())
            .collect();
        let question = before.last().copied().unwrap_or("Select an option");
        if !(compact || question.contains(['?', '？']) || question.contains("Review your answers"))
        {
            continue;
        }
        let mut options = vec![];
        let mut free_text_key = None;
        let mut multi = false;
        for line in &lines[first..] {
            if let Some(cap) = rx.captures(line) {
                let label = cap[4].trim();
                if label.eq_ignore_ascii_case("chat about this") {
                    continue;
                }
                let key = cap[2].to_lowercase();
                if label
                    .trim_end_matches('.')
                    .eq_ignore_ascii_case("type something")
                {
                    free_text_key = Some(key.clone());
                }
                let checked = cap
                    .get(3)
                    .filter(|marker| !marker.as_str().is_empty())
                    .map(|marker| marker.as_str() != " ");
                multi |= checked.is_some();
                options.push(PromptOption {
                    key,
                    label: label.to_owned(),
                    detail: None,
                    selected: cap.get(1).is_some(),
                    checked,
                });
            }
        }
        let sig = prompt_signature::menu(&before, &options);
        return PendingPrompt {
            signature: sig,
            kind: if compact || question.contains("proceed") {
                PromptKind::Permission
            } else {
                PromptKind::Question
            },
            title: None,
            header: None,
            progress: None,
            question: question.to_owned(),
            body: before[..before.len().saturating_sub(1)]
                .iter()
                .map(|line| (*line).to_owned())
                .collect(),
            options,
            multi_select: multi,
            free_text_key,
            navigation: None,
        };
    }
    let body = raw
        .lines()
        .rev()
        .filter(|line| !line.trim().is_empty())
        .take(8)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect::<Vec<_>>();
    let question = body
        .iter()
        .find(|line| line.contains(['?', '？']))
        .or_else(|| body.first())
        .copied()
        .unwrap_or("Open the agent terminal to continue.");
    let detail: Vec<_> = body
        .iter()
        .copied()
        .filter(|line| *line != question)
        .map(str::to_owned)
        .collect();
    PendingPrompt {
        signature: body.join("\n"),
        kind: PromptKind::Unknown,
        title: None,
        header: None,
        progress: None,
        question: question.to_owned(),
        body: detail,
        options: Vec::new(),
        multi_select: false,
        free_text_key: None,
        navigation: None,
    }
}

fn cursor_position(menu: &PendingPrompt) -> Option<usize> {
    menu.options.iter().position(|option| option.selected)
}

pub(super) fn select_menu_option(
    initial: &PendingPrompt,
    key: &str,
    mut read: impl FnMut() -> Result<PendingPrompt>,
    mut press: impl FnMut(&str) -> Result<()>,
) -> Result<()> {
    move_menu_cursor(initial, key, &mut read, &mut press)?;
    press("enter")
}

pub(super) fn move_menu_cursor(
    initial: &PendingPrompt,
    key: &str,
    mut read: impl FnMut() -> Result<PendingPrompt>,
    mut press: impl FnMut(&str) -> Result<()>,
) -> Result<()> {
    let target = initial
        .options
        .iter()
        .position(|option| option.key == key)
        .ok_or_else(|| anyhow!("invalid_answer: unknown menu option"))?;
    let mut position =
        cursor_position(initial).ok_or_else(|| anyhow!("prompt_changed: no menu cursor"))?;
    while position != target {
        let (direction, next) = if target > position {
            ("down", position + 1)
        } else {
            ("up", position - 1)
        };
        press(direction)?;
        let mut moved = false;
        for _ in 0..10 {
            thread::sleep(Duration::from_millis(60));
            let current = read()?;
            if current.signature != initial.signature {
                bail!("prompt_changed: menu changed");
            }
            if cursor_position(&current) == Some(next) {
                moved = true;
                break;
            }
            if cursor_position(&current) != Some(position) {
                bail!("prompt_changed: menu selection changed");
            }
        }
        if !moved {
            bail!("herdr_error: menu cursor did not move");
        }
        position = next;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const MENU: &str = "Update available · 0.169.0 → 0.172.0\nRelease notes: https://github.com/openai/codex/releases/latest\n› 1. Update now (runs `npm install -g @openai/codex`)\n  2. Skip\n  3. Skip until next version\nenter continue · esc skip";

    #[test]
    fn codex_approval_keeps_command_context_and_wrapped_choices() {
        let screen = "previous chat?\n  Would you like to run the following command?\n\n  Reason: inspect the project\n  $ list files\n› 1. Yes, proceed (y)\n  2. Yes, and don't ask again for commands\n     that start with list (p)\n  3. No, and tell Codex what to do differently (esc)\n\n  Press enter to confirm or esc to cancel";
        let first = parse_screen(screen, "codex");
        assert_eq!(first.kind, PromptKind::Permission);
        assert_eq!(
            first.question,
            "Would you like to run the following command?"
        );
        assert_eq!(first.body, ["Reason: inspect the project", "$ list files"]);
        assert_eq!(
            first.options[1].label,
            "Yes, and don't ask again for commands that start with list (p)"
        );
        let second = parse_screen(
            &screen.replace("› 1.", "  1.").replace("  2.", "› 2."),
            "codex",
        );
        let mut screens = std::iter::once(second);
        let mut keys = Vec::new();
        select_menu_option(
            &first,
            "2",
            || Ok(screens.next().unwrap()),
            |key| {
                keys.push(key.to_owned());
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(keys, ["down", "enter"]);
        let different = parse_screen(&screen.replace("$ list files", "$ list users"), "codex");
        assert_ne!(different.signature, first.signature);
    }

    #[test]
    fn codex_questions_accept_numbered_choices_and_direct_text() {
        let screen = "  Question 1/2 (2 unanswered)\n  Choose a color.\n  › 1. Red\n    2. Blue\n  tab to add notes | enter to submit answer\n  ←/→ to navigate questions | esc to interrupt";
        let choices = parse_screen(screen, "codex");
        assert_eq!(choices.question, "Choose a color.");
        assert_eq!(choices.options[1].label, "Blue");
        assert_eq!(choices.navigation, Some(Navigation::Cursor));
        let text = parse_screen("Question 2/2 (1 unanswered)\nShare details.\n› Type your answer (optional)\nenter to submit all | esc to interrupt", "codex");
        assert_eq!(text.navigation, Some(Navigation::Text));
        assert_eq!(text.free_text_key.as_deref(), Some("text"));
        assert_eq!(
            parse_screen(&screen.replace("› 1.", "  1."), "codex").kind,
            PromptKind::Unknown
        );
    }

    #[test]
    fn update_choices_follow_the_visible_cursor_before_confirming() {
        let first = parse_screen(MENU, "codex");
        assert_eq!(first.options.len(), 3);
        assert_eq!(first.body.len(), 1);
        let second = parse_screen(
            &MENU.replace("› 1.", "  1.").replace("  2.", "› 2."),
            "codex",
        );
        let third = parse_screen(
            &MENU.replace("› 1.", "  1.").replace("  3.", "› 3."),
            "codex",
        );
        let mut screens = [second, third].into_iter();
        let mut keys = vec![];
        select_menu_option(
            &first,
            "3",
            || Ok(screens.next().unwrap()),
            |key| {
                keys.push(key.to_owned());
                Ok(())
            },
        )
        .unwrap();
        assert_eq!(keys, ["down", "down", "enter"]);
    }

    #[test]
    fn changed_update_menu_never_receives_enter() {
        let first = parse_screen(MENU, "codex");
        let mut screens =
            std::iter::once(parse_screen(&MENU.replace("0.172.0", "0.173.0"), "codex"));
        let mut keys = vec![];
        assert!(select_menu_option(
            &first,
            "2",
            || Ok(screens.next().unwrap()),
            |key| {
                keys.push(key.to_owned());
                Ok(())
            }
        )
        .is_err());
        assert_eq!(keys, ["down"]);
    }
}
