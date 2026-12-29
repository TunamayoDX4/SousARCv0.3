use anyhow::{Context, Result, anyhow, bail, ensure};
use clap::Args;
use reqwest::{
  Certificate, Client, Method, StatusCode, Url,
  header::{ACCEPT, AUTHORIZATION, CONTENT_TYPE, HeaderValue},
  redirect::Policy,
};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, json};
use sousarc_model::{DocumentHeader, Entry, Kind, SaveReceipt};
use sousarc_ssdf::{
  Document, decode_named,
  external::{AnnotatedOptions, Selection, annotated},
};
use std::{
  collections::BTreeMap,
  env, fs,
  io::{self, IsTerminal, Read},
  path::{Path, PathBuf},
  time::Duration,
};
use uuid::Uuid;

const TOKEN_ENV: &str = "SOUSARC_EXTERNAL_API_TOKEN";
const MAX_TOKEN_BYTES: usize = 8192;
const MAX_RESPONSE_BYTES: usize = 128 * 1024 * 1024;
const JSON: &str = "application/json";
const MSGPACK: &str = "application/msgpack";

#[derive(Args)]
#[group(required = true, multiple = false)]
struct Endpoint {
  /// Public HTTPS origin, for example https://localhost:8443.
  #[arg(long, value_name = "HTTPS_ORIGIN")]
  origin: Option<String>,
  /// Public HTTPS URL including the mount, for example https://example.test/apps/arc.
  #[arg(long, value_name = "HTTPS_URL")]
  public_url: Option<String>,
}

impl Endpoint {
  fn api_base(&self) -> Result<Url> {
    match (&self.origin, &self.public_url) {
      (Some(origin), None) => public_base(origin),
      (None, Some(raw)) => {
        let public = sousarc_config::PublicUrl::parse(raw)
          .map_err(|_| anyhow!("Invalid public HTTPS URL"))?;
        let mut url = public.origin_url().clone();
        url.set_path(&format!(
          "{}/api/v1/external/",
          public.path()
        ));
        Ok(url)
      }
      _ => bail!("Supply either --origin or --public-url"),
    }
  }
}

#[derive(Args)]
pub(crate) struct Options {
  #[command(flatten)]
  endpoint: Endpoint,
  /// Trust an additional PEM CA certificate or bundle.
  #[arg(long, value_name = "PEM")]
  ca_cert: Option<PathBuf>,
  /// Read the bearer token from piped stdin instead of SOUSARC_EXTERNAL_API_TOKEN.
  #[arg(long)]
  token_stdin: bool,
  /// Search for a document with SSDF content.
  #[arg(long, default_value = "交換札")]
  query: String,
  /// Create and edit a disposable Page under this handle, then leave it in place.
  #[arg(
    long,
    value_name = "HANDLE",
    allow_hyphen_values = true
  )]
  parent_handle: Option<String>,
}

pub(crate) fn safe_argument_error(
  error: clap::Error,
) -> clap::Error {
  if error.use_stderr() {
    // Clap's default diagnostic can quote unexpected argument values.
    clap::Error::raw(
      error.kind(),
      "Invalid arguments. Run cargo xtask verify-external-api --help. Supply credentials through stdin or the environment.\n",
    )
  } else {
    error
  }
}

pub(crate) fn run(options: &Options) -> Result<()> {
  let base = options.endpoint.api_base()?;
  ensure!(
    !options.query.trim().is_empty(),
    "Search query is empty"
  );
  if let Some(parent) = &options.parent_handle {
    ensure!(safe_segment(parent), "Invalid parent handle");
  }

  let token = if options.token_stdin {
    let stdin = io::stdin();
    ensure!(!stdin.is_terminal(), "Pipe the token into stdin");
    read_token(stdin.lock())?
  } else {
    env::var(TOKEN_ENV).map_err(|_| {
      anyhow!("Set {TOKEN_ENV} or use --token-stdin")
    })?
  };
  let api = Api::new(
    base,
    bearer(&token)?,
    options.ca_cert.as_deref(),
  )?;
  drop(token);

  tokio::runtime::Builder::new_current_thread()
    .enable_all()
    .build()
    .context("Start HTTPS client runtime")?
    .block_on(async {
      api.verify_reads(&options.query).await?;
      if let Some(parent) = &options.parent_handle {
        api.verify_writes(parent).await?;
      }
      println!("Public external API verification passed");
      Ok(())
    })
}

fn public_base(origin: &str) -> Result<Url> {
  let authority = origin
    .strip_prefix("https://")
    .and_then(|rest| {
      let rest = rest.strip_suffix('/').unwrap_or(rest);
      (!rest.is_empty()
        && !rest.contains(['/', '\\', '@', '?', '#'])
        && !rest.chars().any(|c| c.is_whitespace() || c.is_control()))
      .then_some(rest)
    })
    .context("Expected an HTTPS origin with no credentials, path, query or fragment")?;
  let mut base =
    Url::parse(&format!("https://{authority}/"))
      .map_err(|_| anyhow!("Invalid HTTPS origin"))?;
  base.set_path("/api/v1/external/");
  Ok(base)
}

fn read_token(input: impl Read) -> Result<String> {
  let mut token = String::new();
  input
    .take((MAX_TOKEN_BYTES + 1) as u64)
    .read_to_string(&mut token)
    .map_err(|_| {
      anyhow!("Could not read a UTF-8 token from stdin")
    })?;
  ensure!(
    token.len() <= MAX_TOKEN_BYTES,
    "Bearer token is too long"
  );
  Ok(token)
}

fn bearer(token: &str) -> Result<HeaderValue> {
  let token = token.trim_end_matches(['\r', '\n']);
  let unpadded = token.trim_end_matches('=');
  ensure!(
    !unpadded.is_empty()
      && token.len() <= MAX_TOKEN_BYTES
      && unpadded.bytes().all(|byte| {
        byte.is_ascii_alphanumeric()
          || b"-._~+/".contains(&byte)
      }),
    "Invalid bearer token"
  );
  let mut value =
    HeaderValue::from_str(&format!("Bearer {token}"))
      .map_err(|_| anyhow!("Invalid bearer token"))?;
  value.set_sensitive(true);
  Ok(value)
}

fn safe_segment(segment: &str) -> bool {
  !segment.is_empty()
    && segment.len() <= 256
    && segment.bytes().all(|byte| {
      byte.is_ascii_alphanumeric() || b"-_".contains(&byte)
    })
}

fn canonical_key(key: &str) -> bool {
  Uuid::parse_str(key).is_ok_and(|uuid| {
    uuid.get_version_num() == 7
      && uuid.get_variant() == uuid::Variant::RFC4122
      && uuid.to_string() == key
  })
}

struct Api {
  client: Client,
  base: Url,
  authorization: HeaderValue,
}

impl Api {
  fn new(
    base: Url,
    authorization: HeaderValue,
    ca_cert: Option<&Path>,
  ) -> Result<Self> {
    let mut builder = Client::builder()
      .https_only(true)
      .redirect(Policy::none())
      .retry(reqwest::retry::never())
      .no_proxy()
      .timeout(Duration::from_secs(30));
    if let Some(path) = ca_cert {
      let pem = fs::read(path)
        .map_err(|_| anyhow!("Could not read --ca-cert"))?;
      let certificates = Certificate::from_pem_bundle(&pem)
        .map_err(|_| anyhow!("Invalid PEM CA certificate"))?;
      ensure!(
        !certificates.is_empty(),
        "No certificates in --ca-cert"
      );
      for certificate in certificates {
        builder = builder.add_root_certificate(certificate);
      }
    }
    let client = builder.build().map_err(|_| {
      anyhow!("Could not configure HTTPS client")
    })?;
    Ok(Self {
      client,
      base,
      authorization,
    })
  }

  async fn json<T: DeserializeOwned>(
    &self,
    step: &str,
    method: Method,
    path: &[&str],
    payload: Option<&Value>,
  ) -> Result<T> {
    let bytes = self
      .request(method, path, &[], JSON, payload)
      .await
      .with_context(|| step.to_owned())?;
    json_response(&bytes).with_context(|| step.to_owned())
  }

  async fn request(
    &self,
    method: Method,
    path: &[&str],
    query: &[(&str, &str)],
    media_type: &str,
    payload: Option<&Value>,
  ) -> Result<Vec<u8>> {
    ensure!(
      path.iter().all(|segment| safe_segment(segment)),
      "Invalid API path segment"
    );
    let mut url = self.base.clone();
    url
      .path_segments_mut()
      .map_err(|_| anyhow!("Invalid HTTPS API URL"))?
      .pop_if_empty()
      .extend(path);

    let creates_page =
      method == Method::POST && path == ["pages"];
    let mut request = self
      .client
      .request(method, url)
      .header(AUTHORIZATION, self.authorization.clone())
      .header(ACCEPT, media_type)
      .query(query);
    if let Some(payload) = payload {
      request = request.json(payload);
    }
    let mut response =
      request.send().await.map_err(transport_error)?;
    let status = response.status();
    check_status(status, creates_page)?;
    let actual = response
      .headers()
      .get(CONTENT_TYPE)
      .and_then(|value| value.to_str().ok())
      .and_then(|value| value.split(';').next());
    ensure!(
      actual.is_some_and(|ty| ty
        .trim()
        .eq_ignore_ascii_case(media_type)),
      "HTTP {} returned an unexpected Content-Type (expected {media_type})",
      status.as_u16()
    );

    let mut bytes = Vec::new();
    while let Some(chunk) =
      response.chunk().await.map_err(transport_error)?
    {
      ensure!(
        chunk.len() <= MAX_RESPONSE_BYTES - bytes.len(),
        "Response exceeds 128 MiB"
      );
      bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
  }
}

fn check_status(
  status: StatusCode,
  creates_page: bool,
) -> Result<()> {
  ensure!(
    status == StatusCode::OK
      || (creates_page && status == StatusCode::CREATED),
    "HTTP {}",
    status.as_u16()
  );
  Ok(())
}

fn transport_error(error: reqwest::Error) -> anyhow::Error {
  // Raw HTTP and parsing errors can include URLs, headers or remote values.
  if error.is_timeout() {
    anyhow!("HTTPS request timed out")
  } else if error.is_connect() {
    anyhow!(
      "HTTPS connection failed (check the origin and TLS certificate)"
    )
  } else {
    anyhow!("HTTPS request failed")
  }
}

fn json_response<T: DeserializeOwned>(
  bytes: &[u8],
) -> Result<T> {
  serde_json::from_slice(bytes)
    .map_err(|_| anyhow!("Invalid JSON response"))
}

#[derive(Deserialize)]
struct SearchResponse {
  hits: Vec<SearchHit>,
  node_hits: Vec<SearchNodeHit>,
  incomplete: bool,
}

#[derive(Deserialize)]
struct SearchHit {
  entry: Entry,
  document_handle: String,
}

#[derive(Deserialize)]
struct SearchNodeHit {
  document_key: String,
  document_handle: String,
  node_handle: String,
}

impl SearchResponse {
  fn target(&self) -> Result<SearchTarget<'_>> {
    let hit = self.hits.first().context(
      "Search found no document (check the token scope and search query)",
    )?;
    ensure!(
      self.hits.iter().all(|hit| {
        canonical_key(&hit.entry.key)
          && safe_segment(&hit.document_handle)
      }),
      "Search returned an invalid document key or handle"
    );
    if let Some(node) = self.node_hits.first() {
      ensure!(
        self.node_hits.iter().all(|hit| {
          canonical_key(&hit.document_key)
            && safe_segment(&hit.document_handle)
            && safe_segment(&hit.node_handle)
        }),
        "Search returned an invalid node hit"
      );
      // The server ranks and limits the two result lists independently.
      ensure!(
        self.hits.iter().all(|hit| {
          hit.entry.key != node.document_key
            || hit.document_handle == node.document_handle
        }),
        "Search returned different handles for the same document"
      );
      return Ok(SearchTarget {
        key: &node.document_key,
        handle: &node.document_handle,
        node: Some(&node.node_handle),
      });
    }
    Ok(SearchTarget {
      key: &hit.entry.key,
      handle: &hit.document_handle,
      node: None,
    })
  }
}

struct SearchTarget<'a> {
  key: &'a str,
  handle: &'a str,
  node: Option<&'a str>,
}

#[derive(Deserialize)]
struct HandleResponse {
  handle: String,
  key: String,
  revision: String,
  expires_at: u64,
}

impl HandleResponse {
  fn check(&self, key: &str, revision: &str) -> Result<()> {
    ensure!(
      safe_segment(&self.handle)
        && self.key == key
        && self.revision == revision
        && self.expires_at > 0,
      "Handle resolution returned an invalid handle or a different document revision"
    );
    Ok(())
  }
}

#[derive(Deserialize)]
struct Metadata {
  #[serde(flatten)]
  header: DocumentHeader,
  revision: String,
}

#[derive(Deserialize)]
struct Nodes {
  nodes: Vec<NodeSummary>,
}

#[derive(Deserialize)]
struct NodeSummary {
  node_handle: String,
  #[serde(rename = "type")]
  kind: String,
  parent: Option<String>,
}

#[derive(Deserialize)]
struct JsonExport {
  metadata: Metadata,
  body: Document,
}

impl Api {
  async fn metadata(&self, handle: &str) -> Result<Metadata> {
    let metadata: Metadata = self
      .json(
        "Metadata",
        Method::GET,
        &["documents", handle, "metadata"],
        None,
      )
      .await?;
    ensure!(
      canonical_key(&metadata.header.entry.key)
        && !metadata.revision.is_empty(),
      "Metadata returned an invalid document key or revision"
    );
    Ok(metadata)
  }

  async fn ssdf(&self, handle: &str) -> Result<Document> {
    let bytes = self
      .request(
        Method::GET,
        &["documents", handle, "ssdf"],
        &[],
        MSGPACK,
        None,
      )
      .await
      .context("SSDF")?;
    ssdf_response(&bytes)
  }

  async fn verify_navigation(
    &self,
    resolved: &HandleResponse,
    entry: &Entry,
  ) -> Result<()> {
    let handle = resolved.handle.as_str();
    let details: Value = self
      .json(
        "Handle details",
        Method::GET,
        &["handles", handle],
        None,
      )
      .await?;
    let doc = &details["document"];
    ensure!(
      details["handle"] == handle
        && details["expires_at"]
          .as_u64()
          .is_some_and(|expiry| expiry >= resolved.expires_at)
        && doc["key"] == entry.key
        && doc["title"] == entry.title
        && doc["revision"] == resolved.revision
        && doc.get("description").is_none()
        && doc.get("snippet").is_none(),
      "Handle details do not match the resolved document"
    );
    let bytes = self
      .request(
        Method::GET,
        &["documents", handle, "relations"],
        &[("relation", "hierarchy")],
        JSON,
        None,
      )
      .await
      .context("Hierarchy")?;
    let hierarchy: Value = json_response(&bytes)?;
    let items = hierarchy["items"]
      .as_array()
      .context("Missing child summaries")?;
    let parent = hierarchy
      .get("parent")
      .context("Missing hierarchy parent")?;
    for summary in items
      .iter()
      .chain(Some(parent).filter(|parent| !parent.is_null()))
    {
      ensure!(
        summary["handle"]
          .as_str()
          .is_some_and(|id| id.len() == 11
            && safe_segment(id)
            && id != handle)
          && summary["title"].is_string()
          && summary["kind"].is_string()
          && summary.get("description").is_none()
          && summary.get("snippet").is_none(),
        "Invalid hierarchy summary"
      );
    }
    println!("Handle details and hierarchy OK");
    Ok(())
  }

  async fn verify_reads(&self, query: &str) -> Result<()> {
    let search: SearchResponse = self
      .json(
        "Search",
        Method::QUERY,
        &["search"],
        Some(&json!({ "query": query })),
      )
      .await?;
    let target = search.target()?;
    println!(
      "Search OK (document_hits={}, node_hits={}, incomplete={})",
      search.hits.len(),
      search.node_hits.len(),
      search.incomplete
    );

    let metadata = self.metadata(target.handle).await?;
    ensure!(
      metadata.header.entry.key == target.key,
      "Metadata refers to a different document than the search hit"
    );
    let resolved: HandleResponse = self
      .json(
        "Handle resolution",
        Method::POST,
        &["handles"],
        Some(&json!({ "key": target.key })),
      )
      .await?;
    resolved.check(target.key, &metadata.revision)?;
    ensure!(
      resolved.handle == target.handle,
      "Resolving the search result did not reuse its handle"
    );
    self
      .verify_navigation(&resolved, &metadata.header.entry)
      .await?;
    let handle = &resolved.handle;
    let ssdf = self.ssdf(handle).await?;
    let nodes: Nodes = self
      .json(
        "Nodes",
        Method::GET,
        &["documents", handle, "nodes"],
        None,
      )
      .await?;
    // Exercise the inline-image subtree when one is present and the
    // search did not already select a node.
    let node = nodes
      .nodes
      .iter()
      .find(|node| node.kind == "inline_image")
      .or_else(|| nodes.nodes.first())
      .context("Nodes returned an empty list")?;
    let key = target.node.unwrap_or(&node.node_handle);
    ensure!(
      nodes
        .nodes
        .iter()
        .all(|node| safe_segment(&node.node_handle))
        && nodes
          .nodes
          .iter()
          .any(|node| node.node_handle == key),
      "Nodes returned invalid node handles or omitted the searched node"
    );
    let subtree: Value = self
      .json(
        "Node",
        Method::GET,
        &["documents", handle, "nodes", key],
        None,
      )
      .await?;
    let body = ssdf_json(&ssdf)?;
    let expected = sousarc_ssdf::external::nodes(&ssdf, None)
      .map_err(|_| {
      anyhow!("Could not inspect the SSDF nodes")
    })?;
    ensure!(
      nodes.nodes.len() == expected.len()
        && nodes.nodes.iter().zip(&expected).all(
          |(actual, expected)| {
            expected["node_handle"] == actual.node_handle
              && expected["type"] == actual.kind
              && expected["parent"].as_str()
                == actual.parent.as_deref()
          }
        ),
      "Node list differs from the SSDF tree"
    );
    ensure!(
      find_node(&body["doc-root"], key) == Some(&subtree),
      "Node subtree differs from the SSDF document"
    );
    println!(
      "Handle, metadata, SSDF and nodes OK (node_count={})",
      nodes.nodes.len()
    );

    for (format, media_type) in [
      ("markdown", "text/markdown"),
      ("text", "text/plain"),
      ("html", "text/html"),
      ("json", JSON),
    ] {
      let bytes = self
        .request(
          Method::GET,
          &["documents", handle, "export"],
          &[("format", format)],
          media_type,
          None,
        )
        .await
        .with_context(|| format!("Export {format}"))?;
      check_export(format, &bytes, &metadata, &ssdf)?;
      println!("Export {format} OK");
    }
    let bytes = self
      .request(
        Method::GET,
        &["documents", handle, "export"],
        &[
          ("format", "annotated"),
          ("resolution", "source"),
          ("expected_revision", &metadata.revision),
        ],
        JSON,
        None,
      )
      .await
      .context("Export annotated")?;
    check_annotated(&bytes, handle, &metadata.revision, &ssdf)?;
    println!("Export annotated OK");
    Ok(())
  }
}

fn ssdf_response(bytes: &[u8]) -> Result<Document> {
  decode_named(bytes).map_err(|_| {
    anyhow!("SSDF returned invalid named MessagePack")
  })
}

fn ssdf_json(document: &Document) -> Result<Value> {
  serde_json::to_value(document)
    .map_err(|_| anyhow!("Could not inspect the SSDF document"))
}

fn find_node<'a>(
  node: &'a Value,
  key: &str,
) -> Option<&'a Value> {
  let (identity, children) = match node["type"].as_str() {
    Some("table") => (
      &node["header"]["metadata"]["key"],
      &node["body"]["rows"],
    ),
    Some("table_row") => (&node["key"], &node["cols"]),
    Some("section") => (&node["anchor"], &node["children"]),
    Some("dummy") => return None,
    _ => (&node["key"], &node["children"]),
  };
  if identity == key {
    return Some(node);
  }
  children
    .as_array()?
    .iter()
    .find_map(|child| find_node(child, key))
}

fn check_export(
  format: &str,
  body: &[u8],
  metadata: &Metadata,
  ssdf: &Document,
) -> Result<()> {
  if format == "json" {
    let exported: JsonExport =
      json_response(body).context("JSON export")?;
    ensure!(
      &exported.body == ssdf
        && exported.metadata.header.entry
          == metadata.header.entry
        && exported.metadata.revision == metadata.revision,
      "JSON export differs from the metadata or SSDF document"
    );
  } else {
    let text = std::str::from_utf8(body)
      .map_err(|_| anyhow!("{format} export is not UTF-8"))?;
    ensure!(
      !text.trim().is_empty(),
      "{format} export is empty"
    );
    if format == "html" {
      ensure!(
        text.trim_start().starts_with('<'),
        "HTML export has no markup"
      );
    }
  }
  Ok(())
}

fn check_annotated(
  body: &[u8],
  handle: &str,
  revision: &str,
  document: &Document,
) -> Result<()> {
  let actual: Value =
    json_response(body).context("Annotated export")?;
  let view = annotated(
    Some(document),
    Selection::Document,
    AnnotatedOptions::default(),
  )
  .ok()
  .flatten()
  .context("Could not render the annotated document")?;
  let mut expected =
    serde_json::to_value(view).map_err(|_| {
      anyhow!("Could not inspect the annotated document")
    })?;
  expected["handle"] = json!(handle);
  expected["revision"] = json!(revision);
  ensure!(
    actual == expected,
    "Annotated export differs from the selected SSDF revision"
  );
  Ok(())
}

#[derive(Deserialize)]
struct CreatedPage {
  #[serde(flatten)]
  receipt: SaveReceipt,
  document_handle: String,
}

#[derive(Deserialize, PartialEq, Eq)]
struct Reservations {
  temp_ids: Vec<String>,
  expires_at: u64,
}

#[derive(Deserialize, PartialEq, Eq)]
struct NodeEdit {
  revision: String,
  node_keys: BTreeMap<String, String>,
}

const ROOT: &str = "AAAAAAAAAAA";
const INSERTED_TEXT: &str = "External API verification node";

impl Api {
  async fn verify_writes(&self, parent: &str) -> Result<()> {
    let parent_metadata = self
      .metadata(parent)
      .await
      .context("Disposable Page parent")?;
    ensure!(
      matches!(
        parent_metadata.header.entry.kind,
        Kind::Page | Kind::Book
      ),
      "Disposable Page must have a Page or Book parent"
    );
    let request_id = Uuid::now_v7();
    let id = format!(
      "xtask-external-{:016x}",
      request_id.as_u128() as u64
    );
    let title = format!("External API verification {id}");
    let create = json!({
      "parent_handle": parent,
      "request_id": request_id,
      "id": id,
      "title": title,
      "body": {
        "schema_version": 10,
        "doc-root": {
          "type": "section",
          "anchor": ROOT,
          "heading": { "level": 1, "title": title },
          "children": [],
        },
      },
    });
    println!("Creating disposable Page {id}");
    let created: CreatedPage = self
      .json(
        "Create Page",
        Method::POST,
        &["pages"],
        Some(&create),
      )
      .await?;
    let saved = &created.receipt;
    let parent_key = &parent_metadata.header.entry.key;
    ensure!(
      safe_segment(&created.document_handle)
        && created.document_handle != parent
        && canonical_key(&saved.entry.key)
        && saved.entry.kind == Kind::Page
        && saved.entry.key != *parent_key
        && saved.entry.parent.as_ref() == Some(parent_key)
        && saved.entry.id.as_ref() == Some(&id)
        && saved.entry.title == title
        && !saved.revision.is_empty(),
      "Create Page returned an invalid receipt"
    );
    let handle = &created.document_handle;
    let metadata =
      self.metadata(handle).await.context("Created Page")?;
    ensure!(
      metadata.header.entry == saved.entry
        && metadata.revision == saved.revision,
      "Created Page handle and receipt do not match"
    );

    let new_title = format!("{title} (verified)");
    let patch = json!({
      "request_id": Uuid::now_v7(),
      "base_revision": saved.revision,
      "title": new_title,
    });
    let patched: SaveReceipt = self
      .json(
        "Patch Page",
        Method::PATCH,
        &["documents", handle],
        Some(&patch),
      )
      .await?;
    ensure!(
      patched.entry.key == saved.entry.key
        && patched.entry.title == new_title
        && !patched.revision.is_empty()
        && patched.revision != saved.revision,
      "Patch Page returned an invalid receipt"
    );

    let reserve =
      json!({ "request_id": Uuid::now_v7(), "count": 1 });
    let route = ["documents", handle, "node-reservations"];
    let reserved: Reservations = self
      .json(
        "Reserve node",
        Method::POST,
        &route,
        Some(&reserve),
      )
      .await?;
    let [temp] = reserved.temp_ids.as_slice() else {
      bail!(
        "Reserve node did not return exactly one temporary ID"
      );
    };
    ensure!(
      !temp.is_empty() && reserved.expires_at > 0,
      "Invalid node reservation"
    );
    let replayed: Reservations = self
      .json(
        "Replay node reservation",
        Method::POST,
        &route,
        Some(&reserve),
      )
      .await?;
    ensure!(
      replayed == reserved,
      "Replaying the reservation changed its receipt"
    );

    let insert = json!({
      "request_id": Uuid::now_v7(),
      "base_revision": patched.revision,
      "operations": [{
        "op": "insert",
        "target": ROOT,
        "position": "last_child",
        "node": {
          "type": "paragraph",
          "key": temp,
          "children": [{ "type": "text", "text": INSERTED_TEXT }],
        },
      }],
    });
    let route = ["documents", handle, "nodes"];
    let edited: NodeEdit = self
      .json("Insert node", Method::PATCH, &route, Some(&insert))
      .await?;
    let key = edited
      .node_keys
      .get(temp)
      .context("Insert node returned no permanent key")?;
    ensure!(
      !edited.revision.is_empty()
        && edited.revision != patched.revision
        && edited.node_keys.len() == 1
        && safe_segment(key)
        && key != temp
        && key != ROOT,
      "Insert node returned an invalid revision or permanent key"
    );
    let replayed: NodeEdit = self
      .json(
        "Replay node insert",
        Method::PATCH,
        &route,
        Some(&insert),
      )
      .await?;
    ensure!(
      replayed == edited,
      "Replaying the insert changed its receipt"
    );

    let metadata = self.metadata(handle).await?;
    ensure!(
      metadata.header.entry == patched.entry
        && metadata.revision == edited.revision,
      "Page metadata does not match the final write receipts"
    );
    let document = ssdf_json(&self.ssdf(handle).await?)?;
    check_inserted_node(&document, key)?;
    println!(
      "Page create, patch, reserve, insert and replay OK"
    );
    Ok(())
  }
}

fn check_inserted_node(
  document: &Value,
  key: &str,
) -> Result<()> {
  let children = document["doc-root"]["children"]
    .as_array()
    .context("Written SSDF document has no children array")?;
  ensure!(
    matches!(children.as_slice(), [node] if
      node["key"] == key
        && node["type"] == "paragraph"
        && node["children"][0]["text"] == INSERTED_TEXT),
    "Written SSDF document does not contain exactly the inserted node"
  );
  Ok(())
}

#[cfg(test)]
mod tests;
