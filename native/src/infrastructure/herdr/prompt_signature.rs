use crate::domain::prompt::PromptOption;

// Open prompts must keep their signature across upgrades. The tuple order and
// the key/label pairs are part of the existing on-disk format.
pub(crate) fn codex_menu(
    header: &str,
    question: &str,
    body: &[&str],
    options: &[PromptOption],
) -> String {
    serde_json::json!(["codex-menu", header, question, body, option_labels(options)]).to_string()
}

pub(crate) fn menu(lines: &[&str], options: &[PromptOption]) -> String {
    serde_json::json!([lines, option_labels(options)]).to_string()
}

fn option_labels(options: &[PromptOption]) -> Vec<(&str, &str)> {
    options
        .iter()
        .map(|option| (option.key.as_str(), option.label.as_str()))
        .collect()
}
