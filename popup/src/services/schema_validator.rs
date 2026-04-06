//! JSON Schema-based YAML validation
//!
//! This module provides schema-based validation for YAML files, replacing
//! the previous struct-based approach with a more maintainable system.

use serde_json::Value;
use shared::models::validation::{Diagnostic, Severity, ValidationResult};
use shared::rules::load_rules_for_type;
use shared::schema::{SchemaRegistry, YamlType as SchemaYamlType, detect_type};

/// Schema validator that combines JSON Schema validation with semantic rules
pub struct SchemaValidator {
    registry: SchemaRegistry,
}

impl Default for SchemaValidator {
    fn default() -> Self {
        Self::new()
    }
}

impl SchemaValidator {
    /// Create a new schema validator
    pub fn new() -> Self {
        Self {
            registry: SchemaRegistry::new(),
        }
    }

    /// Create a validator with a specific Kubernetes version
    pub fn with_k8s_version(version: String) -> Self {
        Self {
            registry: SchemaRegistry::with_k8s_version(version),
        }
    }

    /// Validate YAML content against its detected schema
    pub fn validate(&mut self, yaml_content: &str) -> ValidationResult {
        // Stage 1: Parse YAML
        let data: Value = match serde_yaml::from_str(yaml_content) {
            Ok(d) => d,
            Err(e) => {
                return ValidationResult {
                    valid: false,
                    errors: vec![format!("YAML parse error: {}", e)],
                    warnings: vec![],
                    hints: vec![],
                    diagnostics: vec![],
                    yaml_type: None,
                };
            }
        };

        // Stage 2: Detect type
        let schema_yaml_type = detect_type(&data);
        let yaml_type = convert_yaml_type(&schema_yaml_type);

        // Stage 3: Get schema
        let schema = match self.registry.get_schema_sync(schema_yaml_type.to_schema_key()) {
            Ok(s) => s,
            Err(_) => {
                // No schema available - return basic validation
                return ValidationResult {
                    valid: true,
                    errors: vec![],
                    warnings: vec![format!(
                        "No schema available for {} — basic syntax check only",
                        schema_yaml_type.display_name()
                    )],
                    hints: vec![],
                    diagnostics: vec![],
                    yaml_type: Some(yaml_type),
                };
            }
        };

        // Stage 4: Validate against schema
        let diagnostics = validate_against_schema(&data, &schema);

        // Stage 5: Apply semantic rules
        let rule_engine = load_rules_for_type(schema_yaml_type.to_schema_key());
        let semantic_diagnostics = rule_engine.evaluate(&data);

        // Combine results
        let all_diagnostics: Vec<_> = diagnostics
            .into_iter()
            .chain(semantic_diagnostics)
            .collect();

        // Split into errors, warnings, and hints
        let (errors, non_errors): (Vec<_>, Vec<_>) = all_diagnostics
            .iter()
            .partition(|d| d.severity == Severity::Error);
        let (hints, warnings): (Vec<_>, Vec<_>) = non_errors
            .into_iter()
            .partition(|d| matches!(d.severity, Severity::Info | Severity::Hint));

        let valid = errors.is_empty();

        ValidationResult {
            valid,
            errors: errors.iter().map(|d| d.message.clone()).collect(),
            warnings: warnings.iter().map(|d| d.message.clone()).collect(),
            hints: hints.iter().map(|d| d.message.clone()).collect(),
            diagnostics: all_diagnostics,
            yaml_type: Some(yaml_type),
        }
    }

    /// Validate and attempt to repair YAML content
    pub fn validate_and_repair(&mut self, yaml_content: &str) -> RepairResult {
        let validation = self.validate(yaml_content);

        if validation.valid {
            return RepairResult {
                valid: true,
                repaired_yaml: yaml_content.to_string(),
                errors: vec![],
                warnings: validation.warnings,
                hints: validation.hints,
                llm_fields: vec![],
                summary: "YAML is valid".to_string(),
                yaml_type: validation.yaml_type,
                auto_fixes: vec![],
                used_offline_schema: false,
            };
        }

        // Parse the YAML for repair
        let mut data: Value = match serde_yaml::from_str(yaml_content) {
            Ok(d) => d,
            Err(_) => {
                return RepairResult {
                    valid: false,
                    repaired_yaml: yaml_content.to_string(),
                    errors: validation.errors,
                    warnings: validation.warnings,
                    hints: validation.hints,
                    llm_fields: vec![],
                    summary: "Cannot parse YAML for repair".to_string(),
                    yaml_type: validation.yaml_type,
                    auto_fixes: vec![],
                    used_offline_schema: false,
                };
            }
        };

        // Get schema for repair hints
        let schema_yaml_type = detect_type(&data);
        let schema = self
            .registry
            .get_schema_sync(schema_yaml_type.to_schema_key())
            .ok();

        // Apply deterministic fixes
        let fix_log = apply_deterministic_fixes(&mut data, &validation.diagnostics, schema.as_ref());

        // Re-serialize
        let repaired_yaml = match serde_yaml::to_string(&data) {
            Ok(s) => s,
            Err(e) => {
                return RepairResult {
                    valid: false,
                    repaired_yaml: yaml_content.to_string(),
                    errors: vec![format!("Failed to serialize repaired YAML: {}", e)],
                    warnings: fix_log,
                    hints: validation.hints,
                    llm_fields: vec![],
                    summary: "Repair failed during serialization".to_string(),
                    yaml_type: validation.yaml_type,
                    auto_fixes: vec![],
                    used_offline_schema: false,
                };
            }
        };

        // Categorize remaining errors
        let (_deterministic, ambiguous) = categorize_errors(&validation.diagnostics);

        let llm_fields: Vec<String> = ambiguous
            .iter()
            .filter_map(|d| d.path.clone())
            .collect();

        let remaining_errors: Vec<String> = ambiguous
            .iter()
            .map(|d| d.message.clone())
            .collect();

        let valid = remaining_errors.is_empty();

        let summary = if valid {
            format!(
                "YAML repaired successfully ({} fix{})",
                fix_log.len(),
                if fix_log.len() == 1 { "" } else { "es" }
            )
        } else {
            format!(
                "{} fix(es) applied, {} issue(s) remaining (need LLM assistance)",
                fix_log.len(),
                remaining_errors.len()
            )
        };

        RepairResult {
            valid,
            repaired_yaml,
            errors: remaining_errors,
            warnings: fix_log,
            hints: validation.hints,
            llm_fields,
            summary,
            yaml_type: validation.yaml_type,
            auto_fixes: vec![],
            used_offline_schema: false,
        }
    }

    /// Set Kubernetes schema version
    pub fn set_k8s_version(&mut self, version: String) {
        self.registry.set_k8s_version(version);
    }
}

/// Convert schema YamlType to models YamlType
fn convert_yaml_type(schema_type: &SchemaYamlType) -> shared::models::validation::YamlType {
    use shared::models::validation::YamlType;
    match schema_type {
        SchemaYamlType::K8sDeployment => YamlType::K8sDeployment,
        SchemaYamlType::K8sService => YamlType::K8sService,
        SchemaYamlType::K8sConfigMap => YamlType::K8sConfigMap,
        SchemaYamlType::K8sSecret => YamlType::K8sSecret,
        SchemaYamlType::K8sIngress => YamlType::K8sIngress,
        SchemaYamlType::K8sHPA => YamlType::K8sHPA,
        SchemaYamlType::K8sCronJob => YamlType::K8sCronJob,
        SchemaYamlType::K8sJob => YamlType::K8sJob,
        SchemaYamlType::K8sPVC => YamlType::K8sPVC,
        SchemaYamlType::K8sNetworkPolicy => YamlType::K8sNetworkPolicy,
        SchemaYamlType::K8sStatefulSet => YamlType::K8sStatefulSet,
        SchemaYamlType::K8sDaemonSet => YamlType::K8sDaemonSet,
        SchemaYamlType::K8sRole => YamlType::K8sRole,
        SchemaYamlType::K8sClusterRole => YamlType::K8sClusterRole,
        SchemaYamlType::K8sRoleBinding => YamlType::K8sRoleBinding,
        SchemaYamlType::K8sClusterRoleBinding => YamlType::K8sClusterRoleBinding,
        SchemaYamlType::K8sServiceAccount => YamlType::K8sServiceAccount,
        SchemaYamlType::K8sGeneric => YamlType::K8sGeneric,
        SchemaYamlType::GitLabCI => YamlType::GitLabCI,
        SchemaYamlType::GitHubActions => YamlType::GitHubActions,
        SchemaYamlType::DockerCompose => YamlType::DockerCompose,
        SchemaYamlType::Prometheus => YamlType::Prometheus,
        SchemaYamlType::Alertmanager => YamlType::Alertmanager,
        SchemaYamlType::HelmValues => YamlType::HelmValues,
        SchemaYamlType::Ansible => YamlType::Ansible,
        SchemaYamlType::OpenAPI => YamlType::OpenAPI,
        SchemaYamlType::Generic => YamlType::Generic,
    }
}

/// Result of a repair operation
#[derive(Debug, Clone)]
pub struct RepairResult {
    /// Whether the YAML is now valid
    pub valid: bool,
    /// The repaired YAML content
    pub repaired_yaml: String,
    /// Remaining errors that couldn't be fixed
    pub errors: Vec<String>,
    /// Warnings and fix log
    pub warnings: Vec<String>,
    /// Optimization hints (Info/Hint severity)
    pub hints: Vec<String>,
    /// Fields that need LLM assistance
    pub llm_fields: Vec<String>,
    /// Human-readable summary
    pub summary: String,
    /// Detected YAML type
    pub yaml_type: Option<shared::models::validation::YamlType>,
    /// Auto-fixes applied (for UI display)
    pub auto_fixes: Vec<AutoFix>,
    /// Whether bundled schema was used (offline mode)
    pub used_offline_schema: bool,
}

/// An auto-fix that was applied
#[derive(Debug, Clone)]
pub struct AutoFix {
    /// Path to the fixed field
    pub path: String,
    /// Type of fix applied
    pub fix_type: AutoFixType,
    /// Description of the fix
    pub description: String,
}

/// Type of automatic fix
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AutoFixType {
    /// Type coercion (string → int, etc.)
    TypeCoercion,
    /// Removed extra property
    RemovedProperty,
    /// Filled default value
    DefaultValue,
    /// Normalized format
    Normalization,
}

/// Validate data against a JSON Schema
fn validate_against_schema(data: &Value, schema: &Value) -> Vec<Diagnostic> {
    use jsonschema::JSONSchema;

    let compiled = match JSONSchema::compile(schema) {
        Ok(c) => c,
        Err(e) => {
            return vec![Diagnostic {
                severity: Severity::Error,
                message: format!("Failed to compile schema: {}", e),
                path: None,
            }];
        }
    };

    let result = compiled.validate(data);

    match result {
        Ok(_) => vec![],
        Err(errors) => errors
            .map(|e| Diagnostic {
                severity: Severity::Error,
                message: e.to_string(),
                path: Some(e.instance_path.to_string()),
            })
            .collect(),
    }
}

/// Categorize errors into deterministic (can auto-fix) and ambiguous (need help)
fn categorize_errors(diagnostics: &[Diagnostic]) -> (Vec<Diagnostic>, Vec<Diagnostic>) {
    diagnostics.iter().cloned().partition(|d| {
        // Deterministic errors can be auto-fixed
        is_deterministic_error(&d.message)
    })
}

/// Check if an error can be auto-fixed
fn is_deterministic_error(message: &str) -> bool {
    // Type errors can often be coerced
    if message.contains("expected type") || message.contains("type mismatch") {
        return true;
    }

    // Additional properties can be removed
    if message.contains("Additional properties") || message.contains("additionalProperties") {
        return true;
    }

    // These need user input
    if message.contains("required") || message.contains("Required") {
        return false;
    }

    if message.contains("enum") || message.contains("oneOf") || message.contains("anyOf") {
        return false;
    }

    // Default: ambiguous
    false
}

/// Apply deterministic fixes to data
fn apply_deterministic_fixes(
    data: &mut Value,
    diagnostics: &[Diagnostic],
    schema: Option<&Value>,
) -> Vec<String> {
    let mut fix_log = Vec::new();

    for diagnostic in diagnostics {
        if !is_deterministic_error(&diagnostic.message) {
            continue;
        }

        let path = match &diagnostic.path {
            Some(p) if !p.is_empty() => p,
            _ => continue,
        };

        // Try to fix type mismatches
        if diagnostic.message.contains("expected type")
            && let Some(expected_type) = extract_expected_type(&diagnostic.message)
            && apply_type_coercion(data, path, &expected_type)
        {
            fix_log.push(format!("Coerced type at '{}'", path));
        }

        // Remove additional properties
        if diagnostic.message.contains("Additional properties")
            && let Some(extra_key) = extract_extra_property(&diagnostic.message)
            && remove_property(data, path, &extra_key)
        {
            fix_log.push(format!("Removed extra property '{}' at '{}'", extra_key, path));
        }
    }

    // Fill defaults from schema
    if let Some(schema) = schema
        && let Some(obj) = data.as_object_mut()
    {
        fill_defaults(obj, schema);
    }

    fix_log
}

/// Extract expected type from error message
fn extract_expected_type(message: &str) -> Option<String> {
    // Parse messages like "expected type 'integer', got 'string'"
    if let Some(start) = message.find("expected type '") {
        let rest = &message[start + 15..];
        if let Some(end) = rest.find('\'') {
            return Some(rest[..end].to_string());
        }
    }
    // Also handle "expected integer"
    for type_name in ["integer", "string", "boolean", "number", "array", "object"] {
        if message.contains(&format!("expected {}", type_name)) {
            return Some(type_name.to_string());
        }
    }
    None
}

/// Extract extra property name from error message
fn extract_extra_property(message: &str) -> Option<String> {
    // Parse messages like "Additional properties 'foo' are not allowed"
    if let Some(start) = message.find("Additional properties '") {
        let rest = &message[start + 23..];
        if let Some(end) = rest.find('\'') {
            return Some(rest[..end].to_string());
        }
    }
    None
}

/// Apply type coercion at a path
fn apply_type_coercion(data: &mut Value, path: &str, target_type: &str) -> bool {
    let value = match navigate_to_mut(data, path) {
        Some(v) => v,
        None => return false,
    };

    let coerced = coerce_value(value, target_type);
    if coerced != *value {
        *value = coerced;
        return true;
    }
    false
}

/// Coerce a value to a target type
fn coerce_value(value: &Value, target_type: &str) -> Value {
    match target_type {
        "integer" => {
            if let Some(s) = value.as_str()
                && let Ok(n) = s.parse::<i64>()
            {
                return Value::Number(n.into());
            }
            if let Some(f) = value.as_f64() {
                return Value::Number((f as i64).into());
            }
        }
        "number" => {
            if let Some(s) = value.as_str()
                && let Ok(f) = s.parse::<f64>()
                && let Some(n) = serde_json::Number::from_f64(f)
            {
                return Value::Number(n);
            }
        }
        "string" => match value {
            Value::Number(n) => return Value::String(n.to_string()),
            Value::Bool(b) => return Value::String(b.to_string()),
            _ => {}
        },
        "boolean" => {
            if let Some(s) = value.as_str() {
                let lower = s.to_lowercase();
                return Value::Bool(matches!(
                    lower.as_str(),
                    "true" | "yes" | "1" | "on"
                ));
            }
            if let Some(n) = value.as_i64() {
                return Value::Bool(n != 0);
            }
        }
        _ => {}
    }
    value.clone()
}

/// Navigate to a mutable value at a JSON path
fn navigate_to_mut<'a>(data: &'a mut Value, path: &str) -> Option<&'a mut Value> {
    let mut current = data;
    for segment in path.split('/').filter(|s| !s.is_empty()) {
        current = if let Ok(idx) = segment.parse::<usize>() {
            current.get_mut(idx)?
        } else {
            current.get_mut(segment)?
        };
    }
    Some(current)
}

/// Remove a property at a path
fn remove_property(data: &mut Value, path: &str, property: &str) -> bool {
    let parent = match navigate_to_mut(data, path) {
        Some(v) => v,
        None => return false,
    };

    if let Some(obj) = parent.as_object_mut() {
        obj.remove(property).is_some()
    } else {
        false
    }
}

/// Fill defaults from schema
fn fill_defaults(obj: &mut serde_json::Map<String, Value>, schema: &Value) {
    let properties = match schema.get("properties").and_then(|p| p.as_object()) {
        Some(p) => p,
        None => return,
    };

    for (prop, subschema) in properties {
        if !obj.contains_key(prop) {
            if let Some(default_val) = subschema.get("default") {
                obj.insert(prop.clone(), default_val.clone());
            }
        } else if let Some(nested_obj) = obj.get_mut(prop).and_then(|v| v.as_object_mut())
            && subschema.get("properties").is_some()
        {
            fill_defaults(nested_obj, subschema);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_validate_valid_yaml() {
        let yaml = r#"
apiVersion: apps/v1
kind: Deployment
metadata:
  name: test
spec:
  replicas: 3
  selector:
    matchLabels:
      app: test
  template:
    metadata:
      labels:
        app: test
    spec:
      containers:
        - name: app
          image: nginx:1.25
"#;
        let mut validator = SchemaValidator::new();
        let result = validator.validate(yaml);
        assert!(result.valid);
    }

    #[test]
    fn test_detect_type_k8s() {
        let yaml = r#"
apiVersion: v1
kind: Service
metadata:
  name: test
"#;
        let data: Value = serde_yaml::from_str(yaml).unwrap();
        let yaml_type = detect_type(&data);
        assert_eq!(yaml_type, SchemaYamlType::K8sService);
    }

    #[test]
    fn test_coerce_value() {
        assert_eq!(
            coerce_value(&Value::String("42".to_string()), "integer"),
            Value::Number(42.into())
        );
        assert_eq!(
            coerce_value(&Value::String("true".to_string()), "boolean"),
            Value::Bool(true)
        );
        assert_eq!(
            coerce_value(&Value::Number(123.into()), "string"),
            Value::String("123".to_string())
        );
    }

    #[test]
    fn test_extract_expected_type() {
        let msg = "expected type 'integer', got 'string'";
        assert_eq!(extract_expected_type(msg), Some("integer".to_string()));
    }
}
