use std::time::Duration;
use tokio::sync::watch;
use url::Url;

pub(crate) fn valid_model_id(model: &str) -> bool {
    !model.is_empty()
        && model.len() <= 240
        && !model.starts_with('-')
        && model.bytes().all(|byte| {
            byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'/' | b':')
        })
        && crate::infrastructure::safe_log::redact(model) == model
}

pub(crate) async fn fetch_models(
    base_url: &str,
    key: &str,
    proxy: Option<&str>,
    cancel: &mut watch::Receiver<bool>,
) -> Result<Vec<String>, &'static str> {
    if *cancel.borrow() {
        return Err("已取消");
    }
    let mut endpoint = Url::parse(base_url).map_err(|_| "地址无效")?;
    if !matches!(endpoint.scheme(), "http" | "https")
        || endpoint.host_str().is_none()
        || !endpoint.username().is_empty()
        || endpoint.password().is_some()
        || endpoint.fragment().is_some()
        || endpoint.query().is_some()
    {
        return Err("模型接口地址不受支持");
    }
    let prefix = endpoint.path().trim_end_matches('/');
    let path = if prefix.ends_with("/models") {
        prefix.to_owned()
    } else {
        format!("{prefix}/models")
    };
    endpoint.set_path(&path);
    crate::infrastructure::rustls_provider::ensure_ring_crypto_provider()
        .map_err(|_| "无法初始化安全连接")?;
    let mut builder = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .no_proxy()
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(30));
    if let Some(proxy) = proxy {
        builder = builder.proxy(reqwest::Proxy::all(proxy).map_err(|_| "代理配置无效")?);
    }
    let client = builder.build().map_err(|_| "无法创建模型请求")?;
    let work = async {
        let mut response = client
            .get(endpoint)
            .bearer_auth(key)
            .send()
            .await
            .map_err(|error| {
                if error.is_timeout() {
                    "模型接口超时"
                } else {
                    "模型接口连接失败"
                }
            })?;
        if !response.status().is_success() {
            return Err(match response.status().as_u16() {
                401 | 403 => "Key 无效或没有模型列表权限",
                404 => "模型列表接口不存在",
                429 => "请求过于频繁，请稍后重试",
                300..=399 => "模型接口重定向未跟随",
                _ => "模型接口返回失败状态",
            });
        }
        const LIMIT: usize = 2 * 1024 * 1024;
        if response
            .content_length()
            .is_some_and(|length| length > LIMIT as u64)
        {
            return Err("模型列表响应过大");
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(|_| "无法读取模型列表")? {
            if bytes.len().saturating_add(chunk.len()) > LIMIT {
                return Err("模型列表响应过大");
            }
            bytes.extend_from_slice(&chunk);
        }
        let document: serde_json::Value =
            serde_json::from_slice(&bytes).map_err(|_| "模型列表格式无效")?;
        let data = document
            .get("data")
            .and_then(serde_json::Value::as_array)
            .filter(|data| data.len() <= 10000)
            .ok_or("模型列表结构不受支持")?;
        let mut models = Vec::with_capacity(data.len());
        for entry in data {
            let model = entry
                .get("id")
                .and_then(serde_json::Value::as_str)
                .ok_or("模型 ID 缺失")?;
            if !valid_model_id(model) || model.contains(key) {
                return Err("模型 ID 包含不受支持或敏感内容");
            }
            models.push(model.to_owned());
        }
        models.sort();
        models.dedup();
        Ok(models)
    };
    tokio::pin!(work);
    loop {
        tokio::select! {
            result = &mut work => return result,
            changed = cancel.changed() => { if changed.is_err() || *cancel.borrow() { return Err("已取消"); } }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    #[tokio::test]
    async fn rejects_redirect_oversize_bad_shape_and_shell_model_ids_without_leaking_secrets() {
        let redirect_target = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        redirect_target.set_nonblocking(true).unwrap();
        let target = format!("http://{}/models", redirect_target.local_addr().unwrap());
        let unsafe_body = r#"{"data":[{"id":"x; exit"}]}"#;
        for response in [
            format!("HTTP/1.1 302 Found\r\nLocation: {target}\r\nContent-Length: 0\r\n\r\n"),
            "HTTP/1.1 200 OK\r\nContent-Length: 2097153\r\n\r\n".into(),
            "HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}".into(),
            format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n{unsafe_body}",
                unsafe_body.len()
            ),
        ] {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let url = format!("http://{}/v1", listener.local_addr().unwrap());
            let server = std::thread::spawn(move || {
                let (mut stream, _) = listener.accept().unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .unwrap();
                let mut bytes = [0; 8192];
                assert!(stream.read(&mut bytes).unwrap() > 0);
                stream.write_all(response.as_bytes()).unwrap();
            });
            let (_sender, mut cancel) = watch::channel(false);
            let error = fetch_models(&url, "test-key-http-reject-not-real", None, &mut cancel)
                .await
                .unwrap_err();
            assert!(!error.contains("test-key"));
            server.join().unwrap();
        }
        assert!(redirect_target.accept().is_err());
        for model in [
            "-option",
            "model & exit",
            "model;exit",
            "$(whoami)",
            "`echo`",
            "a\nb",
            "%PATH%",
            "model\"name",
        ] {
            assert!(!valid_model_id(model));
        }
    }
    #[tokio::test]
    async fn lists_models_at_selected_path_with_bearer_key_and_deduplicates_ids() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let endpoint = format!("http://{}/gateway/v1", listener.local_addr().unwrap());
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buffer = [0; 8192];
            let count = stream.read(&mut buffer).unwrap();
            let request = String::from_utf8_lossy(&buffer[..count]);
            assert!(request.starts_with("GET /gateway/v1/models "));
            assert!(request.contains("test-key-model-list-not-real"));
            let body = r#"{"data":[{"id":"model-b"},{"id":"model-a"},{"id":"model-a"}]}"#;
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            )
            .unwrap();
        });
        let (_sender, mut cancel) = tokio::sync::watch::channel(false);
        let models = fetch_models(&endpoint, "test-key-model-list-not-real", None, &mut cancel)
            .await
            .unwrap();
        assert_eq!(models, ["model-a", "model-b"]);
        server.join().unwrap();
    }
}
