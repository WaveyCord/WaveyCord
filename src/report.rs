//! What a version of Discord breaks, for those who are not here to read a table.
use crate::{engine::patch::Fit, needing, plugins::PLUGINS};
use serde_json::{Value, json};

/// Why each plugin that `parts` break is broken, by name.
pub fn broken(parts: &[Fit]) -> Vec<(&'static str, String)> {
    let failed = parts
        .iter()
        .filter_map(|part| Some((part, part.problem.as_ref()?)))
        .collect::<Vec<_>>();
    let written = PLUGINS.iter().filter(|plugin| plugin.start.is_some());
    written
        .filter_map(|plugin| {
            let hers = |part: &Fit| part.shared || needing(part).contains(&plugin.name);
            let reasons = failed
                .iter()
                .filter(|(part, _)| hers(part))
                .map(|(part, problem)| format!("{}: {problem}", part.name))
                .collect::<Vec<_>>();
            (!reasons.is_empty()).then(|| (plugin.name, reasons.join("; ")))
        })
        .collect()
}

pub fn json(parts: &[Fit]) -> Value {
    let broken = broken(parts).into_iter();
    let broken = broken.map(|(plugin, reason)| json!({ "plugin": plugin, "reason": reason }));
    let plugins = PLUGINS.iter().filter(|plugin| plugin.start.is_some());
    json!({
        "plugins": plugins.count(),
        "broken": broken.collect::<Vec<_>>(),
        "parts": parts.iter().map(|part| json!({
            "name": part.name,
            "problem": part.problem,
            "plugins": needing(part),
        })).collect::<Vec<_>>(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(name: &'static str, shared: bool, problem: Option<&str>) -> Fit {
        Fit {
            name,
            shared,
            problem: problem.map(str::to_owned),
        }
    }

    #[test]
    fn only_those_that_need_a_broken_part_are_broken() {
        assert!(broken(&[part("The page of elements", false, None)]).is_empty());
        let one = broken(&[part("The page of elements", false, Some("not found"))]);
        let expected = ("DevTools", "The page of elements: not found".to_owned());
        assert_eq!(one, [expected]);
        let all = json(&[part("The settings page", true, Some("not found"))]);
        assert_eq!(all["broken"].as_array().unwrap().len(), all["plugins"]);
    }
}
