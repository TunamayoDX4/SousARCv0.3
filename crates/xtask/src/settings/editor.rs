use super::{
  Decision, Field, Form, Kind, Review, Revision, State,
};
use crate::tui::{self, View};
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
  tab: usize,
  selected: usize,
  list_offset: Cell<usize>,
  discard_offset: Cell<usize>,
  dirty: bool,
  screen: Screen,
  notice: Option<Notice>,
}

enum Screen {
  List,
  Edit(EditField),
  Discard(bool),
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
    Self {
      form,
      title,
      validate,
      tab: 0,
      selected: 0,
      list_offset: Cell::new(0),
      discard_offset: Cell::new(0),
      dirty: false,
      screen: Screen::List,
      notice,
    }
  }

  fn fields(&self) -> Vec<Field> {
    if self.tab < self.form.tabs().len() {
      self.form.fields(self.tab)
    } else {
      Vec::new()
    }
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
          format!("{error:#}"),
        );
      }
    }
  }

  fn submit(&mut self, value: &str) {
    match self.form.set(self.tab, self.selected, value) {
      Ok(()) => {
        self.dirty = true;
        self.screen = Screen::List;
        self.selected = self
          .selected
          .min(self.fields().len().saturating_sub(1));
      }
      Err(error) => {
        self.error(
          "項目を確定できませんでした",
          format!("{error:#}"),
        );
      }
    }
  }

  fn list_key(&mut self, key: KeyEvent) -> Option<Decision> {
    let len = self.fields().len();
    let press = key.kind == KeyEventKind::Press;
    match key.code {
      KeyCode::Up => {
        self.selected = self.selected.saturating_sub(1)
      }
      KeyCode::Down => {
        self.selected =
          (self.selected + 1).min(len.saturating_sub(1))
      }
      KeyCode::Home => self.selected = 0,
      KeyCode::End => self.selected = len.saturating_sub(1),
      KeyCode::PageUp => {
        self.selected = self.selected.saturating_sub(5)
      }
      KeyCode::PageDown => {
        self.selected =
          (self.selected + 5).min(len.saturating_sub(1))
      }
      KeyCode::Tab | KeyCode::BackTab if press => {
        let count = self.form.tabs().len();
        if count > 0 {
          self.tab = if key.code == KeyCode::BackTab {
            (self.tab + count - 1) % count
          } else {
            (self.tab + 1) % count
          };
          self.selected = 0;
          self.list_offset.set(0);
        }
      }
      KeyCode::Enter if press => {
        if let Some(field) =
          self.fields().into_iter().nth(self.selected)
        {
          self.screen = Screen::Edit(EditField::new(field));
        }
      }
      KeyCode::Esc if press => {
        if self.dirty {
          self.screen = Screen::Discard(false);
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
        if let Some(field) = self.fields().get(self.selected) {
          details.push_str(&format!(
            "{}\n{}\n{}\n\n",
            field.label, field.key, field.hint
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
      .enumerate()
      .map(|(i, tab)| {
        if i == self.tab {
          format!("[{tab}]")
        } else {
          tab.to_string()
        }
      })
      .collect::<Vec<_>>()
      .join("  ");
    let section =
      if width(&tab_names) <= usize::from(frame.area().width) {
        tab_names
      } else if let Some(tab) = tabs.get(self.tab) {
        format!("[{tab}]  {}/{}", self.tab + 1, tabs.len())
      } else {
        "設定項目なし".to_owned()
      };
    let body = page(
      frame,
      self.title,
      &section,
      "↑↓ 選択  Tab 切替  Enter 編集\nCtrl+S 確認  Esc 戻る  ? ヘルプ",
    );
    let fields = self.fields();
    let Some(field) = fields.get(self.selected) else {
      frame.render_widget(
        Paragraph::new("設定項目がありません。"),
        body,
      );
      return;
    };
    let help = wrap_rows(field.hint, usize::from(body.width));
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
      let selected = index == self.selected;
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
      Screen::Discard(yes) => {
        let body = page(
          frame,
          self.title,
          "未保存の編集を破棄しますか？",
          "↑↓ 選択  Enter 確定  Esc 編集に戻る",
        );
        draw_options(
          frame,
          body,
          &["編集に戻る", "破棄して戻る"],
          usize::from(*yes),
          &self.discard_offset,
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
        if let Screen::Edit(edit) = &mut self.screen {
          if let Err(message) = edit.paste(&text) {
            self.error(
              "貼り付けできませんでした",
              message.to_owned(),
            );
          }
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
              && matches!(edit.mode, Mode::Remove(false))))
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
      Screen::Discard(yes) => match key.code {
        KeyCode::Up => *yes = false,
        KeyCode::Down => *yes = true,
        KeyCode::Esc if press => self.screen = Screen::List,
        KeyCode::Enter if press => {
          if *yes {
            return Some(Decision::Back);
          }
          self.screen = Screen::List;
        }
        _ => {}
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
  let mut text = format!("■変更項目■\n{changes}\n\n■保存先■");
  for file in &review.files {
    let status = if file.source.original.is_none() {
      "新規"
    } else if file.changed() {
      "変更"
    } else {
      "変更なし"
    };
    text.push_str(&format!(
      "\n{}  [{status}]\n{}",
      file.source.role.name(),
      file.source.path.display()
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

fn env_field(field: &Field) -> bool {
  field.key.rsplit('.').next() == Some("url_env")
}

// Configuration fields refer to credential files and environment variable
// names. Do not redisplay an accidentally stored credential or multiline PEM.
fn safe_value<'a>(
  field: &Field,
  value: &'a str,
) -> Option<&'a str> {
  (!value.chars().any(char::is_control)
    && !value.trim_start().starts_with("-----BEGIN ")
    && (!env_field(field)
      || value.is_empty()
      || crate::config::valid_env_name(value)))
  .then_some(value)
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
  match (&field.kind, safe_value(field, value)) {
    (Kind::Remove, _) => "削除候補".to_owned(),
    (_, None) => "（表示を省略）".to_owned(),
    (_, Some("")) => "（空欄）".to_owned(),
    (Kind::Number(unit), Some(value)) => {
      format!("{value} {unit}")
    }
    (Kind::Boolean, Some(value)) => {
      boolean_label(value).to_owned()
    }
    (_, Some(value)) => value.to_owned(),
  }
}

struct EditField {
  field: Field,
  mode: Mode,
  offset: Cell<usize>,
}

enum Mode {
  Input(Input),
  Socket {
    ip: Input,
    port: Input,
    port_active: bool,
  },
  Choices {
    values: Vec<String>,
    selected: usize,
  },
  Conflict(usize),
  Remove(bool),
}

impl EditField {
  fn new(field: Field) -> Self {
    let mode = if matches!(field.state, State::Conflict { .. })
    {
      Mode::Conflict(0)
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
    let value = safe_value(field, value).unwrap_or_default();
    match &field.kind {
      Kind::Text | Kind::Number(_) => {
        Mode::Input(Input::from(value))
      }
      Kind::Socket => {
        let (ip, port) = socket_parts(value);
        Mode::Socket {
          ip: Input::from(ip),
          port: Input::from(port),
          port_active: false,
        }
      }
      Kind::Boolean | Kind::Choice(_) => {
        let values = match &field.kind {
          Kind::Choice(values) => values.clone(),
          _ => vec!["true".to_owned(), "false".to_owned()],
        };
        let selected = values
          .iter()
          .position(|option| option == value)
          .unwrap_or(0);
        Mode::Choices { values, selected }
      }
      Kind::Remove => Mode::Remove(false),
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
    let env = env_field(&self.field);
    let Some(input) = self.input() else {
      return Ok(());
    };
    if env
      && !text
        .trim_end_matches(['\r', '\n'])
        .chars()
        .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
    {
      return Err(
        "接続 URL を指定する環境変数の名前を貼り付けてください。",
      );
    }
    if !tui::paste(input, text) {
      return Err(
        "値は 1 行で入力してください。PEM ファイルはパスで指定してください。",
      );
    }
    Ok(())
  }

  fn key(
    &mut self,
    key: KeyEvent,
  ) -> Result<Option<String>, &'static str> {
    let press = key.kind == KeyEventKind::Press;
    let enter = press && key.code == KeyCode::Enter;
    match &mut self.mode {
      Mode::Input(input) if enter => {
        if env_field(&self.field)
          && !crate::config::valid_env_name(input.value())
        {
          return Err(
            "接続 URL を指定する環境変数の名前を入力してください。",
          );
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
        move_choice(selected, values.len(), key.code);
        if enter {
          return values
            .get(*selected)
            .cloned()
            .map(Some)
            .ok_or("選択肢がありません。");
        }
      }
      Mode::Conflict(selected) => {
        move_choice(selected, 3, key.code);
        if enter {
          let State::Conflict { authority, content } =
            &self.field.state
          else {
            unreachable!()
          };
          if *selected < 2 {
            let value =
              if *selected == 0 { authority } else { content };
            return safe_value(&self.field, value).map(|value| Some(value.to_owned()))
              .ok_or("この値は採用できません。任意の値を入力してください。");
          }
          self.mode = Self::ordinary(&self.field, authority);
          self.offset.set(0);
        }
      }
      Mode::Remove(yes) => {
        match key.code {
          KeyCode::Up => *yes = false,
          KeyCode::Down => *yes = true,
          _ => {}
        }
        if enter && *yes {
          return Ok(Some("remove".to_owned()));
        }
      }
      _ => {}
    }
    let env = env_field(&self.field);
    if let Some(input) = self.input() {
      if let KeyCode::Char(ch) = key.code {
        if env
          && !tui::control(key)
          && !(ch.is_ascii_alphanumeric() || ch == '_')
        {
          return Err(
            "環境変数名には英数字と下線を使用してください。",
          );
        }
      }
      tui::edit(input, key);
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
      Mode::Input(_) => "Enter 確定  Ctrl+U 消去  Esc 取消",
      Mode::Socket { .. } => {
        "Tab 欄切替  Enter 次へ/確定  Ctrl+U 消去  Esc 取消"
      }
      _ => "↑↓ 選択  Enter 確定  Esc 取消",
    };
    let body = page(frame, title, &section, controls);
    match &self.mode {
      Mode::Input(input) => {
        draw_entry(frame, body, input);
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
            draw_entry(frame, ip_area, ip);
            draw_entry(frame, port_area, port);
          } else {
            draw_entry(frame, port_area, port);
            draw_entry(frame, ip_area, ip);
          }
        } else {
          let (label, input) = if *port_active {
            ("ポート番号", port)
          } else {
            ("IP アドレス (IPv4 / IPv6)", ip)
          };
          let area = socket_area(frame, body, label, 0, true);
          draw_entry(frame, area, input);
        }
      }
      Mode::Choices { values, selected } => {
        let options: Vec<_> = values
          .iter()
          .map(|value| {
            if matches!(self.field.kind, Kind::Boolean) {
              boolean_label(value)
            } else {
              value
            }
          })
          .collect();
        draw_options(
          frame,
          body,
          &options,
          *selected,
          &self.offset,
        );
      }
      Mode::Remove(yes) => {
        draw_options(
          frame,
          body,
          &["編集に戻る", "このキーを削除候補にする"],
          usize::from(*yes),
          &self.offset,
        );
      }
      Mode::Conflict(selected) => {
        let State::Conflict { authority, content } =
          &self.field.state
        else {
          unreachable!()
        };
        let authority = format!(
          "権威の値を採用  {}",
          format_value(&self.field, authority)
        );
        let content = format!(
          "コンテンツの値を採用  {}",
          format_value(&self.field, content)
        );
        draw_options(
          frame,
          body,
          &[&authority, &content, "任意の値を入力"],
          *selected,
          &self.offset,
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

fn draw_entry(
  frame: &mut Frame<'_>,
  area: Rect,
  input: &Input,
) {
  if area.height >= 3 && area.width >= 3 {
    tui::draw_input(frame, area, input);
  } else if area.height > 0 && area.width > 0 {
    let width = usize::from(area.width - 1);
    let scroll = input.visual_scroll(width);
    let cursor =
      input.visual_cursor().saturating_sub(scroll).min(width)
        as u16;
    frame.render_widget(
      Paragraph::new(input.value())
        .scroll((0, u16::try_from(scroll).unwrap_or(u16::MAX))),
      area,
    );
    frame.set_cursor_position((area.x + cursor, area.y));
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

fn move_choice(
  selected: &mut usize,
  count: usize,
  key: KeyCode,
) {
  match key {
    KeyCode::Up => *selected = selected.saturating_sub(1),
    KeyCode::Down => {
      *selected = (*selected + 1).min(count.saturating_sub(1))
    }
    KeyCode::Home => *selected = 0,
    KeyCode::End => *selected = count.saturating_sub(1),
    _ => {}
  }
}

fn draw_options(
  frame: &mut Frame<'_>,
  area: Rect,
  options: &[&str],
  selected: usize,
  offset: &Cell<usize>,
) {
  let mut rows = Vec::new();
  let mut range = 0..0;
  for (i, option) in options.iter().enumerate() {
    let start = rows.len();
    let active = i == selected;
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

#[derive(Default)]
struct Scroll {
  offset: Cell<usize>,
  height: Cell<usize>,
}

impl Scroll {
  fn key(&mut self, code: KeyCode) {
    let offset = self.offset.get();
    let page = self.height.get().max(1);
    self.offset.set(match code {
      KeyCode::Up => offset.saturating_sub(1),
      KeyCode::Down => offset.saturating_add(1),
      KeyCode::PageUp => offset.saturating_sub(page),
      KeyCode::PageDown => offset.saturating_add(page),
      KeyCode::Home => 0,
      KeyCode::End => usize::MAX,
      _ => offset,
    });
  }

  fn draw(
    &self,
    frame: &mut Frame<'_>,
    area: Rect,
    text: &str,
    color: Color,
  ) {
    let rows = wrap_rows(text, usize::from(area.width));
    let total = rows.len();
    let show_position =
      total > usize::from(area.height) && area.height > 1;
    let height =
      usize::from(area.height - u16::from(show_position));
    let top =
      self.offset.get().min(rows.len().saturating_sub(height));
    self.offset.set(top);
    self.height.set(height);
    frame.render_widget(
      Paragraph::new(
        rows
          .into_iter()
          .skip(top)
          .take(height)
          .map(Line::from)
          .collect::<Vec<_>>(),
      )
      .fg(color),
      Rect {
        height: height as u16,
        ..area
      },
    );
    if show_position {
      frame.render_widget(
        Line::from(format!(
          "{}–{} / {} 行",
          top + 1,
          top + height,
          total
        ))
        .gray(),
        Rect {
          y: area.y + height as u16,
          height: 1,
          ..area
        },
      );
    }
  }
}

fn width(value: &str) -> usize {
  Line::from(value).width()
}

// Wrap on display columns rather than bytes, including unbroken paths and
// Japanese text. Controls are replaced so stored values cannot alter the TUI.
fn wrap_rows(value: &str, cols: usize) -> Vec<String> {
  if cols == 0 {
    return Vec::new();
  }
  let mut rows = Vec::new();
  for line in value.split('\n') {
    let mut row = String::new();
    let mut used = 0;
    for ch in line.chars() {
      let ch = if ch.is_control() { ' ' } else { ch };
      let mut buf = [0; 4];
      let n = width(ch.encode_utf8(&mut buf));
      if used > 0 && used + n > cols {
        rows.push(std::mem::take(&mut row));
        used = 0;
      }
      row.push(ch);
      used += n;
    }
    rows.push(row);
  }
  rows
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
