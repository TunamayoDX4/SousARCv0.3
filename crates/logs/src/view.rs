use crate::{
  app::{App, Page},
  worker::{Detail, Row},
};
use ratatui::{
  Frame,
  layout::{Constraint, Rect},
  style::{Color, Style},
  text::{Line, Span},
  widgets::{Cell, Paragraph, Row as TableRow, Table},
};
use sousarc_log_reader::{
  Direction, FileState, Parent, Position, Progress, Stop,
};
use sousarc_log_schema::Level;
use std::collections::BTreeMap;
use unicode_width::UnicodeWidthChar;

fn severity(level: Level, color: bool) -> Style {
  if !color {
    return Style::default();
  }
  Style::default().fg(match level {
    Level::Error => Color::Red,
    Level::Warn => Color::Yellow,
    Level::Info => Color::Green,
    Level::Debug => Color::Cyan,
    Level::Trace => Color::Magenta,
  })
}

fn line(
  frame: &mut Frame,
  y: u16,
  text: impl Into<Line<'static>>,
) {
  let area = frame.area();
  if y < area.height {
    frame.render_widget(
      Paragraph::new(text.into()),
      Rect::new(0, y, area.width, 1),
    );
  }
}

pub fn render(frame: &mut Frame, app: &mut App) {
  let Rect { width, height, .. } = frame.area();
  if height == 0 || width == 0 {
    return;
  }
  let header = if height >= 10 {
    2
  } else if height >= 4 {
    1
  } else {
    0
  };
  let footer = if height >= 3 { 1 } else { 0 };
  let body =
    Rect::new(0, header, width, height - header - footer);
  app.page_size = usize::from(body.height.max(1));
  if header > 0 {
    line(frame, 0, status(app, width));
  }
  if header > 1 {
    let caption = if app.editor.is_some() {
      "検索  UTC 開始以上・終了未満  YYYY-MM-DDTHH:mm:ss.sssZ"
        .to_owned()
    } else {
      match app.page {
        Page::List => app.form.summary(),
        Page::Detail => {
          "詳細  ↑↓ スクロール  ←→ 参照選択  Enter 移動".into()
        }
        Page::Trace => "経過  UTC 昇順  親 → 子".into(),
        Page::Files => {
          "走査範囲  入力元・記録先・バイト位置".into()
        }
        Page::Help => "操作説明".into(),
      }
    };
    line(frame, 1, caption);
  }
  if footer > 0 {
    line(frame, height - 1, footer_text(app, width));
  }
  if let Some(form) = &app.editor {
    let rows = form.lines();
    let start = form
      .focus
      .saturating_sub(app.page_size / 2)
      .min(rows.len().saturating_sub(app.page_size));
    for (i, text) in
      rows.iter().enumerate().skip(start).take(app.page_size)
    {
      let marker = if i == form.focus { ">" } else { " " };
      line(
        frame,
        header + (i - start) as u16,
        format!("{marker} {text}"),
      );
    }
    return;
  }
  match app.page {
    Page::List => list(frame, body, app),
    Page::Detail => {
      if let Some(detail) = &app.detail {
        let mut lines = detail_lines(detail, app.location.link);
        let link = lines.len();
        if let Some(reference) =
          detail.links.get(app.location.link)
        {
          let arrow = match reference.direction {
            Direction::Incoming => "←",
            Direction::Outgoing => "→",
          };
          let target = reference.target.map_or_else(
            || "閲覧範囲に参照先なし".into(),
            |id| id.as_str().to_owned(),
          );
          lines.push(format!(
            ">参照 {}/{} {arrow} {} {target}",
            app.location.link + 1,
            detail.links.len(),
            reference.relation
          ));
        }
        if app.location.scroll == usize::MAX {
          app.location.scroll =
            wrapped(&lines[..link], width).len();
        }
        let offset =
          scroll(frame, body, &lines, &mut app.location.scroll);
        if offset == 0 {
          line(
            frame,
            body.y,
            Line::styled(
              lines[0].clone(),
              severity(detail.record.level, app.color),
            ),
          );
        }
      }
    }
    Page::Trace => {
      let by_id: BTreeMap<_, _> =
        app.rows.iter().map(|row| (row.id, row)).collect();
      let rows = app
        .trace
        .iter()
        .map(|span| {
          let parent = match span.parent {
            Parent::Root => "根".into(),
            Parent::Present(id) => id.as_str().to_owned(),
            Parent::Missing => "親の記録なし".into(),
          };
          let head = by_id
            .get(&span.event)
            .map_or_else(String::new, |r| {
              format!("{} {} ", r.time, r.event)
            });
          format!(
            "{head}{parent} → {}  {}",
            span.span.as_str(),
            span.event.as_str()
          )
        })
        .collect::<Vec<_>>();
      scroll(frame, body, &rows, &mut app.location.scroll);
    }
    Page::Files => {
      let mut rows =
        app.progress.as_ref().map(files).unwrap_or_default();
      if let Some(role) = app.form.undeployed() {
        rows.insert(0, format!("未配備 {role}"));
      }
      scroll(frame, body, &rows, &mut app.location.scroll);
    }
    Page::Help => {
      let rows = [
        "↑↓ 選択・スクロール  PgUp/PgDn ページ  Home/End 先頭・末尾",
        "Enter 詳細  ←→ 参照選択  Enter 移動  Esc 戻る",
        "t 同じ trace の経過  i ファイルと走査範囲",
        "f 追従開始・休止・再開  Esc 中断  n 続きから読む",
        "/ 検索  ↑↓ 項目移動  ←→ 選択  Space 切替  Delete 全解除",
        "同じ項目は OR  異なる項目は AND  未選択はすべて",
        "走査範囲は直近・全世代から選択  期間指定時は全世代",
        "検索語・開始・終了は伏字  期間は UTC で両端を指定",
        "YYYY-MM-DDTHH:mm:ss.sssZ  開始以上・終了未満",
        "Enter 適用  Esc 取消  q 終了  Ctrl+C 即時終了",
      ].map(str::to_owned);
      scroll(frame, body, &rows, &mut app.location.scroll);
    }
  }
}

fn status(app: &App, width: u16) -> String {
  let follow = if app.paused {
    "休止"
  } else if app.following {
    "追従"
  } else {
    "静止"
  };
  let Some(progress) = &app.progress else {
    return "SousARC Logs  読込中".into();
  };
  let state = match progress.stop {
    Stop::Complete => "完了",
    Stop::Waiting => "待機",
    Stop::Cancelled => "中断",
    _ => "上限",
  };
  let pending = if progress.files.iter().any(|file| {
    file.skipped.is_some() || file.remaining.is_some()
  }) {
    " 未走査あり"
  } else {
    ""
  };
  let busy = if app.busy() { " 読込中" } else { "" };
  let title = if width >= 75 {
    "SousARC Logs  UTC  "
  } else {
    ""
  };
  let matched =
    app.rows.iter().map(|row| row.lines).sum::<usize>();
  let scanned = if matched as u64 == progress.lines {
    String::new()
  } else {
    format!(" 走査{}行", progress.lines)
  };
  format!(
    "{title}{follow} {state}{pending} {matched}行 / {}件{scanned} 破損等 {} 除外 {}{busy}",
    progress.matches, progress.issue_count, progress.evicted
  )
}

fn footer_text(app: &App, width: u16) -> &'static str {
  if !app.notice.is_empty() {
    return app.notice;
  }
  if app.busy() {
    return "読込中  Esc 中断  Ctrl+C 終了";
  }
  if app.editor.is_some() {
    return if width < 55 {
      "↑↓ 項目 ←→ 選択 Space 切替 Enter 検索 Esc 取消"
    } else {
      "↑↓ 項目  ←→ 選択  Space 複数選択  Delete 解除  Enter 検索  Esc 取消"
    };
  }
  if app.page != Page::List {
    return "↑↓ 移動  t 経過  Esc 戻る  q 終了";
  }
  if width < 55 {
    "/検索 Enter詳細 f追従 ?説明 q終了"
  } else {
    "/ 検索  Enter 詳細  t 経過  i 走査  f 追従  n 続き  ? 説明  q 終了"
  }
}

fn list(frame: &mut Frame, body: Rect, app: &mut App) {
  if app.rows.is_empty() {
    let text = match &app.progress {
      Some(p)
        if p
          .files
          .iter()
          .any(|f| f.state == FileState::Unreadable) =>
      {
        "読取不能  i で確認"
      }
      Some(p)
        if p
          .files
          .iter()
          .any(|f| f.state == FileState::Missing) =>
      {
        "未作成  i で確認"
      }
      Some(p) if p.issue_count != 0 => {
        "破損または欠落あり  i で確認"
      }
      Some(p)
        if p.files.iter().any(|f| {
          f.skipped.is_some() || f.remaining.is_some()
        }) =>
      {
        "未走査あり  i で確認"
      }
      Some(p) if p.stop == Stop::Waiting => "追記待ち",
      Some(p)
        if p
          .files
          .iter()
          .all(|f| f.state == FileState::Empty) =>
      {
        "空  i で確認"
      }
      Some(p) if p.no_matches() => "該当0件",
      Some(_) => "走査範囲を i で確認",
      None => "読込中",
    };
    line(frame, body.y, text);
    return;
  }
  let rows = app.rows.iter().map(|r| {
    TableRow::new([Cell::from(row(r, body.width, app.color))])
  });
  let table = Table::new(rows, [Constraint::Min(1)])
    .highlight_symbol("> ");
  frame.render_stateful_widget(table, body, &mut app.table);
}

fn row(r: &Row, width: u16, color: bool) -> Line<'static> {
  let time = r.time.to_string();
  let code = r.code.map_or("-", |v| v.as_str());
  let level = Span::styled(
    format!("{:<5}", r.level),
    severity(r.level, color),
  );
  if width < 20 {
    return Line::from(vec![
      level,
      Span::raw(format!(" {}", &time[11..19])),
    ]);
  }
  if width < 78 {
    let stamp = if width >= 65 {
      time.as_str()
    } else {
      &time[11..23]
    };
    return Line::from(vec![
      Span::raw(format!("{stamp} ")),
      level,
      Span::raw(format!(" {code} {}", r.event)),
    ]);
  }
  let outcome = r.outcome.map_or("-", |v| v.as_str());
  if width < 118 {
    let name = r.file.name().trim_end_matches(".log");
    let stamp = if width >= 106 {
      time.as_str()
    } else {
      &time[11..23]
    };
    return Line::from(vec![
      Span::raw(format!("{stamp} {:<9} ", r.service)),
      level,
      Span::raw(format!(
        " {code} {name} {} {outcome}",
        r.event
      )),
    ]);
  }
  Line::from(vec![
    Span::raw(format!(
      "{time} {:<9} {:<22} ",
      r.service,
      r.file.name()
    )),
    level,
    Span::raw(format!(
      " {:<25} {:<7} {code}",
      r.event, outcome
    )),
  ])
}

fn detail_lines(detail: &Detail, link: usize) -> Vec<String> {
  let r = &detail.record;
  let mut lines = vec![
    format!(
      "{} {} {} {}",
      r.level, r.service, r.event, r.timestamp
    ),
    format!(
      "{}  原本{} / 要約{}  再配送{}{}",
      r.category,
      detail.originals,
      detail.summaries,
      detail.originals.saturating_sub(1)
        + detail.summaries.saturating_sub(1),
      if detail.incomplete {
        "  照合未完"
      } else {
        ""
      }
    ),
  ];
  if let Some(code) = r.code {
    lines.push(format!("コード {code}"));
    lines.push(format!("原因 {}", code.meaning()));
    lines.push(format!("対処 {}", code.remedy()));
  }
  if let Some(reference) = detail.links.get(link) {
    let label = if reference.target.is_some() {
      "Enter 移動"
    } else {
      "閲覧範囲に参照先なし"
    };
    lines.push(format!(
      "参照 {}/{} {} {label}",
      link + 1,
      detail.links.len(),
      reference.relation
    ));
  } else if detail.limited {
    lines.push("参照の上限に到達".into());
  }
  let fields = [
    ("工程", r.stage.map(|v| v.to_string())),
    ("操作", r.operation.map(|v| v.to_string())),
    ("結果", r.outcome.map(|v| v.to_string())),
    ("所要時間", r.duration_ms.map(|v| format!("{v} ms"))),
    ("メソッド", r.method.map(|v| v.to_string())),
    ("経路", r.route.map(|v| v.to_string())),
    ("HTTP", r.status.map(|v| v.to_string())),
    ("DB", r.driver.map(|v| v.to_string())),
    ("件数", r.count.map(|v| v.to_string())),
    ("試行", r.attempt.map(|v| v.to_string())),
    ("接続", r.connection_id.map(|v| v.as_str().to_owned())),
    (
      "親 span",
      r.parent_span_id.map(|v| v.as_str().to_owned()),
    ),
    (
      "旧世代",
      r.previous_key_id.map(|v| v.as_str().to_owned()),
    ),
    ("新世代", r.next_key_id.map(|v| v.as_str().to_owned())),
    ("理由", r.reason.map(|v| v.to_string())),
  ];
  for (label, value) in fields {
    if let Some(value) = value {
      lines.push(format!("{label} {value}"));
    }
  }
  lines.push(format!("trace_id {}", r.trace_id.as_str()));
  lines.push(format!("span_id {}", r.span_id.as_str()));
  lines
    .push(format!("log_event_id {}", r.log_event_id.as_str()));
  lines
}

fn position(p: Position) -> String {
  let line =
    p.line.map_or_else(String::new, |n| format!(" 行{n}"));
  format!(
    "{} {} {}{line} バイト{}",
    p.target.source,
    p.target.service,
    p.generation.name(p.target.file),
    p.byte
  )
}

fn files(progress: &Progress) -> Vec<String> {
  let mut lines = Vec::new();
  if let Some(cursor) = progress.cursor {
    lines.push(format!("再開位置 {}", position(cursor)));
  }
  for file in &progress.files {
    let state = match file.state {
      FileState::NotDeployed => "未配備",
      FileState::Missing => "未作成",
      FileState::Unreadable => "読取不能",
      FileState::Empty => "空",
      FileState::Ready if file.scanned.is_empty() => "未走査",
      FileState::Ready => "読取済",
      FileState::Damaged => "破損あり",
    };
    if matches!(
      file.state,
      FileState::NotDeployed
        | FileState::Missing
        | FileState::Unreadable
    ) {
      let p = file.position;
      lines.push(format!(
        "{state} {} {} {}",
        p.target.source,
        p.target.service,
        p.generation.name(p.target.file)
      ));
      continue;
    }
    let pending = if file.pending { " 保留" } else { "" };
    let skipped =
      file.skipped.as_ref().map_or_else(String::new, |r| {
        format!(" 未走査 {}..{}", r.start, r.end)
      });
    let remaining =
      file.remaining.as_ref().map_or_else(String::new, |r| {
        format!(" 未走査 {}..{}", r.start, r.end)
      });
    lines.push(format!(
      "{state} {} 走査 {}..{}{pending}{skipped}{remaining}",
      position(file.position),
      file.scanned.start,
      file.scanned.end
    ));
  }
  for issue in &progress.issues {
    lines.push(format!(
      "{} {}",
      issue.reason.message(),
      position(issue.position)
    ));
  }
  lines
}

fn wrapped(lines: &[String], width: u16) -> Vec<String> {
  let mut out = Vec::new();
  for text in lines {
    let mut current = String::new();
    let mut used = 0;
    for ch in text.chars() {
      let step = ch.width().unwrap_or_default();
      if used + step > usize::from(width) && !current.is_empty()
      {
        out.push(std::mem::take(&mut current));
        used = 0;
      }
      current.push(ch);
      used += step;
    }
    out.push(current);
  }
  out
}

fn scroll(
  frame: &mut Frame,
  body: Rect,
  lines: &[String],
  offset: &mut usize,
) -> usize {
  let lines = wrapped(lines, body.width);
  *offset = (*offset)
    .min(lines.len().saturating_sub(usize::from(body.height)));
  for (i, text) in lines
    .into_iter()
    .skip(*offset)
    .take(usize::from(body.height))
    .enumerate()
  {
    line(frame, body.y + i as u16, text);
  }
  *offset
}
