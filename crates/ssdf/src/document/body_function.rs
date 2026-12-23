//! Persist authored identities and expressions, never their computed values.
use super::*;
use unicode_normalization::UnicodeNormalization;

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
#[serde(rename_all = "snake_case", try_from = "String")]
pub(super) enum OutputKind {
  Number,
  Text,
  Inline,
  Blocks,
}

// The wire field and result() both require a literal type name.
// Serde's default enum decoder would also accept {"number": null}.
impl TryFrom<String> for OutputKind {
  type Error = &'static str;

  fn try_from(name: String) -> Result<Self, Self::Error> {
    match name.as_str() {
      "number" => Ok(Self::Number),
      "text" => Ok(Self::Text),
      "inline" => Ok(Self::Inline),
      "blocks" => Ok(Self::Blocks),
      _ => Err("出力の型が不正です"),
    }
  }
}

fn validate_name(name: &str) -> Result<()> {
  ensure!(
    nonblank_line(name) && name.chars().count() <= 128,
    "invalid function name"
  );
  Ok(())
}

impl FunctionRegion {
  pub(super) fn validate(
    &self,
    inline: bool,
    schema: u8,
  ) -> Result<()> {
    ensure!(
      (1..=if inline { 1 } else { 32 })
        .contains(&self.outputs.len()),
      "invalid function output count"
    );
    if let Some(name) = &self.name {
      validate_name(name)?;
    }
    let mut names = HashSet::new();
    for output in &self.outputs {
      if let Some(name) = &output.name {
        validate_name(name)?;
        ensure!(
          names.insert(name.trim().nfc().collect::<String>()),
          "duplicate function output name"
        );
      } else {
        ensure!(
          self.outputs.len() == 1,
          "multiple function outputs require names"
        );
      }
      ensure!(
        !inline || output.kind != OutputKind::Blocks,
        "inline function cannot return blocks"
      );
      output.formula.validate_output(
        inline,
        output.kind,
        schema,
      )?;
    }
    Ok(())
  }
}

impl WalkKeys for FunctionOutput {
  fn walk_keys(
    &mut self,
    walk: &mut KeyWalk<'_>,
  ) -> Result<()> {
    walk.formula_input(self.key, &mut self.formula)?;
    (walk.operation)(&mut self.key, false, &walk.position)
  }
}
