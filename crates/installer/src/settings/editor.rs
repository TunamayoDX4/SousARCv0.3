use super::{
  Decision, Field, Form, Kind, Review, Revision, State, Tab,
};
use crate::display::{self, InputPolicy, env_character};
use crate::tui::{
  self, View, moved_index,
  scroll::{Scroll, width, wrap_rows},
};
use ratatui::{
  Frame,
  crossterm::event::{Event, KeyCode, KeyEvent, KeyEventKind},
  layout::Rect,
  style::{Color, Style, Stylize},
  text::Line,
  widgets::Paragraph,
};
use std::{
  cell::Cell,
  net::{IpAddr, SocketAddr},
};
use tui_input::Input;

type Validate = fn(&[Revision]) -> anyhow::Result<()>;

pub(crate) struct Editor<'a> {
  form: &'a mut dyn Form,
  title: &'a str,
  validate: Validate,
  tab: Tab,
  selected: Option<String>,
  list_offset: Cell<usize>,
  discard_offset: Cell<usize>,
  dirty: bool,
  screen: Screen,
  notice: Option<Notice>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Confirmation {
  Cancel,
  Proceed,
}

impl Confirmation {
  const OPTIONS: [Self; 2] = [Self::Cancel, Self::Proceed];

  fn label(self, proceed: &str) -> String {
    match self {
      Self::Cancel => "編集に戻る",
      Self::Proceed => proceed,
    }
    .to_owned()
  }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Resolution {
  Authority,
  Content,
  Custom,
}

impl Resolution {
  const OPTIONS: [Self; 3] =
    [Self::Authority, Self::Content, Self::Custom];
}

enum Screen {
  List,
  Edit(Box<EditField>),
  Discard(Confirmation),
  Review {
    review: Review,
    deletion_pending: bool,
    scroll: Scroll,
  },
}

struct Notice {
  title: &'static str,
  details: String,
  error: bool,
  scroll: Scroll,
}

impl<'a> Editor<'a> {
  pub(crate) fn new(
    form: &'a mut dyn Form,
    title: &'a str,
    validate: Validate,
  ) -> Self {
    let warnings = form.warnings();
    let notice = (!warnings.is_empty()).then(|| Notice {
      title: "読み込み時の警告",
      details: warnings.join("\n\n"),
      error: false,
      scroll: Scroll::default(),
    });
    let tab =
      form.tabs().first().copied().unwrap_or(Tab::Common);
    let selected = Self::initial_selection(form, tab);
    Self {
      form,
      title,
      validate,
      tab,
      selected,
      list_offset: Cell::new(0),
      discard_offset: Cell::new(0),
      dirty: false,
      screen: Screen::List,
      notice,
    }
  }

  fn initial_selection(
    form: &dyn Form,
    tab: Tab,
  ) -> Option<String> {
    form
      .fields(tab)
      .into_iter()
      .find(|field| !matches!(field.kind, Kind::Remove))
      .map(|field| field.key)
  }

  fn current(&self, fields: &[Field]) -> Option<usize> {
    let selected = self.selected.as_ref()?;
    fields.iter().position(|field| field.key == *selected)
  }

  fn error(&mut self, title: &'static str, details: String) {
    self.notice = Some(Notice {
      title,
      details,
      error: true,
      scroll: Scroll::default(),
    });
  }

  fn review(&mut self) {
    match self.form.review().and_then(|review| {
      (self.validate)(&review.files)?;
      Ok(review)
    }) {
      Ok(review) => {
        self.screen = Screen::Review {
          deletion_pending: !review.deletions.is_empty(),
          review,
          scroll: Scroll::default(),
        };
      }
      Err(error) => {
        self.error(
          "設定を検証できませんでした",
          crate::diagnostic::Diagnostic::new(
            crate::diagnostic::Stage::Settings,
            &error,
          )
          .to_string(),
        );
      }
    }
  }

  fn submit(&mut self, value: &str) {
    let Screen::Edit(edit) = &self.screen else {
      return;
    };
    let field = &edit.field;
    // Required and invalid candidates still need an explicit confirmation.
    if matches!(field.state, State::Stored | State::Defaulted)
      && !matches!(field.kind, Kind::Remove)
      && field.value == value
    {
      self.screen = Screen::List;
      return;
    }
    match self.form.set(self.tab, &field.key, value) {
      Ok(()) => {
        self.dirty = true;
        self.screen = Screen::List;
        let fields = self.form.fields(self.tab);
        if self.current(&fields).is_none() {
          // Removing a storage must never put the cursor on another removal.
          self.selected = fields
            .iter()
            .find(|f| f.key == "images.storages")
            .map(|f| f.key.clone())
            .or_else(|| {
              Self::initial_selection(self.form, self.tab)
            });
        }
      }
      Err(error) => {
        self.error(
          "項目を確定できませんでした",
          crate::diagnostic::Diagnostic::new(
            crate::diagnostic::Stage::Settings,
            &error,
          )
          .to_string(),
        );
      }
    }
  }

  fn list_key(&mut self, key: KeyEvent) -> Option<Decision> {
    let fields = self.form.fields(self.tab);
    let current = self.current(&fields);
    let press = key.kind == KeyEventKind::Press;
    match key.code {
      KeyCode::Up
      | KeyCode::Down
      | KeyCode::Home
      | KeyCode::End
      | KeyCode::PageUp
      | KeyCode::PageDown => {
        let index = moved_index(
          current.unwrap_or_default(),
          fields.len(),
          key.code,
        );
        self.selected =
          fields.get(index).map(|field| field.key.clone());
      }
      KeyCode::Tab | KeyCode::BackTab if press => {
        let tabs = self.form.tabs();
        if let Some(index) =
          tabs.iter().position(|tab| *tab == self.tab)
        {
          let delta = if key.code == KeyCode::BackTab {
            tabs.len() - 1
          } else {
            1
          };
          self.tab = tabs[(index + delta) % tabs.len()];
          self.selected =
            Self::initial_selection(self.form, self.tab);
          self.list_offset.set(0);
        }
      }
      KeyCode::Enter if press => {
        if let Some(field) = current
          .and_then(|index| fields.into_iter().nth(index))
        {
          self.screen =
            Screen::Edit(Box::new(EditField::new(field)));
        }
      }
      KeyCode::Esc if press => {
        if self.dirty {
          self.screen = Screen::Discard(Confirmation::Cancel);
          self.discard_offset.set(0);
        } else {
          return Some(Decision::Back);
        }
      }
      KeyCode::Char('s' | 'S')
        if press && tui::control(key) =>
      {
        self.review()
      }
      KeyCode::Char('?') | KeyCode::F(1) if press => {
        let mut details = String::new();
        if let Some(field) =
          current.and_then(|index| fields.get(index))
        {
          details.push_str(&format!(
            "{}\n{}\n{}\n\n",
            field.label,
            field.display_key(),
            field.hint
          ));
        }
        details.push_str("↑ ↓ 項目の選択\nHome / End 最初・最後の項目\nPageUp / PageDown 5 項目ずつ移動\nTab / Shift+Tab 設定の切替\nEnter 項目の編集・確定\nCtrl+S 検証・変更内容の確認\nEsc 戻る（未保存の編集は破棄確認）\nCtrl+C 中止");
        self.notice = Some(Notice {
          title: "ヘルプ",
          details,
          error: false,
          scroll: Scroll::default(),
        });
      }
      _ => {}
    }
    None
  }

  fn draw_list(&self, frame: &mut Frame<'_>) {
    let tabs = self.form.tabs();
    let tab_names = tabs
      .iter()
      .map(|&tab| {
        let label = tab.label();
        if tab == self.tab {
          format!("[{label}]")
        } else {
          label.to_owned()
        }
      })
      .collect::<Vec<_>>()
      .join("  ");
    let section =
      if width(&tab_names) <= usize::from(frame.area().width) {
        tab_names
      } else if let Some(index) =
        tabs.iter().position(|&tab| tab == self.tab)
      {
        format!(
          "[{}]  {}/{}",
          self.tab.label(),
          index + 1,
          tabs.len()
        )
      } else {
        "設定項目なし".to_owned()
      };
    let body = page(
      frame,
      self.title,
      &section,
      "↑↓ 選択  Tab 切替  Enter 編集\nCtrl+S 確認  Esc 戻る  ? ヘルプ",
    );
    let fields = self.form.fields(self.tab);
    let Some(current) = self.current(&fields) else {
      frame.render_widget(
        Paragraph::new("設定項目がありません。"),
        body,
      );
      return;
    };
    let help =
      wrap_rows(fields[current].hint, usize::from(body.width));
    let help_height = if body.height >= 5 {
      help.len().min(2) as u16
    } else {
      0
    };
    let list_area = Rect {
      height: body.height - help_height,
      ..body
    };
    let help_area = Rect {
      y: list_area.bottom(),
      height: help_height,
      ..body
    };
    frame.render_widget(
      Paragraph::new(
        help.into_iter().map(Line::from).collect::<Vec<_>>(),
      )
      .gray(),
      help_area,
    );

    let cols = usize::from(list_area.width);
    let label_width = fields
      .iter()
      .map(|field| width(&field.label))
      .max()
      .unwrap_or(0);
    let aligned = label_width + 14 <= cols;
    let mut rows = Vec::new();
    let mut selected_range = 0..0;
    let mut group = None;
    for (index, field) in fields.iter().enumerate() {
      let group_start = rows.len();
      if group != Some(field.group) {
        rows.extend(
          wrap_rows(&format!("■{}■", field.group), cols)
            .into_iter()
            .map(|line| Line::from(line).cyan().bold()),
        );
        group = Some(field.group);
      }
      let start = rows.len();
      let selected = index == current;
      let value = display_value(field);
      let prefix = if selected { "› " } else { "  " };
      let field_rows = if aligned {
        let indent = label_width + 4;
        let mut lines =
          wrap_rows(&value, cols - indent).into_iter();
        let padding =
          " ".repeat(label_width - width(&field.label) + 2);
        let mut result = vec![format!(
          "{prefix}{}{padding}{}",
          field.label,
          lines.next().unwrap_or_default()
        )];
        result.extend(
          lines.map(|line| {
            format!("{}{line}", " ".repeat(indent))
          }),
        );
        result
      } else {
        let mut lines =
          wrap_rows(&format!("{prefix}{}", field.label), cols);
        lines.extend(wrap_rows(&format!("    {value}"), cols));
        lines
      };
      let style = if selected {
        Style::new().fg(Color::Black).bg(Color::Cyan).bold()
      } else {
        Style::new()
      };
      rows.extend(
        field_rows
          .into_iter()
          .map(|line| Line::from(line).style(style)),
      );
      if selected {
        let start = if rows.len() - group_start
          <= usize::from(list_area.height)
        {
          group_start
        } else {
          start
        };
        selected_range = start..rows.len();
      }
    }
    draw_selection(
      frame,
      list_area,
      rows,
      selected_range,
      &self.list_offset,
    );
  }
}

impl View for Editor<'_> {
  type Output = Decision;

  fn draw(&self, frame: &mut Frame<'_>) {
    if let Some(notice) = &self.notice {
      let body = page(
        frame,
        self.title,
        notice.title,
        "Enter / Esc 戻る  ↑↓ スクロール",
      );
      notice.scroll.draw(
        frame,
        body,
        &notice.details,
        if notice.error {
          Color::LightRed
        } else {
          Color::Yellow
        },
      );
      return;
    }
    match &self.screen {
      Screen::List => self.draw_list(frame),
      Screen::Edit(edit) => edit.draw(frame, self.title),
      Screen::Discard(selected) => {
        let body = page(
          frame,
          self.title,
          "未保存の編集を破棄しますか？",
          "↑↓ 選択  Enter 確定  Esc 編集に戻る",
        );
        draw_options(
          frame,
          body,
          &Confirmation::OPTIONS,
          selected,
          &self.discard_offset,
          |choice| choice.label("破棄して戻る"),
        );
      }
      Screen::Review {
        review,
        deletion_pending,
        scroll,
      } => {
        let (section, controls, text) = if *deletion_pending {
          (
            "未知キーの削除に同意しますか？",
            "Enter 削除に同意  Esc 編集に戻る  ↑↓ スクロール",
            format!(
              "以下のキーを設定から削除します。\n\n{}",
              review.deletions.join("\n")
            ),
          )
        } else {
          (
            "変更と保存先の確認",
            "Enter 実行  Esc 編集に戻る  ↑↓ スクロール",
            review_text(review),
          )
        };
        let body = page(frame, self.title, section, controls);
        scroll.draw(frame, body, &text, Color::Reset);
      }
    }
  }

  fn event(&mut self, event: Event) -> Option<Decision> {
    let key = match event {
      Event::Key(key) if key.kind != KeyEventKind::Release => {
        key
      }
      Event::Paste(text) if self.notice.is_none() => {
        if let Screen::Edit(edit) = &mut self.screen
          && let Err(message) = edit.paste(&text)
        {
          self.error(
            "貼り付けできませんでした",
            message.to_owned(),
          );
        }
        return None;
      }
      _ => return None,
    };
    let press = key.kind == KeyEventKind::Press;
    if press
      && tui::control(key)
      && matches!(key.code, KeyCode::Char('c' | 'C'))
    {
      return Some(Decision::Cancel);
    }
    if let Some(notice) = &mut self.notice {
      if press
        && matches!(key.code, KeyCode::Enter | KeyCode::Esc)
      {
        self.notice = None;
      } else {
        notice.scroll.key(key.code);
      }
      return None;
    }
    match &mut self.screen {
      Screen::List => return self.list_key(key),
      Screen::Edit(edit) => {
        if press
          && (key.code == KeyCode::Esc
            || (key.code == KeyCode::Enter
              && matches!(
                edit.mode,
                Mode::Remove(Confirmation::Cancel)
                  | Mode::Retained
              )))
        {
          self.screen = Screen::List;
        } else {
          match edit.key(key) {
            Ok(Some(value)) => self.submit(&value),
            Ok(None) => {}
            Err(message) => self.error(
              "入力を確認してください",
              message.to_owned(),
            ),
          }
        }
      }
      Screen::Discard(selected) => match key.code {
        KeyCode::Esc if press => self.screen = Screen::List,
        KeyCode::Enter if press => {
          if *selected == Confirmation::Proceed {
            return Some(Decision::Back);
          }
          self.screen = Screen::List;
        }
        _ => move_choice(
          selected,
          &Confirmation::OPTIONS,
          key.code,
        ),
      },
      Screen::Review {
        deletion_pending,
        scroll,
        ..
      } => match key.code {
        KeyCode::Esc if press => self.screen = Screen::List,
        KeyCode::Enter if press => {
          if *deletion_pending {
            *deletion_pending = false;
            *scroll = Scroll::default();
          } else if let Screen::Review { review, .. } =
            std::mem::replace(&mut self.screen, Screen::List)
          {
            return Some(Decision::Accept(review.files));
          }
        }
        _ => scroll.key(key.code),
      },
    }
    None
  }
}

fn review_text(review: &Review) -> String {
  let changes = if review.changes.is_empty() {
    "変更項目なし".to_owned()
  } else {
    review.changes.join("\n")
  };
  let mut text = format!("■変更項目■\n{changes}");
  if let [file] = review.files.as_slice() {
    text.push_str("\n\n未確認  ");
    text.push_str(super::public_url_guidance(file.source.role));
  }
  text.push_str("\n\n■保存先■");
  for file in &review.files {
    let status = if file.source.original.is_none() {
      "新規"
    } else if file.changed() {
      "変更"
    } else {
      "変更なし"
    };
    text.push_str(&format!(
      "\n{}  [{status}]",
      file.source.role.name()
    ));
  }
  if !review.deletions.is_empty() {
    text.push_str("\n\n■同意済みの削除キー■\n");
    text.push_str(&review.deletions.join("\n"));
  }
  text
}

fn boolean_label(value: &str) -> &str {
  match value {
    "true" => "ENABLED",
    "false" => "DISABLED",
    value => value,
  }
}

impl Kind {
  fn input_policy(&self) -> InputPolicy {
    match self {
      Self::Url { .. } => InputPolicy::Url,
      _ => InputPolicy::Text,
    }
  }

  fn confirmable(&self, value: &str) -> bool {
    (matches!(self, Self::Url { optional: true })
      && value.is_empty())
      || self.input_policy().confirmable(value)
  }
}

// A placeholder is never an input string. It borrows the original value,
// which stays in the field and in the TOML until an explicit replacement.
enum Presentation<'a> {
  Retained(&'a str),
  Empty,
  Visible(&'a str),
}

impl<'a> Presentation<'a> {
  fn new(kind: &Kind, value: &'a str) -> Self {
    let visible = match kind {
      Kind::Text | Kind::Url { .. } => kind.confirmable(value),
      Kind::Environment => display::visible_env(value),
      _ => display::visible_text(value),
    };
    if !visible {
      Self::Retained(value)
    } else if value.is_empty() {
      Self::Empty
    } else {
      Self::Visible(value)
    }
  }

  fn label(&self) -> &str {
    match self {
      Self::Retained(_) => "（元の値を保持）",
      Self::Empty => "（空欄）",
      Self::Visible(value) => value,
    }
  }

  fn original(&self) -> &'a str {
    match self {
      Self::Visible(value) | Self::Retained(value) => value,
      Self::Empty => "",
    }
  }
}

fn display_value(field: &Field) -> String {
  let state = match &field.state {
    State::Stored => "",
    State::Defaulted => " [既定値]",
    State::Required => " [要確定]",
    State::Invalid => " [要修正]",
    State::Conflict { .. } => {
      return "不一致 [要解決]".to_owned();
    }
  };
  let mut value = format_value(field, &field.value);
  value.push_str(state);
  value
}

fn format_value(field: &Field, value: &str) -> String {
  let shown = Presentation::new(&field.kind, value);
  match (&field.kind, &shown) {
    (Kind::Remove, _) => "削除候補".to_owned(),
    (Kind::StorageChoice { labels, .. }, _) => {
      if let Some(alias) = labels.aliases.get(value) {
        let state = if labels.initial.as_deref() == Some(value)
        {
          "元の値を保持"
        } else {
          "変更済み"
        };
        format!("{alias}[{state}]")
      } else {
        labels.label(value).to_owned()
      }
    }
    (Kind::Number(unit), Presentation::Visible(value)) => {
      format!("{value} {unit}")
    }
    (Kind::Boolean, Presentation::Visible(value)) => {
      format!("[{}]", boolean_label(value))
    }
    _ => shown.label().to_owned(),
  }
}

struct EditField {
  field: Field,
  mode: Mode,
  offset: Cell<usize>,
}

enum Mode {
  Retained,
  Input(Input),
  Socket {
    ip: Input,
    port: Input,
    port_active: bool,
  },
  Choices {
    values: Vec<String>,
    selected: String,
  },
  Conflict(Resolution),
  Remove(Confirmation),
}

impl EditField {
  fn new(field: Field) -> Self {
    let mode = if matches!(field.state, State::Conflict { .. })
    {
      Mode::Conflict(Resolution::Authority)
    } else {
      Self::ordinary(&field, &field.value)
    };
    Self {
      field,
      mode,
      offset: Cell::new(0),
    }
  }

  fn ordinary(field: &Field, value: &str) -> Mode {
    let shown = Presentation::new(&field.kind, value);
    match &field.kind {
      Kind::Text
      | Kind::Url { .. }
      | Kind::Environment
      | Kind::Number(_) => match shown {
        Presentation::Retained(_) => Mode::Retained,
        _ => Mode::Input(Input::from(value)),
      },
      Kind::Socket => {
        let (ip, port) = socket_parts(value);
        Mode::Socket {
          ip: Input::from(ip),
          port: Input::from(port),
          port_active: false,
        }
      }
      Kind::Boolean
      | Kind::Choice(_)
      | Kind::StorageChoice { .. } => {
        let values = match &field.kind {
          Kind::Choice(values)
          | Kind::StorageChoice { values, .. } => {
            values.clone()
          }
          _ => vec!["true".to_owned(), "false".to_owned()],
        };
        Mode::Choices {
          values,
          selected: shown.original().to_owned(),
        }
      }
      Kind::Remove => Mode::Remove(Confirmation::Cancel),
    }
  }

  fn input(&mut self) -> Option<&mut Input> {
    match &mut self.mode {
      Mode::Input(input) => Some(input),
      Mode::Socket {
        ip,
        port,
        port_active,
      } => Some(if *port_active { port } else { ip }),
      _ => None,
    }
  }

  fn paste(&mut self, text: &str) -> Result<(), &'static str> {
    let policy = self.field.kind.input_policy();
    let text = match policy {
      InputPolicy::Text => text.trim_end_matches(['\r', '\n']),
      InputPolicy::Url => text,
    };
    if text.is_empty() {
      return Ok(());
    }
    if matches!(self.field.kind, Kind::Environment)
      && !display::visible_env(text)
    {
      return Err(
        "認証情報の代わりに環境変数の名前を貼り付けてください。",
      );
    }
    let mut replacement = Input::default();
    let retained = matches!(self.mode, Mode::Retained);
    let input = if retained {
      &mut replacement
    } else if let Some(input) = self.input() {
      input
    } else {
      return Ok(());
    };
    if !tui::paste_with_policy(input, text, policy) {
      return Err(match policy {
        InputPolicy::Text => {
          "1 行の値を入力してください。認証情報や PEM 本文は貼り付けられません。"
        }
        InputPolicy::Url => tui::INVALID_URL,
      });
    }
    if retained {
      self.mode = Mode::Input(replacement);
    }
    Ok(())
  }

  fn key(
    &mut self,
    key: KeyEvent,
  ) -> Result<Option<String>, &'static str> {
    let press = key.kind == KeyEventKind::Press;
    let enter = press && key.code == KeyCode::Enter;
    let policy = self.field.kind.input_policy();
    match &mut self.mode {
      Mode::Input(input) if enter => {
        if !self.field.kind.confirmable(input.value()) {
          return Err(tui::INVALID_INPUT);
        }
        return Ok(Some(input.value().to_owned()));
      }
      Mode::Socket {
        ip,
        port,
        port_active,
      } => {
        if press
          && matches!(key.code, KeyCode::Tab | KeyCode::BackTab)
        {
          *port_active = !*port_active;
          return Ok(None);
        }
        if enter {
          let address = parse_socket(ip.value(), 0).ok_or_else(|| {
            *port_active = false;
            "IP アドレスを IPv4 または IPv6 で入力してください。"
          })?;
          if !*port_active {
            *port_active = true;
            return Ok(None);
          }
          let port = port.value().parse::<u16>().map_err(|_| "ポート番号を 0～65535 の整数で入力してください。")?;
          let mut address = address;
          address.set_port(port);
          return Ok(Some(address.to_string()));
        }
      }
      Mode::Choices { values, selected } => {
        move_choice(selected, values, key.code);
        if enter {
          if !values.contains(selected) {
            return Err("選択肢を選び直してください。");
          }
          return Ok(Some(selected.clone()));
        }
      }
      Mode::Conflict(selected) => {
        move_choice(selected, &Resolution::OPTIONS, key.code);
        if enter {
          let State::Conflict { authority, content } =
            &self.field.state
          else {
            unreachable!()
          };
          match selected {
            Resolution::Authority => {
              return Ok(Some(authority.clone()));
            }
            Resolution::Content => {
              return Ok(Some(content.clone()));
            }
            Resolution::Custom => {
              self.mode =
                Self::ordinary(&self.field, authority);
              self.offset.set(0);
            }
          }
        }
      }
      Mode::Remove(selected) => {
        move_choice(selected, &Confirmation::OPTIONS, key.code);
        if enter && *selected == Confirmation::Proceed {
          return Ok(Some("remove".to_owned()));
        }
      }
      _ => {}
    }
    if let KeyCode::Char(ch) = key.code
      && matches!(self.field.kind, Kind::Environment)
      && !tui::control(key)
      && !env_character(ch)
    {
      return Err(
        "環境変数名には文字、数字、下線、ハイフン、ピリオドを使用してください。",
      );
    }
    if matches!(self.mode, Mode::Retained) {
      if press && matches!(key.code, KeyCode::Char(_)) {
        let mut replacement = Input::default();
        if tui::edit_with_policy(&mut replacement, key, policy)?
        {
          self.mode = Mode::Input(replacement);
        }
      }
      return Ok(None);
    }
    if let Some(input) = self.input() {
      tui::edit_with_policy(input, key, policy)?;
    }
    // Erasing a tentative replacement restores the placeholder. Ctrl+U
    // remains the explicit way to remove a previously hidden value.
    if matches!(key.code, KeyCode::Backspace | KeyCode::Delete)
      && matches!(&self.mode, Mode::Input(input) if input.value().is_empty())
      && matches!(
        Presentation::new(&self.field.kind, &self.field.value),
        Presentation::Retained(_)
      )
    {
      self.mode = Mode::Retained;
    }
    Ok(None)
  }

  fn draw(&self, frame: &mut Frame<'_>, title: &str) {
    let section = match self.field.kind {
      Kind::Number(unit) => {
        format!("{}  ({unit})", self.field.label)
      }
      _ => self.field.label.clone(),
    };
    let controls = match self.mode {
      Mode::Retained => {
        "Enter 保持  文字入力で置換  Ctrl+U 消去  Esc 取消"
      }
      Mode::Input(_) => "Enter 確定  Ctrl+U 消去  Esc 取消",
      Mode::Socket { .. } => {
        "Tab 欄切替  Enter 次へ/確定  Ctrl+U 消去  Esc 取消"
      }
      _ => "↑↓ 選択  Enter 確定  Esc 取消",
    };
    let body = page(frame, title, &section, controls);
    match &self.mode {
      Mode::Retained | Mode::Input(_) => {
        if let Mode::Input(input) = &self.mode {
          tui::draw_input_with_policy(
            frame,
            body,
            input,
            self.field.kind.input_policy(),
          );
        } else {
          let shown = Presentation::new(
            &self.field.kind,
            &self.field.value,
          );
          frame.render_widget(
            Paragraph::new(shown.label()).yellow(),
            body,
          );
        }
        let hint_area = Rect {
          y: body.y + body.height.min(3),
          height: body.height.saturating_sub(3),
          ..body
        };
        frame.render_widget(
          Paragraph::new(self.field.hint)
            .wrap(ratatui::widgets::Wrap { trim: false })
            .gray(),
          hint_area,
        );
      }
      Mode::Socket {
        ip,
        port,
        port_active,
      } => {
        if body.height >= 8 {
          let ip_area = socket_area(
            frame,
            body,
            "IP アドレス (IPv4 / IPv6)",
            0,
            !port_active,
          );
          let port_area = socket_area(
            frame,
            body,
            "ポート番号",
            4,
            *port_active,
          );
          // Draw the focused input last so its cursor wins.
          if *port_active {
            tui::draw_input(frame, ip_area, ip);
            tui::draw_input(frame, port_area, port);
          } else {
            tui::draw_input(frame, port_area, port);
            tui::draw_input(frame, ip_area, ip);
          }
        } else {
          let (label, input) = if *port_active {
            ("ポート番号", port)
          } else {
            ("IP アドレス (IPv4 / IPv6)", ip)
          };
          let area = socket_area(frame, body, label, 0, true);
          tui::draw_input(frame, area, input);
        }
      }
      Mode::Choices { values, selected } => draw_options(
        frame,
        body,
        values,
        selected,
        &self.offset,
        |value| match self.field.kind {
          Kind::Boolean => boolean_label(value).to_owned(),
          _ if value == &self.field.value => {
            format_value(&self.field, value)
          }
          Kind::StorageChoice { ref labels, .. } => {
            labels.label(value).to_owned()
          }
          _ => display::label(value).to_owned(),
        },
      ),
      Mode::Remove(selected) => draw_options(
        frame,
        body,
        &Confirmation::OPTIONS,
        selected,
        &self.offset,
        |choice| choice.label("このキーを削除候補にする"),
      ),
      Mode::Conflict(selected) => {
        let State::Conflict { authority, content } =
          &self.field.state
        else {
          unreachable!()
        };
        draw_options(
          frame,
          body,
          &Resolution::OPTIONS,
          selected,
          &self.offset,
          |choice| match choice {
            Resolution::Authority => format!(
              "権威の値を採用  {}",
              format_value(&self.field, authority)
            ),
            Resolution::Content => format!(
              "コンテンツの値を採用  {}",
              format_value(&self.field, content)
            ),
            Resolution::Custom => "任意の値を入力".to_owned(),
          },
        );
      }
    }
  }
}

fn socket_parts(value: &str) -> (String, String) {
  if value.parse::<IpAddr>().is_ok() {
    return (value.to_owned(), String::new());
  }
  if let Some((ip, port)) = value.rsplit_once(':') {
    return (
      ip.trim_start_matches('[')
        .trim_end_matches(']')
        .to_owned(),
      port.to_owned(),
    );
  }
  (value.to_owned(), String::new())
}

fn parse_socket(ip: &str, port: u16) -> Option<SocketAddr> {
  if let Ok(ip) = ip.parse::<IpAddr>() {
    Some(SocketAddr::new(ip, port))
  } else {
    // SocketAddrV6 also accepts numeric IPv6 scope IDs.
    format!("[{ip}]:{port}").parse().ok()
  }
}

fn socket_area(
  frame: &mut Frame<'_>,
  body: Rect,
  label: &str,
  y: u16,
  active: bool,
) -> Rect {
  if y >= body.height {
    return Rect { height: 0, ..body };
  }
  let label_area = Rect {
    y: body.y + y,
    height: 1,
    ..body
  };
  let line = Line::from(label);
  frame.render_widget(
    if active { line.cyan().bold() } else { line },
    label_area,
  );
  Rect {
    y: label_area.bottom(),
    height: (body.height - y - 1).min(3),
    ..body
  }
}

fn move_choice<T: Clone + Eq>(
  selected: &mut T,
  options: &[T],
  key: KeyCode,
) {
  let current =
    options.iter().position(|option| option == selected);
  let index = match current {
    Some(index) => moved_index(index, options.len(), key),
    None
      if matches!(
        key,
        KeyCode::Up
          | KeyCode::Down
          | KeyCode::Home
          | KeyCode::End
      ) =>
    {
      0
    }
    None => return,
  };
  if Some(index) != current
    && let Some(option) = options.get(index)
  {
    selected.clone_from(option);
  }
}

fn draw_options<T: Eq>(
  frame: &mut Frame<'_>,
  area: Rect,
  options: &[T],
  selected: &T,
  offset: &Cell<usize>,
  label: impl Fn(&T) -> String,
) {
  let mut rows = Vec::new();
  let mut range = 0..0;
  for item in options {
    let start = rows.len();
    let active = item == selected;
    let option = label(item);
    let style = if active {
      Style::new().fg(Color::Black).bg(Color::Cyan).bold()
    } else {
      Style::new()
    };
    let prefix = if active { "› " } else { "  " };
    rows.extend(
      wrap_rows(
        &format!("{prefix}{option}"),
        usize::from(area.width),
      )
      .into_iter()
      .map(|line| Line::from(line).style(style)),
    );
    if active {
      range = start..rows.len();
    }
  }
  draw_selection(frame, area, rows, range, offset);
}

// Keep the selected field visible after navigation or a terminal resize.
// The selection is a logical field, while the viewport counts display rows.
fn draw_selection(
  frame: &mut Frame<'_>,
  area: Rect,
  rows: Vec<Line<'static>>,
  range: std::ops::Range<usize>,
  offset: &Cell<usize>,
) {
  let height = usize::from(area.height);
  if height == 0 {
    return;
  }
  let top = offset.get();
  let top = if range.start < top || range.len() >= height {
    range.start
  } else if range.end > top.saturating_add(height) {
    range.end.saturating_sub(height)
  } else {
    top
  };
  let top = top.min(rows.len().saturating_sub(height));
  offset.set(top);
  frame.render_widget(
    Paragraph::new(
      rows
        .into_iter()
        .skip(top)
        .take(height)
        .collect::<Vec<_>>(),
    ),
    area,
  );
}

// Reserve room for content even with a short or narrow terminal. Details
// which exceed the available space are accessible in a scrolling screen.
fn page(
  frame: &mut Frame<'_>,
  title: &str,
  section: &str,
  controls: &str,
) -> Rect {
  let area = frame.area();
  let cols = usize::from(area.width);
  let heading = if width(&format!("SousARC / {title}")) <= cols
  {
    wrap_rows(&format!("SousARC / {title}"), cols)
  } else {
    wrap_rows(title, cols)
  };
  let section = wrap_rows(section, cols);
  let controls =
    wrap_rows(&format!("{controls}  Ctrl+C 中止"), cols);
  let header = (heading.len() + section.len())
    .min(usize::from(area.height / 3).max(1))
    .min(usize::from(area.height.saturating_sub(1)))
    as u16;
  let footer = controls
    .len()
    .min(usize::from(
      (area.height - header).saturating_sub(1) / 2,
    ))
    .min(usize::from(area.height - header))
    as u16;
  let body = Rect {
    y: area.y + header,
    height: area.height - header - footer,
    ..area
  };
  let header_rows = heading
    .into_iter()
    .map(|line| Line::from(line).bold().cyan())
    .chain(
      section.into_iter().map(|line| Line::from(line).bold()),
    )
    .collect::<Vec<_>>();
  frame.render_widget(
    Paragraph::new(header_rows),
    Rect {
      height: header,
      ..area
    },
  );
  frame.render_widget(
    Paragraph::new(
      controls.into_iter().map(Line::from).collect::<Vec<_>>(),
    )
    .gray(),
    Rect {
      y: body.bottom(),
      height: footer,
      ..area
    },
  );
  body
}

#[cfg(test)]
mod tests;
