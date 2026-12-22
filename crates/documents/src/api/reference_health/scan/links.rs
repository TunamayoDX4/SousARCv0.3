//! Only link sites are ordered. An anchor index is shared by every link
//! to the same destination in one authored root, including self-links.
use super::{
  Catalog, Category, Document, HashMap, HashSet, HealthIssue,
  Input, Issue, Item, Location, Page, Result, Scan, Uuid,
  resolution, spawn_blocking,
};
use anyhow::Context;

struct Link {
  anchor: String,
  key: String,
  document: Uuid,
  target: Option<String>,
}

#[derive(Default)]
pub(super) struct Links {
  sites: Vec<Link>,
  needed: HashSet<Uuid>,
  anchors: HashMap<Uuid, Result<HashSet<String>, Issue>>,
}

impl Links {
  pub(super) fn new(root: Uuid, body: &Document) -> Self {
    let mut links = Self::default();
    body.visit_body_internal_links(
      |anchor, key, document, target| {
        if target.is_some() {
          links.needed.insert(document);
        }
        links.sites.push(Link {
          anchor,
          key,
          document,
          target,
        });
      },
    );
    if links.needed.remove(&root) {
      links.anchors.insert(root, Ok(body.link_anchors()));
    }
    links
  }

  // A reference may already have fetched this same authorized document.
  pub(super) fn remember(&mut self, key: Uuid, input: &Input) {
    if self.needed.remove(&key) {
      self.anchors.insert(key, anchors(input));
    }
  }

  pub(super) async fn inspect(
    mut self,
    scan: &mut Scan<'_>,
    root: Uuid,
    page: &mut Page,
  ) -> Result<bool> {
    let mut complete = true;
    let mut documents = HashMap::from([(root, None)]);
    for Link {
      anchor,
      key,
      document,
      target,
    } in self.sites
    {
      // The saved link syntax accepts UUIDs, but only canonical v7
      // document keys can be opened (as for the ordinary link index).
      if document.get_version_num() != 7
        || document.get_variant() != uuid::Variant::RFC4122
      {
        report_invalid(page, scan.catalog, root, anchor, key);
        continue;
      }
      let issue = if let Some(target) = target {
        // Use source order, never hash iteration, to spend the remaining
        // Book allowance. These are terminal reads, not recursive links.
        if self.needed.remove(&document) {
          let input =
            scan.input(document, resolution::MAX_BYTES).await?;
          let index = if matches!(input, Input::Visible(_)) {
            spawn_blocking(move || anchors(&input))
              .await
              .context("collect link anchors")?
          } else {
            anchors(&input)
          };
          self.anchors.insert(document, index);
        }
        match &self.anchors[&document] {
          Ok(keys) if keys.contains(&target) => continue,
          Ok(_) => Issue::MissingTarget,
          Err(issue) => *issue,
        }
      } else {
        // A document does not require a body. Charge its first catalog
        // visit even when the target is unavailable, without fetching it.
        let issue =
          documents.entry(document).or_insert_with(|| {
            if !matches!(
              self.anchors.get(&document),
              Some(Ok(_) | Err(Issue::Unavailable))
            ) && !scan.visit()
            {
              Some(Issue::Limit)
            } else if scan.catalog.entry(document).is_none() {
              Some(Issue::Unavailable)
            } else {
              None
            }
          });
        let Some(issue) = *issue else { continue };
        issue
      };
      let (category, message) = match issue {
        Issue::MissingTarget => (
          Category::Broken,
          "リンク先の節または表が見つかりません",
        ),
        Issue::Limit => (
          Category::Unchecked,
          "検査上限のためリンク先を確認できません",
        ),
        _ => (Category::Unchecked, "リンク先を確認できません"),
      };
      if matches!(category, Category::Unchecked) {
        complete = false;
      }
      page.push(|| Item {
        location: Location::new(scan.catalog, root, anchor),
        key,
        kind: "link",
        category,
        issue: HealthIssue::Reference(issue),
        message,
        source: None,
      });
    }
    Ok(complete)
  }
}

fn anchors(input: &Input) -> Result<HashSet<String>, Issue> {
  match input {
    Input::Visible(source) => Ok(
      source
        .body
        .as_ref()
        .map(|doc| doc.link_anchors())
        .unwrap_or_default(),
    ),
    Input::Limited => Err(Issue::Limit),
    Input::Unavailable | Input::Malformed(_) => {
      Err(Issue::Unavailable)
    }
  }
}

pub(super) fn report_invalid(
  page: &mut Page,
  catalog: &Catalog,
  root: Uuid,
  anchor: String,
  key: String,
) {
  page.push(|| Item {
    location: Location::new(catalog, root, anchor),
    key,
    kind: "link",
    category: Category::Broken,
    issue: HealthIssue::InvalidLink,
    message: "内部リンクの形式が正しくありません",
    source: None,
  });
}
