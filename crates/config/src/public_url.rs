use sousarc_model::valid_public_path;
use sousarc_startup::StartupError;
use url::Url;

/// Check an ASCII DNS host (after URL normalization for international names).
/// The installer uses the same label limits for certificate names.
pub fn valid_dns_name(host: &str) -> bool {
  let name = host.strip_suffix('.').unwrap_or(host);
  name.len() <= 253
    && name.split('.').all(|label| {
      (1..=63).contains(&label.len())
        && !label.starts_with('-')
        && !label.ends_with('-')
        && label
          .bytes()
          .all(|b| b.is_ascii_alphanumeric() || b == b'-')
    })
    && name.rsplit('.').next().is_some_and(|last| {
      last.bytes().any(|b| !b.is_ascii_digit())
    })
}

// Keep the original path until its caller has checked it. Parsing the
// entire URL first would erase dot segments and empty user information.
pub(crate) fn https_endpoint(raw: &str) -> Option<(Url, &str)> {
  let (scheme, rest) = raw.split_once("://")?;
  let (host, path) =
    rest.split_at(rest.find('/').unwrap_or(rest.len()));
  if !scheme.eq_ignore_ascii_case("https")
    || host.is_empty()
    || host.ends_with(':')
    || host.contains(['@', '?', '#', '%', '\\'])
    || host
      .chars()
      .any(|ch| ch.is_control() || ch.is_whitespace())
  {
    return None;
  }
  let origin = Url::parse(&format!("https://{host}")).ok()?;
  Some((origin, path))
}

/// Browser-visible HTTPS endpoint. Keep the origin separate for
/// WebAuthn, signatures and request-origin checks.
#[derive(Clone, PartialEq, Eq)]
pub struct PublicUrl {
  origin: Url,
  base: String,
}

impl std::fmt::Debug for PublicUrl {
  fn fmt(
    &self,
    f: &mut std::fmt::Formatter<'_>,
  ) -> std::fmt::Result {
    f.debug_struct("PublicUrl").finish_non_exhaustive()
  }
}

impl PublicUrl {
  pub(crate) fn new(origin: Url, path: &str) -> Self {
    debug_assert!(path.is_empty() || valid_public_path(path));
    let base = origin.origin().ascii_serialization() + path;
    Self { origin, base }
  }

  /// Parse the optional content.public_url when the key is present.
  pub fn parse(raw: &str) -> Result<Self, StartupError> {
    let invalid = || {
      StartupError::new(
        "公開 URL の設定",
        "公開 URL のオリジンまたは配置パスが正しくありません。",
        "HTTPS のホスト名と必要なポート・配置パスだけを指定してください。例 public_url = \"https://example.test/apps/arc\"。直下ではキーを省略できます。",
      ).with_setting("content.public_url")
    };

    let (origin, path) =
      https_endpoint(raw).ok_or_else(invalid)?;
    let path = path.strip_suffix('/').unwrap_or(path);
    if !origin.domain().is_some_and(valid_dns_name)
      || origin.port() == Some(0)
      || (!path.is_empty() && !valid_public_path(path))
    {
      return Err(invalid());
    }
    Ok(Self::new(origin, path))
  }

  pub fn origin_url(&self) -> &Url {
    &self.origin
  }

  pub fn origin(&self) -> &str {
    &self.origin[..url::Position::BeforePath]
  }

  /// Mount without a trailing slash, or "" at the root.
  pub fn path(&self) -> &str {
    &self.base[self.origin().len()..]
  }

  /// Absolute public URL without a trailing slash, even at the root.
  pub fn base(&self) -> &str {
    &self.base
  }

  /// Compare the authority's public endpoint with a Content inspection.
  /// Omission on Content means root, with the authority choosing the host.
  pub fn matches_content(
    &self,
    content: Option<&Self>,
  ) -> bool {
    match content {
      Some(endpoint) => self == endpoint,
      None => self.path().is_empty(),
    }
  }
}
