//! Persist authored identities and expressions, never their computed values.
use super::*;

#[derive(
  Clone, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
#[serde(deny_unknown_fields)]
pub(super) struct FunctionRegion {
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub key: Option<NodeKey>,
  #[serde(
    default,
    deserialize_with = "deserialize_present",
    skip_serializing_if = "Option::is_none"
  )]
  pub name: Option<String>,
  #[serde(deserialize_with = "deserialize_nodes")]
  pub outputs: Vec<FunctionOutput>,
}

#[derive(
  Clone, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
#[serde(deny_unknown_fields)]
pub(super) struct FunctionOutput {
  #[serde(default, skip_serializing_if = "Option::is_none")]
  pub key: Option<NodeKey>,
  #[serde(
    default,
    deserialize_with = "deserialize_present",
    skip_serializing_if = "Option::is_none"
  )]
  pub name: Option<String>,
  pub kind: OutputKind,
  #[serde(deserialize_with = "deserialize_object")]
  pub formula: formula::Formula,
}

#[derive(
  Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub(super) enum OutputKind {
  Number,
  Text,
  Inline,
  Blocks,
}

impl FunctionRegion {
  pub(super) fn validate(&self, inline: bool) -> Result<()> {
    ensure!(
      (1..=if inline { 1 } else { 32 })
        .contains(&self.outputs.len()),
      "invalid function output count"
    );
    for output in &self.outputs {
      ensure!(
        !inline || output.kind != OutputKind::Blocks,
        "inline function cannot return blocks"
      );
      output.formula.validate(14)?;
    }
    Ok(())
  }
}

impl WalkKeys for FunctionOutput {
  fn walk_keys(
    &mut self,
    walk: &mut KeyWalk<'_>,
  ) -> Result<()> {
    (walk.operation)(&mut self.key, false, &walk.position)
  }
}
