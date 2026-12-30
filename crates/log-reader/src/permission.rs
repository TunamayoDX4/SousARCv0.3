//! Recheck a read-only, OS-protected authorization on every refresh.
//! No filename, role, owner or scope comes from a terminal command.
use crate::{Error, Field, Grant, LogFile, Source, files};
use nix::{
  fcntl::openat,
  sys::stat::{Mode, fstat},
};
use serde::Deserialize;
use sousarc_log_schema::{Service, Timestamp};
use std::{
  collections::BTreeSet,
  fs::File,
  io::Read,
  os::fd::OwnedFd,
  os::unix::fs::MetadataExt,
  path::{Path, PathBuf},
  sync::Arc,
};

const MAX_GRANT: u64 = 8192;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Policy {
  version: u8,
  revision: u64,
  expires: Timestamp,
  start: Timestamp,
  end: Timestamp,
  audit: bool,
  inputs: Vec<Input>,
  fields: Columns,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Columns {
  All(String),
  Only(Vec<String>),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
  service: Service,
  files: Vec<String>,
}

impl Policy {
  fn grant(self, root: &Path, owner: u32) -> Option<Grant> {
    if self.version != 1
      || self.revision == 0
      || self.end > self.expires
    {
      return None;
    }
    let mut roles = BTreeSet::new();
    let mut sources = Vec::new();
    for input in self.inputs {
      if !roles.insert(input.service) {
        return None;
      }
      let id = match input.service {
        Service::Authority => 1,
        Service::Content => 2,
      };
      let mut files = Vec::new();
      for name in input.files {
        files.push(
          LogFile::all(input.service)
            .into_iter()
            .find(|file| file.name() == name)?,
        );
      }
      let source = Source::new(id, root, input.service, owner)
        .with_files(files);
      sources.push(source);
    }
    let make = if self.audit {
      Grant::audit
    } else {
      Grant::operational
    };
    let mut grant = make(
      self.revision,
      self.expires,
      self.start..self.end,
      sources,
    );
    match self.fields {
      Columns::All(name) if name == "all" => {}
      Columns::All(_) => return None,
      Columns::Only(names) => {
        let mut fields = BTreeSet::new();
        for name in names {
          let field =
            Field::ALL.iter().find(|f| f.name() == name)?;
          if !fields.insert(*field) {
            return None;
          }
        }
        grant = grant.with_fields(fields);
      }
    }
    grant.validate().ok()?;
    Some(grant)
  }
}

// An atomic replacement, permission change or a move to a different
// root must invalidate the session, even with an identical revision.
#[derive(PartialEq, Eq, serde::Serialize)]
struct Stamp {
  directory: (u64, u64),
  rights: (u32, u32),
  owner: u32,
  inode: (u64, u64),
  changed: (i64, i64),
  length: u64,
}

fn permission(root: &Path) -> Option<(File, Stamp)> {
  let dir = files::root(root).ok()?;
  let stat = fstat(&dir).ok()?;
  if !matches!(stat.st_mode & 0o7777, 0o700 | 0o750) {
    return None;
  }
  let file = File::from(
    openat(&dir, "grant.json", files::FLAGS, Mode::empty())
      .ok()?,
  );
  let meta = file.metadata().ok()?;
  if !meta.is_file()
    || meta.nlink() != 1
    || meta.uid() != stat.st_uid
    || !matches!(meta.mode() & 0o7777, 0o400 | 0o440)
    || !(1..=MAX_GRANT).contains(&meta.len())
  {
    return None;
  }
  let stamp = Stamp {
    directory: (stat.st_dev, stat.st_ino),
    rights: (stat.st_gid, stat.st_mode),
    owner: meta.uid(),
    inode: (meta.dev(), meta.ino()),
    changed: (meta.ctime(), meta.ctime_nsec()),
    length: meta.len(),
  };
  Some((file, stamp))
}

struct Session {
  root: PathBuf,
  stamp: Stamp,
  grant: Grant,
}

/// Authorization from `grant.json` in a dedicated view directory.
/// Never pass the production log directory or arbitrary filenames.
/// The publisher and the view tree are trusted by ownership. The
/// operator receives only group read/search permission.
///
/// ```no_run
/// use sousarc_log_reader::{Error, Mode, Permission, Query, Reader};
/// fn open() -> Result<Reader, Error> {
///   let permit = Permission::open("/srv/sousarc-view")?;
///   Reader::open(move || permit.current(), Query::default(), Mode::Snapshot)
/// }
/// ```
#[derive(Clone)]
pub struct Permission(Arc<Session>);

impl Permission {
  pub fn open(root: impl AsRef<Path>) -> Result<Self, Error> {
    let root = root.as_ref();
    let (file, stamp) =
      permission(root).ok_or(Error::Denied)?;
    let mut bytes = Vec::new();
    file
      .take(MAX_GRANT + 1)
      .read_to_end(&mut bytes)
      .map_err(|_| Error::Denied)?;
    if bytes.len() as u64 != stamp.length
      || bytes.iter().find(|b| !b.is_ascii_whitespace())
        != Some(&b'{')
    {
      return Err(Error::Denied);
    }
    let mut grant = serde_json::from_slice::<Policy>(&bytes)
      .ok()
      .and_then(|policy| policy.grant(root, stamp.owner))
      .ok_or(Error::Denied)?;
    let fingerprint = crate::original_fingerprint(
      &serde_json::to_vec(&stamp).map_err(|_| Error::Denied)?,
    );
    for source in &mut grant.sources {
      source.publication = Some(fingerprint);
    }
    let view = Self(Arc::new(Session {
      root: root.to_owned(),
      stamp,
      grant,
    }));
    view.current().ok_or(Error::Revoked)?;
    Ok(view)
  }

  /// Call immediately before using a result. Do not reuse a stale
  /// grant if this returns None.
  pub fn current(&self) -> Option<Grant> {
    self.checked().cloned()
  }

  /// 同じ許可に対する反復検査。入力元や項目の複製を省く。
  pub fn checked(&self) -> Option<&Grant> {
    let s = &self.0;
    let (_, stamp) = permission(&s.root)?;
    if s.stamp != stamp {
      return None;
    }
    s.grant.verify(Some(&s.grant)).ok()?;
    Some(&s.grant)
  }

  /// 受渡し側で許可と同じ実体を起点にする。取得後も
  /// 公開直前の current による再確認が必要。
  pub fn directory(&self) -> Option<OwnedFd> {
    let dir = files::root(&self.0.root).ok()?;
    let stat = fstat(&dir).ok()?;
    if self.0.stamp.directory != (stat.st_dev, stat.st_ino) {
      return None;
    }
    self.checked()?;
    Some(dir)
  }
}
