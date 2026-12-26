//! Outbound HTTP for the proxy and the AWS SDK, with the limits the Lanius
//! plugin host applied: redirects are not followed, an exchange takes at most
//! 100 seconds, and response bodies are capped at 16 MiB. HTTP error statuses
//! are returned as responses; `Err` carries transport failures.

use std::{sync::LazyLock, time::Duration};

use ureq::{Agent, http};

const TIMEOUT: Duration = Duration::from_secs(100);
const MAX_BODY: u64 = 16 * 1024 * 1024;

/// A complete HTTP response.
#[derive(Debug, Clone, PartialEq)]
pub struct Response {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

static AGENT: LazyLock<Agent> = LazyLock::new(|| {
    Agent::config_builder()
        .http_status_as_error(false)
        .max_redirects(0)
        .timeout_global(Some(TIMEOUT))
        .build()
        .into()
});

/// Sends one request and reads the whole response.
pub fn send(
    method: &str,
    url: &str,
    headers: &[(String, String)],
    body: &[u8],
) -> Result<Response, String> {
    let mut builder = http::Request::builder().method(method).uri(url);
    for (k, v) in headers {
        builder = builder.header(k, v);
    }
    let result = if body.is_empty() {
        let request = builder.body(()).map_err(|e| e.to_string())?;
        AGENT.run(request)
    } else {
        let request = builder.body(body.to_vec()).map_err(|e| e.to_string())?;
        AGENT.run(request)
    };
    let mut resp = result.map_err(|e| format!("{method} {url}: {e}"))?;
    let status = resp.status().as_u16();
    let headers = resp
        .headers()
        .iter()
        .map(|(k, v)| {
            (
                k.as_str().to_owned(),
                String::from_utf8_lossy(v.as_bytes()).into_owned(),
            )
        })
        .collect();
    let body = resp
        .body_mut()
        .with_config()
        .limit(MAX_BODY)
        .read_to_vec()
        .map_err(|e| format!("{method} {url}: reading the response: {e}"))?;
    Ok(Response {
        status,
        headers,
        body,
    })
}
