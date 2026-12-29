use super::{
  AuthorityAccess, Generations, HopRange, INVALID, Include,
  ReadError, Relation, STALE, Uuid,
};
use base64::{
  Engine, engine::general_purpose::URL_SAFE_NO_PAD,
};
use serde::Serialize;
use sha2::{Digest, Sha256};

// The cursor carries a position in the *filtered* collection. Hashes bind it
// to the credential, effective query and both namespace generations.
pub(super) struct Cursor {
  scope: String,
  generation: String,
}

impl Cursor {
  pub(super) fn new(
    access: &AuthorityAccess,
    key: Uuid,
    relation: Relation,
    include: Include,
    limit: usize,
    range: HopRange,
    generations: &Generations,
  ) -> anyhow::Result<Self> {
    fn digest(
      tuple: &impl Serialize,
    ) -> anyhow::Result<String> {
      Ok(
        URL_SAFE_NO_PAD
          .encode(Sha256::digest(serde_json::to_vec(tuple)?)),
      )
    }
    let direct_scope = digest(&(
      "relations.v1",
      access.owner,
      &access.grant.user.id,
      &access.grant.grant_id,
      &access.grant.target,
      access.grant.read,
      access.grant.write,
      &access.grant.public_base(),
      key,
      relation,
      include,
      limit,
    ))?;
    let scope = if range.max.get() == 1 {
      direct_scope
    } else {
      digest(&("relations.v2", direct_scope, range))?
    };
    Ok(Self {
      scope,
      generation: digest(&(
        &generations.owner,
        &generations.global,
      ))?,
    })
  }

  pub(super) fn offset(
    &self,
    value: Option<&str>,
  ) -> Result<usize, ReadError> {
    let Some(value) = value else {
      return Ok(0);
    };
    let (generation, rest) =
      value.split_once('.').ok_or(INVALID)?;
    let (offset, binding) =
      rest.split_once('.').ok_or(INVALID)?;
    let offset = offset
      .parse::<usize>()
      .ok()
      .filter(|&n| n > 0)
      .ok_or(INVALID)?;
    if generation.len() != self.generation.len()
      || binding != self.binding(generation, offset)
    {
      return Err(INVALID);
    }
    if generation != self.generation {
      return Err(STALE);
    }
    Ok(offset)
  }

  pub(super) fn encode(&self, offset: usize) -> String {
    format!(
      "{}.{offset}.{}",
      self.generation,
      self.binding(&self.generation, offset)
    )
  }

  fn binding(&self, generation: &str, offset: usize) -> String {
    let mut hash = Sha256::new();
    hash.update(self.scope.as_bytes());
    hash.update(generation.as_bytes());
    hash.update((offset as u64).to_be_bytes());
    URL_SAFE_NO_PAD.encode(hash.finalize())
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use sousarc_model::{
    User,
    external::{
      ExternalAccess, Hops, default_max_relation_hops,
    },
  };

  #[test]
  fn direct_query_round_trips_a_v1_cursor() {
    let owner = "01890000-0000-7000-8000-000000000001";
    let key = "01890000-0000-7000-8000-000000000002";
    let access = AuthorityAccess {
      owner: owner.parse().unwrap(),
      grant: ExternalAccess {
        batch_export: false,
        images: false,
        session_name: None,
        user: User {
          key: owner.into(),
          id: "owner".into(),
          display_name: "Owner".into(),
        },
        grant_id: "session".into(),
        target: None,
        read: true,
        write: false,
        public_origin: "https://reader.test".into(),
        public_path: String::new(),
        expires_at: u64::MAX,
        checks: vec![],
      },
    };
    let cursor = Cursor::new(
      &access,
      key.parse().unwrap(),
      Relation::Hierarchy,
      Include::default(),
      25,
      Hops::default()
        .bounds(default_max_relation_hops())
        .unwrap(),
      &Generations {
        owner: Some(vec![1]),
        global: None,
      },
    )
    .unwrap();
    let v1 = "yupM8Jvd9COa-UktRIP9nYvki12OhsFX08AJ_yZZt6Q.25.PyA6hG49kscrDgfQQG7iCw4pcsMbZZIr02rTbaDhf9Y";
    assert_eq!(cursor.offset(Some(v1)).unwrap(), 25);
    assert_eq!(cursor.encode(25), v1);
  }
}
