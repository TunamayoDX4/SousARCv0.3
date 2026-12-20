use super::Change;
use similar::{Algorithm, ChangeTag, utils::diff_graphemes};

// A scalar count bounds the number of graphemes from above. Charge
// worst-case quadratic work across the entire preview, even for ASCII.
pub(super) const BUDGET: usize = 8 * 1024 * 1024;
const MAX_CHARS: usize = 2048;
pub(super) const MAX_BYTES: usize = 4 * MAX_CHARS;

pub(super) fn changes(
  current: &str,
  incoming: &str,
  budget: &mut usize,
) -> Vec<Change> {
  if current.len() + incoming.len() > MAX_BYTES
    || current == incoming
  {
    return vec![];
  }
  let size = current.chars().count() + incoming.chars().count();
  if size > MAX_CHARS || size * size > *budget {
    return vec![];
  }
  *budget -= size * size;
  diff_graphemes(Algorithm::Myers, current, incoming)
    .into_iter()
    .map(|(tag, text)| Change {
      kind: match tag {
        ChangeTag::Equal => "equal",
        ChangeTag::Delete => "delete",
        ChangeTag::Insert => "insert",
      },
      text: text.into(),
    })
    .collect()
}
