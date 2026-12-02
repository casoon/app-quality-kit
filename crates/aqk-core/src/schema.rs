use anyhow::{Result, bail};
use serde_json::Value;

pub const PROJECT_SCHEMA: &str = include_str!("../../../schemas/project.schema.json");
pub const SCENARIO_SCHEMA: &str = include_str!("../../../schemas/scenario.schema.json");
pub const FINDING_SCHEMA: &str = include_str!("../../../schemas/finding.schema.json");
pub const RUN_SCHEMA: &str = include_str!("../../../schemas/run.schema.json");
pub const WORKFLOW_SCHEMA: &str = include_str!("../../../schemas/workflow.schema.json");

#[derive(Debug, Clone, Copy)]
pub enum SchemaKind {
    Project,
    Scenario,
    Finding,
    Run,
    Workflow,
}

impl SchemaKind {
    pub fn raw(&self) -> &'static str {
        match self {
            Self::Project => PROJECT_SCHEMA,
            Self::Scenario => SCENARIO_SCHEMA,
            Self::Finding => FINDING_SCHEMA,
            Self::Run => RUN_SCHEMA,
            Self::Workflow => WORKFLOW_SCHEMA,
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Self::Project => "project",
            Self::Scenario => "scenario",
            Self::Finding => "finding",
            Self::Run => "run",
            Self::Workflow => "workflow",
        }
    }
}

pub fn validate_value(kind: SchemaKind, instance: &Value) -> Result<()> {
    let schema_json: Value = serde_json::from_str(kind.raw())?;
    let mut options = jsonschema::options();
    if matches!(kind, SchemaKind::Run) {
        let finding_json: Value = serde_json::from_str(FINDING_SCHEMA)?;
        options = options.with_resource(
            "https://casoon.de/schemas/aqk/finding.schema.json",
            jsonschema::Resource::from_contents(finding_json)?,
        );
    }
    let validator = options.build(&schema_json)?;
    let errors: Vec<String> = validator
        .iter_errors(instance)
        .map(|e| format!("{} (at {})", e, e.instance_path))
        .collect();
    if !errors.is_empty() {
        bail!(
            "{} schema validation failed:\n  - {}",
            kind.name(),
            errors.join("\n  - ")
        );
    }
    Ok(())
}

pub fn validate_yaml_str(kind: SchemaKind, yaml_str: &str) -> Result<Value> {
    let value: Value = serde_yaml_ng::from_str(yaml_str)?;
    validate_value(kind, &value)?;
    Ok(value)
}

pub fn validate_json_str(kind: SchemaKind, json_str: &str) -> Result<Value> {
    let value: Value = serde_json::from_str(json_str)?;
    validate_value(kind, &value)?;
    Ok(value)
}
