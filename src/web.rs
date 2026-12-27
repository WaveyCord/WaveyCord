//! Requests to services that are not Discord's. None of Discord's own credentials or
//! headers go with them.
use std::{sync::LazyLock, time::Duration};

pub struct Answer {
    pub status: u16,
    pub body: String,
}

impl Answer {
    pub fn json(&self) -> Option<serde_json::Value> {
        serde_json::from_str(&self.body).ok()
    }
}

/// Only HTTPS, and never on to somewhere else, where a key would go along.
static AGENT: LazyLock<ureq::Agent> = LazyLock::new(|| {
    ureq::Agent::config_builder()
        .https_only(true)
        .http_status_as_error(false)
        .max_redirects(0)
        .max_redirects_will_error(true)
        .timeout_global(Some(Duration::from_secs(30)))
        .build()
        .into()
});

pub fn get(url: &str, query: &[(&str, &str)]) -> Result<Answer, String> {
    let request = AGENT.get(url).query_pairs(query.iter().copied());
    answer(request.call())
}

pub fn post(
    url: &str,
    headers: &[(&str, &str)],
    body: &serde_json::Value,
) -> Result<Answer, String> {
    let mut request = AGENT.post(url).header("content-type", "application/json");
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    answer(request.send(body.to_string()))
}

/// A request of any of the usual kinds, with `body` as JSON where it has one.
pub fn send(
    method: &str,
    url: &str,
    headers: &[(&str, &str)],
    body: Option<&serde_json::Value>,
) -> Result<Answer, String> {
    fn with<Kind>(
        mut request: ureq::RequestBuilder<Kind>,
        headers: &[(&str, &str)],
    ) -> ureq::RequestBuilder<Kind> {
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        request
    }
    let bare = match method {
        "GET" => Ok(AGENT.get(url)),
        "DELETE" => Ok(AGENT.delete(url)),
        "POST" => Err(AGENT.post(url)),
        "PUT" => Err(AGENT.put(url)),
        "PATCH" => Err(AGENT.patch(url)),
        _ => return Err(format!("{method} is no kind of request that is sent here")),
    };
    let json = |request: ureq::RequestBuilder<ureq::typestate::WithBody>,
                body: &serde_json::Value| {
        let request = request.header("content-type", "application/json");
        request.send(body.to_string())
    };
    answer(match (bare, body) {
        (Ok(request), None) => with(request, headers).call(),
        // Some services take a body with a request that usually has none.
        (Ok(request), Some(body)) => json(with(request, headers).force_send_body(), body),
        (Err(request), None) => with(request, headers).send_empty(),
        (Err(request), Some(body)) => json(with(request, headers), body),
    })
}

fn answer(result: Result<ureq::http::Response<ureq::Body>, ureq::Error>) -> Result<Answer, String> {
    let mut response = result.map_err(|error| error.to_string())?;
    Ok(Answer {
        status: response.status().as_u16(),
        body: response
            .body_mut()
            .read_to_string()
            .map_err(|error| error.to_string())?,
    })
}
