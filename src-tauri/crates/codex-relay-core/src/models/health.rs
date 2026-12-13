use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum HealthLevel {
    Normal,
    Warning,
    Error,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum HealthCheckActionKind {
    OpenGlobalConfig,
    OpenBackups,
    OpenSettings,
    OpenConfigDirectory,
    AcknowledgeExternalModification,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthCheckAction {
    pub kind: HealthCheckActionKind,
    pub label: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthCheck {
    pub id: String,
    pub label: String,
    pub level: HealthLevel,
    pub message: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub details: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suggestion: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub actions: Vec<HealthCheckAction>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthReport {
    pub level: HealthLevel,
    pub checks: Vec<HealthCheck>,
    pub config_directory: String,
    pub current_provider: Option<String>,
    pub generated_at: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn health_level_serializes_for_frontend() {
        assert_eq!(
            serde_json::to_string(&HealthLevel::Warning).unwrap(),
            "\"warning\""
        );
    }

    #[test]
    fn health_check_serializes_details_suggestion_and_actions_with_backward_compat() {
        let legacy: HealthCheck = serde_json::from_str(
            r#"{"id":"config-file","label":"config.toml","level":"normal","message":"文件存在。"}"#,
        )
        .unwrap();
        assert!(legacy.details.is_empty());
        assert_eq!(legacy.suggestion, None);
        assert!(legacy.actions.is_empty());

        let legacy_json = serde_json::to_string(&legacy).unwrap();
        assert!(!legacy_json.contains("\"details\""));
        assert!(!legacy_json.contains("\"suggestion\""));
        assert!(!legacy_json.contains("\"actions\""));

        let detailed = HealthCheck {
            id: "external-modification".into(),
            label: "外部修改".into(),
            level: HealthLevel::Warning,
            message: "配置文件发生了变化。".into(),
            details: vec!["config.toml：内容已变更".into()],
            suggestion: Some("核对后可更新基线。".into()),
            actions: vec![HealthCheckAction {
                kind: HealthCheckActionKind::AcknowledgeExternalModification,
                label: "确认并更新基线".into(),
            }],
        };
        let detailed_json = serde_json::to_string(&detailed).unwrap();
        assert!(detailed_json.contains("\"acknowledge-external-modification\""));
        assert!(detailed_json.contains("config.toml：内容已变更"));
        assert!(detailed_json.contains("核对后可更新基线。"));
    }
}
