//! Trims leading indentation from fenced codeblocks in outgoing messages and edits.
mod settings;
#[cfg(test)]
mod tests;

use crate::{
    api::{
        http::{self, Action, Outgoing},
        send,
    },
    plugins::{CREDIT_HELIUM, Controls, Plugin, outgoing},
};
use regex::{Captures, Regex};
use settings::SETTINGS;
use std::sync::LazyLock;

pub const PLUGIN: Plugin = Plugin {
    name: "Unindent",
    description: "Trims leading indentation from codeblocks",
    credit: CREDIT_HELIUM,
    needs: &[&send::PATCH],
    start: Some(start),
    controls: Some(&Controls {
        enabled: || SETTINGS.get().enabled,
        switch: || SETTINGS.change(|settings| settings.enabled = !settings.enabled),
        ..Controls::BASE
    }),
    ..Plugin::BASE
};

static CODEBLOCK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?s)```.*?```").expect("valid codeblock regex"));

fn start() -> Result<(), String> {
    send::intercept(outgoing_send);
    http::intercept(outgoing_edit);
    Ok(())
}

fn outgoing_send(message: &mut send::Message) {
    if !SETTINGS.get().enabled {
        return;
    }
    let trimmed = unindent_message(&message.content);
    if trimmed != message.content {
        message.content = trimmed;
    }
}

fn outgoing_edit(request: &Outgoing<'_>) -> Action {
    if request.method != "PATCH" || !SETTINGS.get().enabled {
        return Action::Pass;
    }
    let Some(mut body) = outgoing::message(request) else {
        return Action::Pass;
    };
    let Some(text) = body["content"].as_str() else {
        return Action::Pass;
    };
    let trimmed = unindent_message(text);
    if trimmed == text {
        return Action::Pass;
    }
    body["content"] = trimmed.into();
    Action::Change {
        path: None,
        body: Some(body.to_string().into_bytes()),
    }
}

/// Converts tabs to 4 spaces and removes the smallest common leading space
/// count across all lines that contain non-whitespace characters.
pub(super) fn unindent(text: &str) -> String {
    let expanded = text.replace('\t', "    ");
    let min_indent = expanded
        .split('\n')
        .filter_map(|line| {
            let spaces = line.bytes().take_while(|&b| b == b' ').count();
            let rest = &line[spaces..];
            rest.chars()
                .next()
                .is_some_and(|ch| !ch.is_whitespace())
                .then_some(spaces)
        })
        .min()
        .unwrap_or(0);

    if min_indent == 0 {
        return expanded;
    }

    let prefix = " ".repeat(min_indent);
    expanded
        .split('\n')
        .map(|line| line.strip_prefix(&prefix).unwrap_or(line))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Trims leading indentation from multiline fenced codeblocks in `content`.
/// Inline single-line codeblocks are left unchanged.
pub(super) fn unindent_message(content: &str) -> String {
    if !content.contains("```") {
        return content.to_owned();
    }
    CODEBLOCK
        .replace_all(content, |caps: &Captures<'_>| {
            let matched = &caps[0];
            let mut lines: Vec<&str> = matched.split('\n').collect();
            if lines.len() < 2 {
                return matched.to_owned();
            }
            let suffix = if lines.last() == Some(&"```") {
                lines.pop().unwrap_or("")
            } else {
                ""
            };
            let body = lines[1..].join("\n");
            format!("{}\n{}\n{suffix}", lines[0], unindent(&body))
        })
        .into_owned()
}
