use sousarc_model::valid_public_path;
use sousarc_startup::StartupError;
use url::Url;

/// Browser-visible HTTPS endpoint. Keep the origin separate for
/// WebAuthn, signatures and request-origin checks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PublicUrl {
  origin: Url,
  base: String,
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

    // Do not let URL preprocessing turn a malformed mount into another
    // service's path, or silently erase an empty user-info component.
    let (scheme, rest) =
      raw.split_once("://").ok_or_else(invalid)?;
    let boundary = rest.find('/').unwrap_or(rest.len());
    let (host, path) = rest.split_at(boundary);
    let path = path.strip_suffix('/').unwrap_or(path);
    if !scheme.eq_ignore_ascii_case("https")
      || host.is_empty()
      || host.ends_with(':')
      || host.contains(['@', '?', '#', '%', '\\'])
      || host
        .chars()
        .any(|ch| ch.is_control() || ch.is_whitespace())
      || (!path.is_empty() && !valid_public_path(path))
    {
      return Err(invalid());
    }
    let origin = Url::parse(&format!("https://{host}"))
      .map_err(|_| invalid())?;
    if origin.domain().is_none() || origin.port() == Some(0) {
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
