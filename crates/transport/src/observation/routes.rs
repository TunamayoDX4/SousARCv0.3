use sousarc_logging::{Method, Route};

pub fn method(value: &axum::http::Method) -> Method {
  value.as_str().parse().unwrap_or(Method::Other)
}

// Match on segment boundaries. Don't interpret percent escapes,
// normalize client paths, or retain parameter values.
pub(super) fn relative<'a>(
  path: &'a str,
  mount: &str,
) -> Option<&'a str> {
  path.strip_prefix(mount).filter(|p| p.starts_with('/'))
}

pub(super) fn mounted(path: &str, mount: &str) -> Route {
  if path == mount && !mount.is_empty() {
    return Route::Redirect;
  }
  if path.starts_with("/.well-known/oauth-") {
    return Route::OauthDiscovery;
  }
  match relative(path, mount) {
    Some("/") if !mount.is_empty() => Route::PublicPrefix,
    Some(p) => classify(p),
    None => Route::Unmatched,
  }
}

pub(super) fn conceal_lookups(route: Route) -> bool {
  matches!(
    route,
    Route::AuthRegister
      | Route::AuthLogin
      | Route::AuthRecoveryVerify
      | Route::AuthReauth
      | Route::AuthCredentials
      | Route::Oauth
  )
}

/// Select a static label for a *path* after removing the
/// configured mount. Never call with a query string.
pub fn classify(path: &str) -> Route {
  use Route::*;
  let mut parts = path.split('/');
  if parts.next() != Some("") {
    return Unmatched;
  }
  match parts.next() {
    Some("") => {
      if parts.next().is_none() {
        PublicRoot
      } else {
        Unmatched
      }
    }
    Some("assets") => Static,
    Some(".well-known") => OauthDiscovery,
    Some("oauth") => Oauth,
    Some("internal") if parts.next() == Some("external") => {
      match parts.next() {
        Some("rest") => ExternalRest,
        Some("mcp") => ExternalMcp,
        Some("session") => ExternalSession,
        _ => Unmatched,
      }
    }
    Some("api") if parts.next() == Some("v1") => match parts
      .next()
    {
      Some("auth") => match parts.next() {
        Some("options") => AuthOptions,
        Some("register") => AuthRegister,
        Some("login") => AuthLogin,
        Some("me") => AuthMe,
        Some("profile") => AuthProfile,
        Some("logout") => AuthLogout,
        Some("reauth") => AuthReauth,
        Some("recovery") if parts.next() == Some("verify") => {
          AuthRecoveryVerify
        }
        Some("credentials") => AuthCredentials,
        Some("integrations") => AuthIntegrations,
        Some("api-tokens") => AuthPat,
        Some("oauth-grants") => AuthOauth,
        _ => Api,
      },
      Some("mcp") => Mcp,
      Some("external") => ExternalRest,
      Some("images") => Images,
      Some("search") if parts.next() == Some("dictionary") => {
        Dictionary
      }
      Some("search") => Search,
      Some(
        "workshops" | "pages" | "documents" | "library"
        | "tags" | "document-header" | "document-downloads"
        | "document-uploads" | "document-exports"
        | "reference-sources" | "reference-health"
        | "reference-usages",
      ) => Documents,
      _ => Api,
    },
    _ => Unmatched,
  }
}
