//! Names the provider in requests for GIFs.
use super::settings::provider;
use crate::api::http::{Action, Outgoing};

pub(super) fn outgoing(request: &Outgoing<'_>) -> Action {
    let Some(path) = request
        .path()
        .filter(|path| request.method == "GET" && path.starts_with("/gifs/"))
    else {
        return Action::Pass;
    };
    match provider() {
        Some((provider, _)) => Action::Change {
            path: Some(with_provider(path, provider)),
            body: None,
        },
        None => Action::Pass,
    }
}

/// `path` asking `provider`, whichever it asked before.
pub(super) fn with_provider(path: &str, provider: &str) -> String {
    let (page, query) = path.split_once('?').unwrap_or((path, ""));
    let mut pairs = query
        .split('&')
        .filter(|pair| !pair.is_empty() && !pair.starts_with("provider="))
        .collect::<Vec<_>>();
    let provider = format!("provider={provider}");
    pairs.push(&provider);
    format!("{page}?{}", pairs.join("&"))
}
