//! One paragraph per real owner. Retain borrowed cells until the complete
//! list, including its structural overhead, fits the shared output budget.
use super::{
  Axis, Block, Bounds, Check, Inline, Kind, ListItem,
  MAX_BYTES, Run, SIZE, Value, encoded_size,
};

fn item(children: Vec<Inline>) -> ListItem {
  ListItem::ListItem {
    key: None,
    children: vec![Block::Paragraph {
      key: None,
      children,
    }],
  }
}

pub(super) fn blocks(items: &[Value<'_>]) -> Vec<Block> {
  vec![Block::List {
    key: None,
    ordered: false,
    children: items.iter().map(|v| item(v.inlines())).collect(),
  }]
}

impl<'a> Run<'a> {
  pub(super) fn list(
    &mut self,
    bounds: Bounds,
    depth: &mut usize,
  ) -> Check<Value<'a>> {
    let mut items = Vec::new();
    let mut bytes = encoded_size(&blocks(&[]));
    // Replace the empty paragraph's [] with the measured inline array.
    let wrapper = encoded_size(&item(Vec::new())) - 2;
    let mut row = bounds.top;
    while row < bounds.bottom {
      let grid = &self.tables[&bounds.table];
      let slot =
        grid.data(row, bounds.left, &mut self.budget)?;
      row = grid.index(slot, Axis::Row) + slot.height;
      let value = self
        .dependency(slot, depth)?
        .extract(Kind::Inline, &mut self.budget)?;
      bytes += wrapper
        + value.inline_size(&mut self.budget)?
        + usize::from(!items.is_empty());
      if bytes > MAX_BYTES {
        return Err(SIZE.into());
      }
      items.push(value);
    }
    Ok(Value::List {
      items: items.into(),
      bytes,
    })
  }
}
