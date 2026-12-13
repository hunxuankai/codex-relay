use crate::error::AppError;
use serde::{Deserialize, Serialize};
use toml_edit::{DocumentMut, Item, Table, TableLike, value};
use url::Url;

const MAX_PROVIDER_ID_LEN: usize = 64;
const MAX_PROVIDER_NAME_LEN: usize = 100;
const MAX_BASE_URL_LEN: usize = 2048;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderConfig {
    pub id: String,
    pub name: Option<String>,
    pub base_url: Option<String>,
    pub wire_api: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderInput {
    pub id: String,
    pub name: String,
    pub base_url: String,
    pub wire_api: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ValidatedProviderInput {
    pub id: String,
    pub name: String,
    pub base_url: String,
    pub wire_api: String,
}

pub fn parse_document(source: &str) -> Result<DocumentMut, AppError> {
    source.parse::<DocumentMut>().map_err(|error| {
        AppError::new(
            "INVALID_CONFIG_TOML",
            "无法解析 config.toml。软件没有修改该文件，请查看自检详情或从备份恢复。",
            error.to_string(),
        )
    })
}

pub fn parse_document_error_line(source: &str) -> Option<usize> {
    let error = source.parse::<DocumentMut>().err()?;
    let offset = error.span()?.start.min(source.len());
    let prefix = source.as_bytes().get(..offset)?;
    Some(prefix.iter().filter(|&&byte| byte == b'\n').count() + 1)
}

pub fn current_provider_id(document: &DocumentMut) -> Option<String> {
    document
        .get("model_provider")
        .and_then(Item::as_str)
        .map(str::to_owned)
}

pub fn list_provider_configs(document: &DocumentMut) -> Result<Vec<ProviderConfig>, AppError> {
    let Some(item) = document.get("model_providers") else {
        return Ok(Vec::new());
    };
    let table = item.as_table_like().ok_or_else(|| {
        AppError::new(
            "INVALID_MODEL_PROVIDERS",
            "config.toml 中的 model_providers 格式无效。",
            "model_providers is not a TOML table",
        )
    })?;

    Ok(table
        .iter()
        .filter_map(|(id, item)| {
            let provider = item.as_table_like()?;
            Some(ProviderConfig {
                id: id.to_string(),
                name: string_field(provider, "name"),
                base_url: string_field(provider, "base_url"),
                wire_api: string_field(provider, "wire_api"),
            })
        })
        .collect())
}

pub fn validate_provider_id(id: &str) -> Result<String, AppError> {
    let normalized = id.trim().to_ascii_lowercase();
    let valid = !normalized.is_empty()
        && normalized.len() <= MAX_PROVIDER_ID_LEN
        && normalized
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-');

    if !valid {
        return Err(AppError::new(
            "INVALID_PROVIDER_ID",
            "Provider ID 只能包含英文字母、数字、下划线和连字符。",
            format!("invalid provider id: {normalized:?}"),
        ));
    }

    Ok(normalized)
}

pub fn validate_provider_input(input: &ProviderInput) -> Result<ValidatedProviderInput, AppError> {
    let id = validate_provider_id(&input.id)?;
    let name = input.name.trim();
    if name.is_empty() || name.chars().count() > MAX_PROVIDER_NAME_LEN {
        return Err(AppError::new(
            "INVALID_PROVIDER_NAME",
            "Provider 名称不能为空且长度不能超过 100 个字符。",
            "provider name is empty or too long",
        ));
    }

    let base_url = normalize_base_url(&input.base_url)?;

    let wire_api = input.wire_api.trim();
    if wire_api != "responses" {
        return Err(AppError::new(
            "INVALID_WIRE_API",
            "Wire API 当前只支持 responses。",
            format!("unsupported wire_api: {wire_api:?}"),
        ));
    }

    Ok(ValidatedProviderInput {
        id,
        name: name.to_owned(),
        base_url,
        wire_api: wire_api.to_owned(),
    })
}

pub fn normalize_base_url(base_url: &str) -> Result<String, AppError> {
    let raw_base_url = base_url.trim();
    if raw_base_url.is_empty() || raw_base_url.len() > MAX_BASE_URL_LEN {
        return Err(invalid_base_url("base URL is empty or too long"));
    }
    let parsed_url = Url::parse(raw_base_url)
        .map_err(|error| invalid_base_url(&format!("URL parse failed: {error}")))?;
    if !matches!(parsed_url.scheme(), "http" | "https") || parsed_url.host_str().is_none() {
        return Err(invalid_base_url("base URL is not HTTP(S) or has no host"));
    }
    Ok(parsed_url.to_string())
}

pub fn validate_provider_config(
    provider: &ProviderConfig,
) -> Result<ValidatedProviderInput, AppError> {
    validate_provider_input(&ProviderInput {
        id: provider.id.clone(),
        name: provider.name.clone().unwrap_or_default(),
        base_url: provider.base_url.clone().unwrap_or_default(),
        wire_api: provider.wire_api.clone().unwrap_or_default(),
    })
}

pub fn create_provider(source: &str, input: &ValidatedProviderInput) -> Result<String, AppError> {
    let mut document = parse_document(source)?;
    let providers = model_providers_table_mut(&mut document, true)?;
    if providers.contains_key(&input.id) {
        return Err(AppError::new(
            "PROVIDER_ALREADY_EXISTS",
            "该 Provider ID 已存在。",
            format!("duplicate provider id: {}", input.id),
        ));
    }

    let mut provider = Table::new();
    set_provider_fields(&mut provider, input);
    providers.insert(&input.id, Item::Table(provider));
    Ok(document.to_string())
}

pub fn update_provider(
    source: &str,
    id: &str,
    input: &ValidatedProviderInput,
) -> Result<String, AppError> {
    let id = validate_provider_id(id)?;
    if id != input.id {
        return Err(AppError::new(
            "PROVIDER_ID_IMMUTABLE",
            "Provider ID 创建后不可修改。",
            format!("attempted to change provider id from {id} to {}", input.id),
        ));
    }

    let mut document = parse_document(source)?;
    let provider = provider_table_mut(&mut document, &id)?;
    set_provider_fields(provider, input);
    Ok(document.to_string())
}

pub fn set_provider_base_url(
    source: &str,
    provider_id: &str,
    base_url: &str,
) -> Result<String, AppError> {
    let provider_id = validate_provider_id(provider_id)?;
    let base_url = normalize_base_url(base_url)?;
    let mut document = parse_document(source)?;
    let provider = provider_table_mut(&mut document, &provider_id)?;
    provider.insert("base_url", value(base_url));
    Ok(document.to_string())
}

pub fn delete_provider(source: &str, id: &str) -> Result<String, AppError> {
    let id = validate_provider_id(id)?;
    let mut document = parse_document(source)?;
    if current_provider_id(&document).as_deref() == Some(id.as_str()) {
        return Err(AppError::new(
            "ACTIVE_PROVIDER_DELETE_FORBIDDEN",
            "当前 Provider 不能删除，请先切换到其他 Provider。",
            format!("attempted to delete active provider {id}"),
        ));
    }

    let providers = model_providers_table_mut(&mut document, false)?;
    if providers.remove(&id).is_none() {
        return Err(provider_not_found(&id));
    }
    Ok(document.to_string())
}

pub fn select_provider_with_preference(
    source: &str,
    provider_id: &str,
    model: &str,
    reasoning_effort: &str,
    fast_enabled: bool,
) -> Result<String, AppError> {
    let provider_id = validate_provider_id(provider_id)?;
    let mut document = parse_document(source)?;
    provider_table_mut(&mut document, &provider_id)?;
    set_value_preserving_decor(
        document.as_table_mut(),
        "model_provider",
        value(&provider_id),
    );
    set_value_preserving_decor(document.as_table_mut(), "model", value(model));
    set_value_preserving_decor(
        document.as_table_mut(),
        "model_reasoning_effort",
        value(reasoning_effort),
    );
    set_value_preserving_decor(
        document.as_table_mut(),
        "cli_auth_credentials_store",
        value("file"),
    );
    apply_fast_preference(&mut document, fast_enabled)?;
    Ok(document.to_string())
}

fn apply_fast_preference(document: &mut DocumentMut, fast_enabled: bool) -> Result<(), AppError> {
    if !fast_enabled {
        document.remove("service_tier");
        return Ok(());
    }

    set_value_preserving_decor(document.as_table_mut(), "service_tier", value("fast"));
    if document.get("features").is_none() {
        document.insert("features", Item::Table(Table::new()));
    }
    let features = document
        .get_mut("features")
        .and_then(Item::as_table_like_mut)
        .ok_or_else(|| {
            AppError::new(
                "INVALID_FEATURES_CONFIG",
                "config.toml 中的 features 格式无效。",
                "features is not a TOML table or inline table",
            )
        })?;
    set_value_preserving_decor(features, "fast_mode", value(true));
    Ok(())
}

pub(crate) fn set_value_preserving_decor(
    table: &mut dyn TableLike,
    key: &str,
    mut replacement: Item,
) {
    if let Some((_key, existing)) = table.get_key_value_mut(key) {
        if let (Some(decor), Some(replacement)) = (
            existing.as_value().map(|existing| existing.decor().clone()),
            replacement.as_value_mut(),
        ) {
            *replacement.decor_mut() = decor;
        }
        *existing = replacement;
    } else {
        table.insert(key, replacement);
    }
}

fn model_providers_table_mut(
    document: &mut DocumentMut,
    create_if_missing: bool,
) -> Result<&mut Table, AppError> {
    if document.get("model_providers").is_none() && create_if_missing {
        document.insert("model_providers", Item::Table(Table::new()));
    }

    document
        .get_mut("model_providers")
        .and_then(Item::as_table_mut)
        .ok_or_else(|| {
            AppError::new(
                "INVALID_MODEL_PROVIDERS",
                "config.toml 中的 model_providers 格式无效。",
                "model_providers is missing or is not a standard TOML table",
            )
        })
}

fn provider_table_mut<'a>(
    document: &'a mut DocumentMut,
    id: &str,
) -> Result<&'a mut dyn TableLike, AppError> {
    let providers = model_providers_table_mut(document, false)?;
    providers
        .get_mut(id)
        .and_then(Item::as_table_like_mut)
        .ok_or_else(|| provider_not_found(id))
}

fn set_provider_fields(provider: &mut dyn TableLike, input: &ValidatedProviderInput) {
    provider.insert("name", value(&input.name));
    provider.insert("base_url", value(&input.base_url));
    provider.insert("wire_api", value(&input.wire_api));
}

fn string_field(table: &dyn TableLike, name: &str) -> Option<String> {
    table.get(name).and_then(Item::as_str).map(str::to_owned)
}

fn invalid_base_url(internal_detail: &str) -> AppError {
    AppError::new(
        "INVALID_BASE_URL",
        "Base URL 必须是有效的 HTTP 或 HTTPS 地址。",
        internal_detail,
    )
}

fn provider_not_found(id: &str) -> AppError {
    AppError::new(
        "PROVIDER_NOT_FOUND",
        "指定的 Provider 不存在。",
        format!("provider not found: {id}"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const MULTIPLE: &str = include_str!("../../../../../fixtures/config-multiple-providers.toml");
    const WITH_COMMENTS: &str = include_str!("../../../../../fixtures/config-with-comments.toml");
    const WITH_UNKNOWN: &str =
        include_str!("../../../../../fixtures/config-with-unknown-fields.toml");

    fn valid_input(id: &str) -> ProviderInput {
        ProviderInput {
            id: id.into(),
            name: "  Provider C  ".into(),
            base_url: " https://provider-c.example.com/v1 ".into(),
            wire_api: "responses".into(),
        }
    }

    #[test]
    fn reads_multiple_providers_and_active_provider() {
        let document = parse_document(MULTIPLE).unwrap();
        let providers = list_provider_configs(&document).unwrap();

        assert_eq!(current_provider_id(&document), Some("provider-a".into()));
        assert_eq!(providers.len(), 2);
        assert_eq!(providers[0].id, "provider-a");
        assert_eq!(providers[1].id, "provider-b");
    }

    #[test]
    fn provider_input_is_trimmed_normalized_and_validated() {
        let validated = validate_provider_input(&valid_input(" Provider-C ")).unwrap();

        assert_eq!(validated.id, "provider-c");
        assert_eq!(validated.name, "Provider C");
        assert_eq!(validated.base_url, "https://provider-c.example.com/v1");
        assert_eq!(validated.wire_api, "responses");
    }

    #[test]
    fn rejects_toml_path_injection_id() {
        for id in [
            "provider.a",
            "provider[a]",
            "provider a",
            "provider/a",
            "提供商",
        ] {
            let error = validate_provider_id(id).unwrap_err();
            assert_eq!(error.code(), "INVALID_PROVIDER_ID", "accepted {id}");
        }
    }

    #[test]
    fn rejects_blank_name_invalid_url_and_wire_api() {
        let mut input = valid_input("provider-c");
        input.name = "   ".into();
        assert_eq!(
            validate_provider_input(&input).unwrap_err().code(),
            "INVALID_PROVIDER_NAME"
        );

        input.name = "Provider C".into();
        input.base_url = "ftp://provider-c.example.com".into();
        assert_eq!(
            validate_provider_input(&input).unwrap_err().code(),
            "INVALID_BASE_URL"
        );

        input.base_url = "https://provider-c.example.com/v1".into();
        input.wire_api = "chat_completions".into();
        assert_eq!(
            validate_provider_input(&input).unwrap_err().code(),
            "INVALID_WIRE_API"
        );
    }

    #[test]
    fn create_rejects_duplicate_and_preserves_unrelated_toml() {
        let duplicate = validate_provider_input(&valid_input("provider-a")).unwrap();
        assert_eq!(
            create_provider(WITH_COMMENTS, &duplicate)
                .unwrap_err()
                .code(),
            "PROVIDER_ALREADY_EXISTS"
        );

        let created = validate_provider_input(&valid_input("provider-c")).unwrap();
        let output = create_provider(WITH_COMMENTS, &created).unwrap();

        assert!(output.contains("# This leading comment must survive every edit."));
        assert!(output.contains("custom_header = \"preserve-me\""));
        assert!(output.contains("[features]"));
        assert!(output.contains("[mcp_servers.sample]"));
        assert!(output.contains("[model_providers.provider-c]"));
        assert!(output.contains("name = \"Provider C\""));
    }

    #[test]
    fn update_preserves_unknown_fields_and_other_providers() {
        let mut input = valid_input("provider-a");
        input.name = "Updated Provider A".into();
        input.base_url = "https://updated.example.com/v1".into();
        let validated = validate_provider_input(&input).unwrap();

        let output = update_provider(WITH_UNKNOWN, "provider-a", &validated).unwrap();

        assert!(output.contains("unknown_number = 42"));
        assert!(output.contains("unknown_array = [\"a\", \"b\"]"));
        assert!(output.contains("[sandbox_workspace_write]"));
        assert!(output.contains("[profiles.personal]"));
        assert!(output.contains("name = \"Updated Provider A\""));
    }

    #[test]
    fn delete_rejects_current_and_removes_only_target_provider() {
        assert_eq!(
            delete_provider(MULTIPLE, "provider-a").unwrap_err().code(),
            "ACTIVE_PROVIDER_DELETE_FORBIDDEN"
        );

        let output = delete_provider(MULTIPLE, "provider-b").unwrap();
        assert!(output.contains("[model_providers.provider-a]"));
        assert!(!output.contains("[model_providers.provider-b]"));
        assert!(output.contains("model_provider = \"provider-a\""));
    }

    #[test]
    fn select_provider_updates_only_official_top_level_selection_fields() {
        let output =
            select_provider_with_preference(MULTIPLE, "provider-b", "gpt-5.6-sol", "high", false)
                .unwrap();

        assert!(output.contains("model_provider = \"provider-b\""));
        assert!(output.contains("model = \"gpt-5.6-sol\""));
        assert!(output.contains("model_reasoning_effort = \"high\""));
        assert!(output.contains("cli_auth_credentials_store = \"file\""));
        assert!(output.contains("[model_providers.provider-a]"));
        assert!(output.contains("model = \"test-model-b\""));
    }

    #[test]
    fn selecting_a_fast_provider_writes_top_level_tier_and_enables_feature_gate() {
        let output = select_provider_with_preference(
            WITH_COMMENTS,
            "provider-b",
            "gpt-5.6-sol",
            "high",
            true,
        )
        .unwrap();
        let document = parse_document(&output).unwrap();

        assert_eq!(
            document.get("service_tier").and_then(Item::as_str),
            Some("fast")
        );
        let features = document
            .get("features")
            .and_then(Item::as_table_like)
            .unwrap();
        assert_eq!(
            features.get("fast_mode").and_then(Item::as_bool),
            Some(true)
        );
        assert_eq!(features.get("goals").and_then(Item::as_bool), Some(true));
        assert!(output.contains("# This leading comment must survive every edit."));
        assert!(output.contains("[mcp_servers.sample]"));

        let provider = document["model_providers"]["provider-b"]
            .as_table_like()
            .unwrap();
        assert!(!provider.contains_key("service_tier"));
        assert!(!provider.contains_key("fast_mode"));
    }

    #[test]
    fn selecting_a_non_fast_provider_only_removes_the_top_level_tier() {
        let source = r#"service_tier = "fast"
model_provider = "provider-a"
features = { fast_mode = false, other_feature = true }

[model_providers.provider-a]
name = "Provider A"
base_url = "https://provider-a.example.com/v1"
wire_api = "responses"
"#;
        let before = parse_document(source).unwrap();
        let before_features = before.get("features").unwrap().to_string();

        let output =
            select_provider_with_preference(source, "provider-a", "gpt-5.6-sol", "medium", false)
                .unwrap();
        let after = parse_document(&output).unwrap();

        assert!(after.get("service_tier").is_none());
        assert_eq!(after.get("features").unwrap().to_string(), before_features);
        assert!(!output.contains("service_tier = \"off\""));
        assert!(!output.contains("service_tier = \"standard\""));
    }

    #[test]
    fn fast_projection_supports_missing_standard_and_inline_feature_tables() {
        let missing =
            select_provider_with_preference(MULTIPLE, "provider-a", "gpt-5.6-sol", "medium", true)
                .unwrap();
        let missing_document = parse_document(&missing).unwrap();
        assert_eq!(
            missing_document["features"]["fast_mode"].as_bool(),
            Some(true)
        );

        let inline = r#"model_provider = "provider-a"
features = { other_feature = true, fast_mode = false }

[model_providers.provider-a]
name = "Provider A"
base_url = "https://provider-a.example.com/v1"
wire_api = "responses"
"#;
        let inline_output =
            select_provider_with_preference(inline, "provider-a", "gpt-5.6-sol", "medium", true)
                .unwrap();
        let inline_document = parse_document(&inline_output).unwrap();
        let inline_features = inline_document["features"].as_inline_table().unwrap();
        assert_eq!(
            inline_features
                .get("fast_mode")
                .and_then(toml_edit::Value::as_bool),
            Some(true)
        );
        assert_eq!(
            inline_features
                .get("other_feature")
                .and_then(toml_edit::Value::as_bool),
            Some(true)
        );

        let standard = r#"model_provider = "provider-a"

[model_providers.provider-a]
name = "Provider A"
base_url = "https://provider-a.example.com/v1"
wire_api = "responses"

[features]
other_feature = true
# Keep this Fast comment.
fast_mode = false
"#;
        let standard_output =
            select_provider_with_preference(standard, "provider-a", "gpt-5.6-sol", "medium", true)
                .unwrap();
        assert!(standard_output.contains("# Keep this Fast comment."));
    }

    #[test]
    fn fast_projection_rejects_scalar_features_only_when_enabling_fast() {
        let source = r#"service_tier = "fast"
model_provider = "provider-a"
features = false

[model_providers.provider-a]
name = "Provider A"
base_url = "https://provider-a.example.com/v1"
wire_api = "responses"
"#;

        let error =
            select_provider_with_preference(source, "provider-a", "gpt-5.6-sol", "medium", true)
                .unwrap_err();
        assert_eq!(error.code(), "INVALID_FEATURES_CONFIG");

        let disabled =
            select_provider_with_preference(source, "provider-a", "gpt-5.6-sol", "medium", false)
                .unwrap();
        let document = parse_document(&disabled).unwrap();
        assert!(document.get("service_tier").is_none());
        assert_eq!(
            document.get("features").and_then(Item::as_bool),
            Some(false)
        );
    }

    #[test]
    fn parse_document_error_line_reports_line_number_only_for_invalid_toml() {
        assert_eq!(parse_document_error_line(MULTIPLE), None);

        let broken =
            "model_provider = \"provider-a\"\n\n[model_providers.demo]\nname = \"unterminated\n";
        assert_eq!(parse_document_error_line(broken), Some(4));
    }
}
