//! 管理側のディレクトリ交換と、手動配置された入力の世代切替を区別する。
//! 公開期限は役割単位。追記だけの場合は既読部分を継承できる。
use crate::{
  Error, Export, Generation, Grant, Permission, Query, Source,
  Target,
  files::{self, Failure, Info},
};
use nix::{
  errno::Errno,
  fcntl::{AtFlags, openat},
  sys::stat::{Mode, SFlag, fstat, fstatat},
};
use serde::{Deserialize, Serialize};
use sousarc_log_schema::{Service, Timestamp};
use std::{
  collections::BTreeMap, fs::File, io::Read, os::fd::AsFd,
};

const MAX_MANIFEST: u64 = 8192;
type Directory = (u64, u64);
type Lineage = (Directory, i64, i64);

#[derive(Serialize, Deserialize, PartialEq, Eq, Clone)]
#[serde(deny_unknown_fields)]
struct Seal {
  id: (u64, u64),
  length: u64,
  changed: (i64, i64),
  digest: [u8; 32],
}

impl Seal {
  fn matches(&self, info: Info) -> bool {
    self.id == (info.id.0, info.id.1)
      && self.length == info.length
      && self.changed == info.changed
  }
}

/// serve_view が完成した役割ディレクトリに添える管理情報。
#[derive(Serialize, Deserialize, PartialEq, Eq, Clone)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
  version: u8,
  grant: [u8; 32],
  service: Service,
  directory: Directory,
  until: Timestamp,
  lineage: Lineage,
  files: Vec<Seal>,
}

fn directory_id(dir: &impl AsFd) -> Result<Directory, Error> {
  let stat = fstat(dir).map_err(|_| Error::Incomplete)?;
  Ok((stat.st_dev, stat.st_ino))
}

impl Manifest {
  pub const NAME: &'static str = ".view.json";

  /// 出力した行に対し、前回のファイル全体が今回の接頭部と
  /// バイト単位で等しいときだけ、同じ系列を引き継ぐ。
  pub fn prepare(
    permit: &Permission,
    service: Service,
    dir: &File,
    until: Timestamp,
    export: &Export,
    previous: Option<&Self>,
  ) -> Result<Self, Error> {
    let grant = permit.checked().ok_or(Error::Revoked)?;
    let source = grant
      .sources
      .iter()
      .find(|s| s.service == service)
      .ok_or(Error::Denied)?;
    let stamp = source.publication.ok_or(Error::Denied)?;
    if until > grant.expires() || until <= Timestamp::now()? {
      return Err(Error::Incomplete);
    }
    let directory = directory_id(dir)?;
    let stat = fstat(dir).map_err(|_| Error::Incomplete)?;
    let mut lineage =
      (directory, stat.st_ctime, stat.st_ctime_nsec);
    let mut files = Vec::new();
    let mut append = previous.is_some_and(|p| {
      p.grant == stamp
        && p.service == service
        && p.files.len() == source.files.len()
    });
    for (index, target) in source.targets().enumerate() {
      let (_, info) = files::open_log(
        dir,
        source,
        target.file,
        Generation::Active,
      )
      .map_err(|_| Error::Incomplete)?;
      let old = previous.and_then(|p| p.files.get(index));
      let mut hasher = blake3::Hasher::new();
      let mut length = 0;
      for row in
        export.lines.iter().filter(|r| r.target == target)
      {
        let end = length + row.line.len() as u64;
        if let Some(old) = old
          && length <= old.length
          && old.length < end
        {
          append &= length == old.length
            && hasher.finalize().as_bytes() == &old.digest;
        }
        hasher.update(&row.line);
        length = end;
      }
      if length != info.length {
        return Err(Error::Incomplete);
      }
      let digest = *hasher.finalize().as_bytes();
      if let Some(old) = old {
        append &= length > old.length
          || (length == old.length && digest == old.digest);
      }
      files.push(Seal {
        id: (info.id.0, info.id.1),
        length,
        changed: info.changed,
        digest,
      });
    }
    if let Some(old) = previous
      && append
    {
      lineage = old.lineage;
    }
    Ok(Self {
      version: 1,
      grant: stamp,
      service,
      directory,
      until,
      lineage,
      files,
    })
  }

  pub fn encode(&self) -> Result<Vec<u8>, Error> {
    let bytes = serde_json::to_vec(self)
      .map_err(|_| Error::Incomplete)?;
    if bytes.len() as u64 > MAX_MANIFEST {
      return Err(Error::Limit);
    }
    Ok(bytes)
  }

  fn read(
    dir: &impl AsFd,
    source: &Source,
  ) -> Result<Option<Self>, Error> {
    let file = match openat(
      dir,
      Self::NAME,
      files::FLAGS,
      Mode::empty(),
    ) {
      Ok(fd) => File::from(fd),
      Err(Errno::ENOENT) => return Ok(None),
      Err(_) => return Err(Error::Incomplete),
    };
    let info = files::inspect(&file, source.owner)
      .map_err(|_| Error::Incomplete)?;
    let stat = fstat(&file).map_err(|_| Error::Incomplete)?;
    if !matches!(stat.st_mode & 0o7777, 0o400 | 0o440)
      || !(1..=MAX_MANIFEST).contains(&info.length)
    {
      return Err(Error::Incomplete);
    }
    let mut bytes = Vec::new();
    file
      .take(MAX_MANIFEST + 1)
      .read_to_end(&mut bytes)
      .map_err(|_| Error::Incomplete)?;
    if bytes.len() as u64 != info.length {
      return Err(Error::Incomplete);
    }
    let manifest: Self = serde_json::from_slice(&bytes)
      .map_err(|_| Error::Incomplete)?;
    if manifest.version != 1
      || Some(manifest.grant) != source.publication
      || manifest.service != source.service
      || manifest.directory != directory_id(dir)?
      || manifest.files.len() != source.files.len()
    {
      return Err(Error::Incomplete);
    }
    Ok(Some(manifest))
  }
}

#[derive(Clone, PartialEq, Eq)]
enum Version {
  Missing,
  Static(Directory),
  Managed(Manifest),
}

pub(crate) type Pinned = BTreeMap<Target, (File, Info)>;

impl Version {
  fn read(
    source: &Source,
    pinned: &mut Pinned,
  ) -> Result<Self, Error> {
    // An exchange can unlink a directory between opening it and
    // opening its files. Retry from the trusted root, never mix FDs.
    let mut files = Pinned::new();
    let version = match Self::read_once(source, &mut files) {
      Err(Error::Incomplete) => {
        files.clear();
        Self::read_once(source, &mut files)?
      }
      result => result?,
    };
    pinned.extend(files);
    Ok(version)
  }

  fn read_once(
    source: &Source,
    pinned: &mut Pinned,
  ) -> Result<Self, Error> {
    let parent = match files::parent(source) {
      Ok(fd) => fd,
      Err(Failure::Missing) => return Ok(Self::Missing),
      Err(Failure::Unreadable) => {
        return Err(Error::Incomplete);
      }
    };
    let dir = match files::child(
      &parent,
      source.service.as_str(),
      source,
    ) {
      Ok(fd) => fd,
      Err(Failure::Missing) => return Ok(Self::Missing),
      Err(Failure::Unreadable) => {
        return Err(Error::Incomplete);
      }
    };
    // The private staging directory stays in place for the publisher's
    // lifetime. A missing manifest must never turn a managed role into
    // a static input, including when a new reader opens it.
    let stage = match source.service {
      Service::Authority => ".authority",
      Service::Content => ".content",
    };
    let managed = match fstatat(
      &parent,
      stage,
      AtFlags::AT_SYMLINK_NOFOLLOW,
    ) {
      Ok(stat)
        if SFlag::from_bits_truncate(stat.st_mode)
          == SFlag::S_IFDIR
          && stat.st_uid == source.owner
          && stat.st_mode & 0o7777 == 0o700 =>
      {
        true
      }
      Err(Errno::ENOENT) => false,
      _ => return Err(Error::Incomplete),
    };
    let manifest = Manifest::read(&dir, source)?;
    let Some(manifest) = manifest else {
      return if managed {
        Err(Error::Incomplete)
      } else {
        Ok(Self::Static(directory_id(&dir)?))
      };
    };
    if !managed {
      return Err(Error::Incomplete);
    }
    if Timestamp::now()? >= manifest.until {
      return Ok(Self::Missing);
    }
    for (target, seal) in source.targets().zip(&manifest.files)
    {
      let (file, info) = files::open_log(
        &dir,
        source,
        target.file,
        Generation::Active,
      )
      .map_err(|_| Error::Incomplete)?;
      if !seal.matches(info) {
        return Err(Error::Incomplete);
      }
      pinned.insert(target, (file, info));
    }
    Ok(Self::Managed(manifest))
  }

  fn covers(&self, old: &Self) -> bool {
    match (self, old) {
      (Self::Managed(next), Self::Managed(prev)) => {
        next.lineage == prev.lineage
          && Timestamp::now().is_ok_and(|now| now < prev.until)
          && next.files.iter().zip(&prev.files).all(|(a, b)| {
            a.length > b.length
              || (a.length == b.length && a.digest == b.digest)
          })
      }
      _ => self == old,
    }
  }
}

/// 表示モデルを作成した時点の公開範囲。許可の確認と併用する。
#[derive(Clone, Default)]
pub struct Publication {
  roles: Vec<(Source, Version)>,
}

impl Publication {
  pub(crate) fn capture(
    grant: &Grant,
    query: &Query,
  ) -> Result<(Self, Pinned), Error> {
    let mut roles = Vec::new();
    let mut pinned = Pinned::new();
    for source in &grant.sources {
      if source.publication.is_some()
        && source.targets().any(|t| query.selects(t))
      {
        roles.push((
          source.clone(),
          Version::read(source, &mut pinned)?,
        ));
      }
    }
    Ok((Self { roles }, pinned))
  }

  pub(crate) fn covers(&self, old: &Self) -> bool {
    self.roles.len() == old.roles.len()
      && self.roles.iter().zip(&old.roles).all(
        |((a, next), (b, prev))| a == b && next.covers(prev),
      )
  }

  /// 更新後も旧表示が有効か。追記で増えた行は追従時に読む。
  pub fn current(&self) -> bool {
    self.roles.iter().all(|(source, old)| {
      Version::read(source, &mut Pinned::new())
        .is_ok_and(|new| new.covers(old))
    })
  }

  pub(crate) fn missing(&self, target: Target) -> bool {
    self.roles.iter().any(|(s, v)| {
      s.service == target.service
        && matches!(v, Version::Missing)
    })
  }
}
