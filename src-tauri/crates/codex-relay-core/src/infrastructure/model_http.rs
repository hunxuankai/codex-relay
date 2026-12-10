use crate::infrastructure::rustls_provider::ensure_ring_crypto_provider;
use crate::models::connection::MAX_CLI_MODEL_OPTIONS;
use reqwest::{Client, Proxy, StatusCode, redirect::Policy};
use serde_json::Value;
use std::time::Duration;
use url::Url;

const MODEL_CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const MODEL_REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_MODEL_RESPONSE_BYTES: usize = 2 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ModelFetchError {
    InvalidEndpoint,
    RequestBuild,
    Network,
    Timeout,
    Auth,
    EndpointMissing,
    RateLimited,
    Redirect,
    Http,
    ResponseTooLarge,
    ResponseInvalid,
    InvalidModelId,
}

pub(crate) async fn fetch_models(
    base_url: &str,
    api_key: &str,
    proxy: Option<&str>,
    validate_model: impl Fn(&str) -> bool,
) -> Result<Vec<String>, ModelFetchError> {
    let endpoint = models_endpoint(base_url)?;
    ensure_ring_crypto_provider().map_err(|_| ModelFetchError::RequestBuild)?;
    let mut builder = Client::builder()
        .redirect(Policy::none())
        .no_proxy()
        .connect_timeout(MODEL_CONNECT_TIMEOUT)
        .timeout(MODEL_REQUEST_TIMEOUT);
    if let Some(proxy) = proxy {
        builder = builder.proxy(Proxy::all(proxy).map_err(|_| ModelFetchError::RequestBuild)?);
    }
    let client = builder.build().map_err(|_| ModelFetchError::RequestBuild)?;
    let mut response = client
        .get(endpoint)
        .bearer_auth(api_key)
        .send()
        .await
        .map_err(map_request_error)?;
    if !response.status().is_success() {
        return Err(map_status(response.status()));
    }
    if response
        .content_length()
        .is_some_and(|length| length > MAX_MODEL_RESPONSE_BYTES as u64)
    {
        return Err(ModelFetchError::ResponseTooLarge);
    }
    let mut bytes = Vec::with_capacity(
        response
            .content_length()
            .map(|length| (length as usize).min(MAX_MODEL_RESPONSE_BYTES))
            .unwrap_or_default(),
    );
    while let Some(chunk) = response.chunk().await.map_err(map_request_error)? {
        if bytes.len().saturating_add(chunk.len()) > MAX_MODEL_RESPONSE_BYTES {
            return Err(ModelFetchError::ResponseTooLarge);
        }
        bytes.extend_from_slice(&chunk);
    }
    let document: Value =
        serde_json::from_slice(&bytes).map_err(|_| ModelFetchError::ResponseInvalid)?;
    let data = document
        .get("data")
        .and_then(Value::as_array)
        .filter(|data| data.len() <= MAX_CLI_MODEL_OPTIONS)
        .ok_or(ModelFetchError::ResponseInvalid)?;
    let mut models = Vec::with_capacity(data.len());
    for item in data {
        let model = item
            .get("id")
            .and_then(Value::as_str)
            .ok_or(ModelFetchError::ResponseInvalid)?;
        if !validate_model(model) || model.contains(api_key) {
            return Err(ModelFetchError::InvalidModelId);
        }
        models.push(model.to_owned());
    }
    models.sort();
    models.dedup();
    Ok(models)
}

fn models_endpoint(base_url: &str) -> Result<Url, ModelFetchError> {
    let mut endpoint = Url::parse(base_url).map_err(|_| ModelFetchError::InvalidEndpoint)?;
    if !matches!(endpoint.scheme(), "http" | "https")
        || endpoint.host_str().is_none()
        || !endpoint.username().is_empty()
        || endpoint.password().is_some()
        || endpoint.query().is_some()
        || endpoint.fragment().is_some()
    {
        return Err(ModelFetchError::InvalidEndpoint);
    }
    let path = endpoint.path().trim_end_matches('/');
    let path = if path.ends_with("/models") {
        path.to_owned()
    } else if path.is_empty() {
        "/models".to_owned()
    } else {
        format!("{path}/models")
    };
    endpoint.set_path(&path);
    Ok(endpoint)
}

fn map_request_error(error: reqwest::Error) -> ModelFetchError {
    if error.is_timeout() {
        ModelFetchError::Timeout
    } else if error.is_builder() {
        ModelFetchError::RequestBuild
    } else {
        ModelFetchError::Network
    }
}

fn map_status(status: StatusCode) -> ModelFetchError {
    match status.as_u16() {
        401 | 403 => ModelFetchError::Auth,
        404 => ModelFetchError::EndpointMissing,
        429 => ModelFetchError::RateLimited,
        300..=399 => ModelFetchError::Redirect,
        _ => ModelFetchError::Http,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::thread::{self, JoinHandle};

    fn safe_model_id(model: &str) -> bool {
        !model.is_empty()
            && model.len() <= 240
            && !model.starts_with('-')
            && model.bytes().all(|byte| {
                byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'/' | b':')
            })
    }

    fn serve_once(response: String) -> (String, JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let worker = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut request = Vec::new();
            let mut buffer = [0; 1024];
            loop {
                let count = stream.read(&mut buffer).unwrap();
                assert!(
                    count > 0,
                    "mock client closed before sending request headers"
                );
                request.extend_from_slice(&buffer[..count]);
                if request.windows(4).any(|window| window == b"\r\n\r\n") {
                    break;
                }
            }
            stream.write_all(response.as_bytes()).unwrap();
            String::from_utf8_lossy(&request).into_owned()
        });
        (format!("http://{address}/gateway/v1"), worker)
    }

    #[tokio::test]
    async fn fetches_models_from_selected_base_url_with_bearer_and_deduplicates_ids() {
        let body = r#"{"data":[{"id":"model-b"},{"id":"model-a"},{"id":"model-a"}]}"#;
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        );
        let (base_url, server) = serve_once(response);

        let models = fetch_models(
            &base_url,
            "test-key-model-list-not-real",
            None,
            safe_model_id,
        )
        .await
        .unwrap();

        assert_eq!(models, ["model-a", "model-b"]);
        let request = server.join().unwrap();
        assert!(request.starts_with("GET /gateway/v1/models HTTP/1.1"));
        assert!(
            request
                .to_ascii_lowercase()
                .contains("authorization: bearer test-key-model-list-not-real")
        );
    }

    #[tokio::test]
    async fn rejects_unsafe_model_ids_and_redirects_without_leaking_the_key() {
        let body = r#"{"data":[{"id":"$(whoami)"}]}"#;
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        );
        let (base_url, server) = serve_once(response);
        let error = fetch_models(
            &base_url,
            "test-key-model-list-not-real",
            None,
            safe_model_id,
        )
        .await
        .unwrap_err();
        assert_eq!(error, ModelFetchError::InvalidModelId);
        assert!(!format!("{error:?}").contains("test-key"));
        server.join().unwrap();

        let (base_url, server) = serve_once(format!(
            "HTTP/1.1 302 Found\r\nLocation: {}/redirected\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
            base_url
        ));
        let error = fetch_models(
            &base_url,
            "test-key-model-list-not-real",
            None,
            safe_model_id,
        )
        .await
        .unwrap_err();
        assert_eq!(error, ModelFetchError::Redirect);
        assert!(!format!("{error:?}").contains("test-key"));
        server.join().unwrap();
    }

    #[tokio::test]
    async fn maps_auth_missing_rate_limit_and_invalid_responses_without_reflecting_server_text() {
        for (status, expected) in [
            (401, ModelFetchError::Auth),
            (403, ModelFetchError::Auth),
            (404, ModelFetchError::EndpointMissing),
            (429, ModelFetchError::RateLimited),
            (503, ModelFetchError::Http),
        ] {
            let body = "test-key-model-list-not-real echoed";
            let response = format!(
                "HTTP/1.1 {status} Error\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let (base_url, server) = serve_once(response);
            let error = fetch_models(
                &base_url,
                "test-key-model-list-not-real",
                None,
                safe_model_id,
            )
            .await
            .unwrap_err();
            assert_eq!(error, expected);
            assert!(!format!("{error:?}").contains("test-key"));
            server.join().unwrap();
        }

        let (base_url, server) = serve_once(
            "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}".into(),
        );
        assert_eq!(
            fetch_models(
                &base_url,
                "test-key-model-list-not-real",
                None,
                safe_model_id
            )
            .await
            .unwrap_err(),
            ModelFetchError::ResponseInvalid
        );
        server.join().unwrap();

        let (base_url, server) = serve_once(
            "HTTP/1.1 200 OK\r\nContent-Length: 2097153\r\nConnection: close\r\n\r\n".into(),
        );
        assert_eq!(
            fetch_models(
                &base_url,
                "test-key-model-list-not-real",
                None,
                safe_model_id
            )
            .await
            .unwrap_err(),
            ModelFetchError::ResponseTooLarge
        );
        server.join().unwrap();
    }

    #[tokio::test]
    async fn rejects_model_lists_over_the_item_limit() {
        let body = format!(
            "{{\"data\":[{}]}}",
            std::iter::repeat_n(r#"{"id":"model-a"}"#, MAX_CLI_MODEL_OPTIONS + 1)
                .collect::<Vec<_>>()
                .join(",")
        );
        assert!(body.len() < MAX_MODEL_RESPONSE_BYTES);
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        );
        let (base_url, server) = serve_once(response);
        assert_eq!(
            fetch_models(
                &base_url,
                "test-key-model-list-not-real",
                None,
                safe_model_id
            )
            .await
            .unwrap_err(),
            ModelFetchError::ResponseInvalid
        );
        server.join().unwrap();
    }

    #[tokio::test]
    async fn refuses_unsupported_url_components_before_network_access() {
        let error = fetch_models(
            "https://vendor.example.test/v1?tenant=secret",
            "test-key-model-list-not-real",
            None,
            safe_model_id,
        )
        .await
        .unwrap_err();
        assert_eq!(error, ModelFetchError::InvalidEndpoint);
    }
}
