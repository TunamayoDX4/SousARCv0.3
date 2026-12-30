//! Serve immutable IPADIC assets after the authority approves each request.
use anyhow::{Context, Result};
use axum::{
  body::Body,
  http::{HeaderMap, StatusCode, Uri, header},
  response::Response,
};
use sousarc_layout::Layout;
use sousarc_lindera::{
  ipadic_fingerprint, is_dictionary_asset,
};
use sousarc_startup::StartupError;
use std::path::{Path, PathBuf};
use tokio::fs::{File, symlink_metadata};
use tokio_util::io::ReaderStream;

use crate::{
  Upstream, api_error, operations, relay, upstream_response,
};
use sousarc_logging::{Operation, Stage};

#[derive(Clone)]
pub(super) struct DictionaryMirror {
  dir: PathBuf,
  fingerprint: String,
}

impl DictionaryMirror {
  pub(super) fn from_layout(
    layout: &Layout,
    name: Option<&Path>,
  ) -> Result<Option<Self>, StartupError> {
    let Some(name) = name else { return Ok(None) };
    let dir = layout.dictionary(name)?;
    match Self::load(&dir) {
      Ok(dictionary) => Ok(Some(dictionary)),
      Err(_) => {
        if let Some(ctx) =
          sousarc_logging::LogContext::current()
        {
          use sousarc_logging::{
            Code, Event, Level, Operation, Outcome, Stage,
          };
          let _ = ctx
            .event(Event::ComponentReady, Level::Warn)
            .operation(Operation::Dictionary)
            .stage(Stage::Read)
            .outcome(Outcome::Failure)
            .code(Code::DictionaryDisabled)
            .emit();
        }
        Ok(None)
      }
    }
  }

  pub(super) fn load(dir: &Path) -> Result<Self> {
    let dir = dir
      .canonicalize()
      .context("resolve dictionary directory")?;
    let fingerprint = ipadic_fingerprint(&dir)?;
    Ok(Self { dir, fingerprint })
  }

  pub(super) async fn response(
    &self,
    up: &Upstream,
    uri: &Uri,
    headers: &HeaderMap,
  ) -> Option<Response> {
    let (fingerprint, name) = uri
      .path()
      .strip_prefix("/api/v1/search/dictionary/")?
      .split_once('/')?;
    if fingerprint != self.fingerprint
      || !is_dictionary_asset(name)
    {
      return None;
    }
    // Only inspect fixed asset names under the administrator's immutable root.
    let path = self.dir.join(name);
    let metadata = match symlink_metadata(&path).await {
      Ok(meta) if meta.is_file() => meta,
      _ => {
        operations::cache(
          Operation::SearchAuthorize,
          Stage::Lookup,
        );
        return None;
      }
    };

    let mut head = up.client.head(format!(
      "{}{}",
      up.origin,
      uri.path_and_query()?.as_str()
    ));
    for cookie in headers.get_all(header::COOKIE) {
      head = head.header(header::COOKIE, cookie);
    }
    let Ok(approval) =
      relay::send(head, Operation::SearchAuthorize, None).await
    else {
      return Some(api_error(
        StatusCode::BAD_GATEWAY,
        "unavailable",
      ));
    };
    let builder = upstream_response(&approval.response);
    if !approval.response.status().is_success() {
      return Some(builder.body(Body::empty()).unwrap());
    }

    let Ok(file) = File::open(&path).await else {
      operations::cache(
        Operation::SearchAuthorize,
        Stage::Open,
      );
      return None;
    };
    operations::cache(
      Operation::SearchAuthorize,
      Stage::Reused,
    );
    Some(
      builder
        .header(header::CONTENT_LENGTH, metadata.len())
        .body(Body::from_stream(ReaderStream::new(file)))
        .unwrap(),
    )
  }
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::{proxy, search_cache::SnapshotCache};
  use axum::{
    Router,
    body::to_bytes,
    extract::{Request, State},
    http::Method,
  };
  use sousarc_lindera::DICTIONARY_FILES;
  use sousarc_test_assertions::assert_eq_redacted as assert_eq;
  use std::{
    fs,
    sync::{Arc, Mutex},
  };

  const ROUTE: &str = "/api/v1/search/dictionary";
  const LOCAL: &[u8] = &[0x8f; 64 * 1024];
  const AUTHORITY: &[u8] = b"authority bytes";
  const COOKIES: [&str; 2] = ["session=owner", "other=1"];

  fn dictionary(dir: &Path, name: &str) -> PathBuf {
    let dir = dir.join(name);
    fs::create_dir(&dir).unwrap();
    for file in DICTIONARY_FILES {
      fs::write(dir.join(file), LOCAL).unwrap();
    }
    fs::write(
      dir.join("metadata.json"),
      serde_json::to_vec(&serde_json::json!({
        "format_version": 3,
        "lindera_version": "7.3.0",
        "name": name,
        "encoding": "UTF-8",
        "default_word_cost": 0,
        "default_left_context_id": 0,
        "default_right_context_id": 0,
        "default_field_value": "*",
        "flexible_csv": true,
        "skip_invalid_cost_or_id": false,
        "normalize_details": false,
        "dictionary_schema": {"fields": []},
        "user_dictionary_schema": {"fields": []},
      }))
      .unwrap(),
    )
    .unwrap();
    dir
  }

  #[test]
  fn dictionary_mirror_resolves_the_deployed_collection() {
    let tmp = tempfile::tempdir().unwrap();
    let layout =
      Layout::new(tmp.path(), sousarc_layout::Role::Content);
    fs::create_dir_all(layout.dictionaries()).unwrap();
    let dir = dictionary(&layout.dictionaries(), "ipadic");
    let mirror = DictionaryMirror::from_layout(
      &layout,
      Some(Path::new("ipadic")),
    )
    .unwrap()
    .unwrap();
    assert_eq!(mirror.dir, dir.canonicalize().unwrap());
    assert!(
      DictionaryMirror::from_layout(&layout, None)
        .unwrap()
        .is_none()
    );
    assert!(
      DictionaryMirror::from_layout(
        &layout,
        Some(Path::new("missing"))
      )
      .unwrap()
      .is_none()
    );
    for invalid in [dir.as_path(), Path::new("../ipadic")] {
      let diagnostic =
        DictionaryMirror::from_layout(&layout, Some(invalid))
          .err()
          .unwrap()
          .to_string();
      assert!(
        diagnostic
          .contains("設定項目　content.search_dictionary")
      );
      assert!(
        diagnostic.contains("usr/share/sousarc/dictionaries")
      );
    }
  }

  struct Authority {
    head_status: StatusCode,
    get_status: StatusCode,
    requests: Vec<(Method, String, Vec<String>)>,
  }

  impl Authority {
    async fn start() -> (Upstream, Arc<Mutex<Self>>) {
      let listener =
        tokio::net::TcpListener::bind("127.0.0.1:0")
          .await
          .unwrap();
      let origin =
        format!("http://{}", listener.local_addr().unwrap());
      let authority = Arc::new(Mutex::new(Self {
        head_status: StatusCode::OK,
        get_status: StatusCode::OK,
        requests: vec![],
      }));
      let app = Router::new()
        .fallback(Self::respond)
        .with_state(authority.clone());
      tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap()
      });
      (
        Upstream {
          origin,
          public_path: Default::default(),
          client: reqwest::Client::builder()
            .no_proxy()
            .build()
            .unwrap(),
          document_limit: 2048,
          image_request_limit: 2048,
          max_relation_hops:
            sousarc_model::external::default_max_relation_hops(),
          snapshots: SnapshotCache::default(),
          dictionary: None,
          handles: crate::external::HandleStore::temporary(),
        },
        authority,
      )
    }

    async fn respond(
      State(state): State<Arc<Mutex<Self>>>,
      req: Request,
    ) -> Response {
      let mut authority = state.lock().unwrap();
      let method = req.method();
      let cookies = req
        .headers()
        .get_all(header::COOKIE)
        .iter()
        .map(|value| value.to_str().unwrap().to_owned())
        .collect();
      authority.requests.push((
        method.clone(),
        req.uri().to_string(),
        cookies,
      ));
      let (status, body) = if method == Method::HEAD {
        (authority.head_status, Body::empty())
      } else {
        (authority.get_status, Body::from(AUTHORITY))
      };
      Response::builder()
        .status(status)
        .header(
          header::CONTENT_TYPE,
          "application/octet-stream",
        )
        .body(body)
        .unwrap()
    }

    fn assert_request(&mut self, method: Method, path: &str) {
      assert_eq!(self.requests.len(), 1);
      let request = self.requests.pop().unwrap();
      assert_eq!(
        request,
        (
          method,
          path.to_owned(),
          COOKIES.map(str::to_owned).to_vec()
        )
      );
    }
  }

  async fn get(up: &Upstream, path: &str) -> Response {
    let req = Request::builder()
      .uri(path)
      .header(header::COOKIE, COOKIES[0])
      .header(header::COOKIE, COOKIES[1])
      .body(Body::empty())
      .unwrap();
    proxy(State(up.clone()), req).await
  }

  #[tokio::test]
  async fn mirror_requires_authority_head_for_each_hit() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = dictionary(tmp.path(), "ipadic");
    fs::write(dir.join("NOTICE.txt"), b"license").unwrap();
    let mirror = DictionaryMirror::load(&dir).unwrap();
    let path = format!(
      "{ROUTE}/{}/dict.words?check=1",
      mirror.fingerprint
    );
    let notice =
      format!("{ROUTE}/{}/NOTICE.txt", mirror.fingerprint);
    let (mut up, authority) = Authority::start().await;
    up.dictionary = Some(mirror);

    for (asset, bytes) in
      [(&path, LOCAL), (&notice, b"license".as_slice())]
    {
      let (logger, sink) = crate::logging_tests::capture();
      let reply =
        logger.root().unwrap().scope(get(&up, asset)).await;
      let rows = sink.rows();
      let mut sends = rows.iter().filter(|r| {
        r.event == sousarc_logging::Event::UpstreamRequest
      });
      let send = sends.next().unwrap();
      assert_eq!(
        send.method,
        Some(sousarc_logging::Method::Head)
      );
      assert_eq!(
        send.operation,
        Some(Operation::SearchAuthorize)
      );
      assert!(sends.next().is_none());
      assert!(rows.iter().all(
        |r| r.event != sousarc_logging::Event::UpstreamBody
      ));
      assert_eq!(reply.status(), StatusCode::OK);
      assert_eq!(
        reply.headers()[header::CONTENT_TYPE],
        "application/octet-stream"
      );
      assert_eq!(
        reply.headers()[header::CONTENT_LENGTH],
        bytes.len().to_string()
      );
      assert_eq!(
        to_bytes(reply.into_body(), bytes.len()).await.unwrap(),
        bytes
      );
      authority
        .lock()
        .unwrap()
        .assert_request(Method::HEAD, asset);
    }

    for status in
      [StatusCode::UNAUTHORIZED, StatusCode::NOT_FOUND]
    {
      authority.lock().unwrap().head_status = status;
      let reply = get(&up, &path).await;
      assert_eq!(reply.status(), status);
      assert!(
        to_bytes(reply.into_body(), 0)
          .await
          .unwrap()
          .is_empty()
      );
      authority
        .lock()
        .unwrap()
        .assert_request(Method::HEAD, &path);
    }
  }

  #[tokio::test]
  async fn mirror_misses_forward_the_original_get() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = dictionary(tmp.path(), "ipadic");
    let mirror = DictionaryMirror::load(&dir).unwrap();
    let wrong_name = dictionary(tmp.path(), "ipadic-neologd");
    assert!(DictionaryMirror::load(&wrong_name).is_err());
    fs::write(dir.join("private.txt"), b"not an asset")
      .unwrap();
    #[cfg(unix)]
    {
      let outside = tmp.path().join("outside");
      fs::write(&outside, b"outside the dictionary").unwrap();
      std::os::unix::fs::symlink(
        outside,
        dir.join("NOTICE.txt"),
      )
      .unwrap();
    }
    let fingerprint = mirror.fingerprint.clone();
    let (mut up, authority) = Authority::start().await;
    up.dictionary = Some(mirror);
    fs::remove_file(dir.join("unk.bin")).unwrap();

    for path in [
      format!("{ROUTE}/other-generation/dict.words?check=1"),
      format!("{ROUTE}/{fingerprint}/private.txt"),
      format!("{ROUTE}/{fingerprint}/unk.bin"),
      format!("{ROUTE}/{fingerprint}/NOTICE.txt"),
    ] {
      let reply = get(&up, &path).await;
      assert_eq!(reply.status(), StatusCode::OK);
      assert_eq!(
        to_bytes(reply.into_body(), AUTHORITY.len())
          .await
          .unwrap(),
        AUTHORITY
      );
      authority
        .lock()
        .unwrap()
        .assert_request(Method::GET, &path);
    }

    let path = format!("{ROUTE}/{fingerprint}/dict.words");
    up.dictionary = None;
    let reply = get(&up, &path).await;
    assert_eq!(reply.status(), StatusCode::OK);
    assert_eq!(
      to_bytes(reply.into_body(), AUTHORITY.len())
        .await
        .unwrap(),
      AUTHORITY
    );
    authority
      .lock()
      .unwrap()
      .assert_request(Method::GET, &path);

    authority.lock().unwrap().get_status =
      StatusCode::UNAUTHORIZED;
    let reply = get(&up, &path).await;
    assert_eq!(reply.status(), StatusCode::UNAUTHORIZED);
    authority
      .lock()
      .unwrap()
      .assert_request(Method::GET, &path);
  }
}
