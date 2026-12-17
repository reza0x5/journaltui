use chrono::Local;
use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span, Text},
    widgets::{Block, Clear, List, ListItem, ListState, Paragraph, Wrap},
};

use crate::{
    app::{App, Focus, Modal, SIDEBAR_ROWS},
    journal::Entry,
};

pub fn draw(frame: &mut Frame, app: &mut App) {
    let area = frame.area();
    let [header_area, body_area, footer_area] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Fill(1),
        Constraint::Length(2),
    ])
    .areas(area);

    render_header(frame, app, header_area);

    let sidebar_width = (area.width / 3).clamp(24, 30);
    let [sidebar_area, logs_area] =
        Layout::horizontal([Constraint::Length(sidebar_width), Constraint::Fill(1)])
            .areas(body_area);
    render_sidebar(frame, app, sidebar_area);
    render_logs(frame, app, logs_area);

    render_footer(frame, app, footer_area);

    match app.modal {
        Modal::None => {}
        Modal::Help => render_help(frame, app, area),
        Modal::Detail => render_detail(frame, app, area),
        Modal::Units => render_units(frame, app, area),
        Modal::Boots => render_boots(frame, app, area),
    }
}

fn render_header(frame: &mut Frame, app: &App, area: Rect) {
    let mut spans = vec![
        Span::styled(
            " journaltui ",
            Style::new()
                .fg(Color::Black)
                .bg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(" "),
    ];

    let (status, color) = if app.needs_reload {
        (
            if app.entries.is_empty() {
                "Loading logs…".to_string()
            } else {
                format!("Loading…  ·  {} entries", app.filtered.len())
            },
            Color::Yellow,
        )
    } else if let Some(err) = &app.error {
        (
            format!(
                "Error: {}",
                err.lines().next().unwrap_or("journalctl failed")
            ),
            Color::Red,
        )
    } else if app.search.is_empty() {
        (format!("{} entries", app.filtered.len()), Color::Gray)
    } else {
        (
            format!(
                "{} / {} entries  ·  search: \"{}\"",
                app.filtered.len(),
                app.entries.len(),
                app.search
            ),
            Color::Yellow,
        )
    };
    spans.push(Span::styled(status, Style::new().fg(color)));

    if app.follow {
        spans.push(Span::raw("  "));
        spans.push(Span::styled(
            "● LIVE",
            Style::new().fg(Color::Green).add_modifier(Modifier::BOLD),
        ));
    }

    frame.render_widget(Paragraph::new(Line::from(spans)), area);
}

fn render_sidebar(frame: &mut Frame, app: &App, area: Rect) {
    let unit_label = app
        .opts
        .unit
        .clone()
        .unwrap_or_else(|| "All units".to_string());
    let boot_label = match app.opts.boot.as_deref() {
        None => "All boots".to_string(),
        Some("0") => "Current boot".to_string(),
        Some(other) => format!("Boot {other}"),
    };
    let rows = [
        ("Time", app.opts.time.label().to_string()),
        ("Priority", app.opts.priority.label().to_string()),
        ("Source", app.opts.source.label().to_string()),
        ("Unit", unit_label),
        ("Boot", boot_label),
        ("Lines", app.opts.lines.to_string()),
        (
            "Order",
            if app.opts.newest_first {
                "Newest first".to_string()
            } else {
                "Oldest first".to_string()
            },
        ),
        (
            "Follow",
            if app.follow {
                "On (2s)".to_string()
            } else {
                "Off".to_string()
            },
        ),
    ];

    let max_value = (area.width as usize).saturating_sub(2 + 2 + 9 + 1).max(4);
    let items: Vec<ListItem> = rows
        .iter()
        .map(|(label, value)| {
            ListItem::new(Line::from(vec![
                Span::styled(format!("{label:<9}"), Style::new().fg(Color::Gray)),
                Span::styled(truncate(value, max_value), Style::new().fg(Color::White)),
            ]))
        })
        .collect();

    let focused = app.focus == Focus::Sidebar;
    let tab_hint = if focused {
        " Tab: logs "
    } else {
        " Tab: options "
    };
    let block = Block::bordered()
        .title(Line::from(Span::styled(
            " Options ",
            Style::new().fg(Color::Cyan).add_modifier(Modifier::BOLD),
        )))
        .title_bottom(Line::from(tab_hint).style(Style::new().fg(Color::DarkGray)))
        .border_style(if focused {
            Style::new().fg(Color::Cyan)
        } else {
            Style::new().fg(Color::DarkGray)
        });

    let mut state = ListState::default();
    state.select(Some(app.sidebar_row.min(SIDEBAR_ROWS - 1)));
    let list = List::new(items)
        .block(block)
        .highlight_symbol("▸ ")
        .highlight_style(
            Style::new()
                .bg(Color::Indexed(238))
                .add_modifier(Modifier::BOLD),
        );
    frame.render_stateful_widget(list, area, &mut state);
}

fn render_logs(frame: &mut Frame, app: &mut App, area: Rect) {
    let title = if app.error.is_some() {
        " Logs — error ".to_string()
    } else if app.needs_reload && app.entries.is_empty() {
        " Logs — loading… ".to_string()
    } else {
        format!(" Logs — {} entries ", app.filtered.len())
    };
    let block = Block::bordered()
        .title(Line::from(Span::styled(
            title,
            Style::new().fg(Color::Cyan).add_modifier(Modifier::BOLD),
        )))
        .border_style(if app.focus == Focus::Logs {
            Style::new().fg(Color::Cyan)
        } else {
            Style::new().fg(Color::DarkGray)
        });

    if let Some(err) = &app.error {
        let text = format!(
            "journalctl failed:\n\n{err}\n\nPress r to retry. If this is a permissions issue, make sure your user is in the systemd-journal group."
        );
        let paragraph = Paragraph::new(text)
            .block(block)
            .style(Style::new().fg(Color::Red))
            .wrap(Wrap { trim: false });
        frame.render_widget(paragraph, area);
        return;
    }

    if app.entries.is_empty() {
        let msg = if app.needs_reload {
            "Loading logs…"
        } else {
            "No log entries match the current filters.\n\nPress Tab to open Options, then widen the time range or lower the priority filter."
        };
        let paragraph = Paragraph::new(msg)
            .block(block)
            .style(Style::new().fg(Color::Gray))
            .wrap(Wrap { trim: true });
        frame.render_widget(paragraph, area);
        return;
    }

    let inner_width = area.width.saturating_sub(4).max(10) as usize;
    let items: Vec<ListItem> = app
        .filtered
        .iter()
        .filter_map(|&idx| app.entries.get(idx))
        .map(|entry| ListItem::new(entry_lines(entry, inner_width)))
        .collect();

    let list = List::new(items)
        .block(block)
        .highlight_symbol("▸ ")
        .highlight_style(
            Style::new()
                .bg(Color::Indexed(238))
                .add_modifier(Modifier::BOLD),
        );
    frame.render_stateful_widget(list, area, &mut app.list_state);
}

fn render_footer(frame: &mut Frame, app: &App, area: Rect) {
    let [line1, line2] =
        Layout::vertical([Constraint::Length(1), Constraint::Length(1)]).areas(area);

    if app.search_editing {
        let text = Line::from(vec![
            Span::styled(
                " / ",
                Style::new()
                    .fg(Color::Black)
                    .bg(Color::Yellow)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw(" "),
            Span::styled(app.search_input.clone(), Style::new().fg(Color::Yellow)),
            Span::styled("█", Style::new().fg(Color::Yellow)),
        ]);
        frame.render_widget(Paragraph::new(text), line1);
    } else if !app.search.is_empty() {
        let text = Line::from(vec![
            Span::styled(" Search: ", Style::new().fg(Color::Yellow)),
            Span::raw(format!("\"{}\"", app.search)),
            Span::styled("   (Esc to clear)", Style::new().fg(Color::DarkGray)),
        ]);
        frame.render_widget(Paragraph::new(text), line1);
    }

    let hints = if app.search_editing {
        " Enter apply  ·  Esc cancel  ·  Backspace delete"
    } else if app.focus == Focus::Sidebar {
        " ↑↓ row  ←→/Enter change  Tab logs  r refresh  ? help  q quit"
    } else {
        " ↑↓/jk scroll  PgUp/PgDn page  Enter detail  / search  Tab options  f follow  r refresh  ? help  q quit"
    };
    let hint_line = Line::styled(format!(" {hints}"), Style::new().fg(Color::DarkGray));
    frame.render_widget(Paragraph::new(hint_line), line2);
}

fn render_help(frame: &mut Frame, app: &mut App, area: Rect) {
    let popup = centered_rect(72, 82, area);
    frame.render_widget(Clear, popup);
    let lines = help_lines();
    let inner_height = popup.height.saturating_sub(2) as usize;
    let max_scroll = lines
        .len()
        .saturating_sub(inner_height)
        .min(u16::MAX as usize) as u16;
    app.help_max_scroll = max_scroll;
    if app.help_scroll > max_scroll {
        app.help_scroll = max_scroll;
    }

    let block = Block::bordered()
        .title(Line::from(Span::styled(
            " Help ",
            Style::new().fg(Color::Cyan).add_modifier(Modifier::BOLD),
        )))
        .title_bottom(Line::from(" ↑↓ scroll · Esc close ").style(Style::new().fg(Color::DarkGray)))
        .border_style(Style::new().fg(Color::Cyan));

    let paragraph = Paragraph::new(Text::from(lines))
        .block(block)
        .scroll((app.help_scroll, 0));
    frame.render_widget(paragraph, popup);
}

fn render_detail(frame: &mut Frame, app: &mut App, area: Rect) {
    let Some(entry) = app.detail_entry.clone() else {
        return;
    };
    let popup = centered_rect(86, 86, area);
    frame.render_widget(Clear, popup);
    let inner_width = popup.width.saturating_sub(2).max(10) as usize;
    let lines = detail_lines(&entry, inner_width);
    let inner_height = popup.height.saturating_sub(2) as usize;
    let max_scroll = lines
        .len()
        .saturating_sub(inner_height)
        .min(u16::MAX as usize) as u16;
    app.detail_max_scroll = max_scroll;
    if app.detail_scroll > max_scroll {
        app.detail_scroll = max_scroll;
    }

    let block = Block::bordered()
        .title(Line::from(Span::styled(
            " Log Detail ",
            Style::new().fg(Color::Cyan).add_modifier(Modifier::BOLD),
        )))
        .title_bottom(Line::from(" ↑↓ scroll · Esc close ").style(Style::new().fg(Color::DarkGray)))
        .border_style(Style::new().fg(Color::Cyan));

    let paragraph = Paragraph::new(Text::from(lines))
        .block(block)
        .scroll((app.detail_scroll, 0));
    frame.render_widget(paragraph, popup);
}

fn render_units(frame: &mut Frame, app: &mut App, area: Rect) {
    let popup = centered_rect(62, 74, area);
    frame.render_widget(Clear, popup);
    let mut items: Vec<ListItem> = Vec::with_capacity(app.units.len() + 1);
    items.push(ListItem::new("All units"));
    for unit in &app.units {
        items.push(ListItem::new(unit.clone()));
    }
    let block = Block::bordered()
        .title(Line::from(Span::styled(
            " Select unit ",
            Style::new().fg(Color::Cyan).add_modifier(Modifier::BOLD),
        )))
        .title_bottom(
            Line::from(" Enter apply · Esc cancel ").style(Style::new().fg(Color::DarkGray)),
        )
        .border_style(Style::new().fg(Color::Cyan));
    let list = List::new(items)
        .block(block)
        .highlight_symbol("▸ ")
        .highlight_style(
            Style::new()
                .bg(Color::Indexed(238))
                .add_modifier(Modifier::BOLD),
        );
    frame.render_stateful_widget(list, popup, &mut app.units_state);
}

fn render_boots(frame: &mut Frame, app: &mut App, area: Rect) {
    let popup = centered_rect(72, 66, area);
    frame.render_widget(Clear, popup);
    let items: Vec<ListItem> = app
        .boots
        .iter()
        .map(|boot| ListItem::new(boot.label.clone()))
        .collect();
    let block = Block::bordered()
        .title(Line::from(Span::styled(
            " Select boot ",
            Style::new().fg(Color::Cyan).add_modifier(Modifier::BOLD),
        )))
        .title_bottom(
            Line::from(" Enter apply · Esc cancel ").style(Style::new().fg(Color::DarkGray)),
        )
        .border_style(Style::new().fg(Color::Cyan));
    let list = List::new(items)
        .block(block)
        .highlight_symbol("▸ ")
        .highlight_style(
            Style::new()
                .bg(Color::Indexed(238))
                .add_modifier(Modifier::BOLD),
        );
    frame.render_stateful_widget(list, popup, &mut app.boots_state);
}

fn help_lines() -> Vec<Line<'static>> {
    let heading = |text: &str| {
        Line::from(Span::styled(
            text.to_string(),
            Style::new().fg(Color::Cyan).add_modifier(Modifier::BOLD),
        ))
    };
    let line = |text: &str| Line::raw(format!("  {text}"));
    vec![
        heading("Logs"),
        line("↑/k, ↓/j      move selection"),
        line("PgUp/PgDn     move 10 entries"),
        line("g / G         first / last entry"),
        line("Enter         open full log detail (all journal fields)"),
        line("Esc           clear search"),
        Line::raw(""),
        heading("Options sidebar (Tab to focus)"),
        line("↑/k, ↓/j      choose option row"),
        line("←/h, →/l      change value (also Enter/Space)"),
        line("Enter on Unit / Boot  open picker"),
        line("Tab / Esc     back to logs"),
        Line::raw(""),
        heading("Integrated journalctl filters"),
        line("Time range    --since presets (5m, 15m, 1h, 6h, 24h, 7d)"),
        line("Priority      -p syslog priority"),
        line("Source        -k kernel or --user user journal"),
        line("Unit          -u systemd unit"),
        line("Boot          -b boot index"),
        line("Lines         -n number of entries"),
        line("Order         -r newest first"),
        line("Follow        auto refresh every 2 seconds"),
        Line::raw(""),
        heading("Global"),
        line("/             search logs (Enter apply, Esc cancel)"),
        line("f             toggle follow / live refresh"),
        line("r             refresh now"),
        line("?             open this help"),
        line("q / Ctrl+C    quit"),
    ]
}

fn detail_lines(entry: &Entry, width: usize) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    let time = match entry.timestamp {
        Some(dt) => dt.format("%Y-%m-%d %H:%M:%S%.3f %Z").to_string(),
        None => entry.raw_timestamp.clone(),
    };
    push_kv(&mut lines, "Time", &time, width);
    push_kv(
        &mut lines,
        "Priority",
        &format!("{} ({})", level_name(entry.level), entry.level),
        width,
    );
    push_kv(&mut lines, "Source", &entry.source, width);
    lines.push(Line::raw(""));
    lines.push(Line::styled(
        "Message",
        Style::new().fg(Color::Cyan).add_modifier(Modifier::BOLD),
    ));
    let message = if entry.message.trim().is_empty() {
        "(no message)"
    } else {
        entry.message.as_str()
    };
    for part in wrap_text(message, width.saturating_sub(2).max(10)) {
        lines.push(Line::from(vec![Span::raw("  "), Span::raw(part)]));
    }
    lines.push(Line::raw(""));
    lines.push(Line::styled(
        "All fields",
        Style::new().fg(Color::Cyan).add_modifier(Modifier::BOLD),
    ));
    for (key, value) in &entry.fields {
        push_kv(&mut lines, key, value, width);
    }
    lines
}

fn push_kv(lines: &mut Vec<Line<'static>>, key: &str, value: &str, width: usize) {
    let prefix = format!("{key}: ");
    let prefix_len = prefix.chars().count();
    let avail = width.saturating_sub(prefix_len).max(10);
    for (idx, part) in wrap_text(value, avail).into_iter().enumerate() {
        if idx == 0 {
            lines.push(Line::from(vec![
                Span::styled(prefix.clone(), Style::new().fg(Color::Yellow)),
                Span::raw(part),
            ]));
        } else {
            lines.push(Line::from(vec![
                Span::raw(" ".repeat(prefix_len)),
                Span::raw(part),
            ]));
        }
    }
}

fn entry_lines(entry: &Entry, width: usize) -> Vec<Line<'static>> {
    let time = format_time(entry);
    let badge = level_name(entry.level);
    let reserve = time.chars().count() + 1 + 6 + 1;
    let max_source = width.saturating_sub(reserve).max(8);
    let source = truncate(&entry.source, max_source);

    let mut lines = Vec::new();
    lines.push(Line::from(vec![
        Span::styled(time, Style::new().fg(Color::DarkGray)),
        Span::raw(" "),
        Span::styled(format!("{badge:<6}"), level_style(entry.level)),
        Span::raw(" "),
        Span::styled(source, Style::new().fg(Color::Cyan)),
    ]));

    let message = if entry.message.trim().is_empty() {
        "(no message)"
    } else {
        entry.message.trim_end()
    };
    for part in wrap_text(message, width.saturating_sub(2).max(10)) {
        lines.push(Line::from(vec![Span::raw("  "), Span::raw(part)]));
    }
    lines
}

fn format_time(entry: &Entry) -> String {
    match entry.timestamp {
        Some(dt) => {
            if dt.date_naive() == Local::now().date_naive() {
                dt.format("%H:%M:%S").to_string()
            } else {
                dt.format("%m-%d %H:%M:%S").to_string()
            }
        }
        None => {
            if entry.raw_timestamp.is_empty() {
                "--:--:--".to_string()
            } else {
                truncate(&entry.raw_timestamp, 14)
            }
        }
    }
}

fn level_name(level: u8) -> &'static str {
    match level {
        0 => "EMERG",
        1 => "ALERT",
        2 => "CRIT",
        3 => "ERR",
        4 => "WARN",
        5 => "NOTICE",
        6 => "INFO",
        _ => "DEBUG",
    }
}

fn level_style(level: u8) -> Style {
    let color = match level {
        0..=3 => Color::Red,
        4 => Color::Yellow,
        5 => Color::Cyan,
        6 => Color::Green,
        _ => Color::Indexed(240),
    };
    if level >= 7 {
        Style::new()
            .fg(Color::White)
            .bg(color)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::new()
            .fg(Color::Black)
            .bg(color)
            .add_modifier(Modifier::BOLD)
    }
}

pub fn truncate(input: &str, max: usize) -> String {
    if max == 0 {
        return String::new();
    }
    if input.chars().count() <= max {
        return input.to_string();
    }
    if max == 1 {
        return "…".to_string();
    }
    let mut out: String = input.chars().take(max - 1).collect();
    out.push('…');
    out
}

pub fn wrap_text(text: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    let mut lines = Vec::new();
    for raw in text.split('\n') {
        let chars: Vec<char> = raw.chars().collect();
        if chars.is_empty() {
            lines.push(String::new());
            continue;
        }
        let mut start = 0;
        while start < chars.len() {
            let end = (start + width).min(chars.len());
            if end == chars.len() {
                lines.push(chars[start..end].iter().collect());
                break;
            }
            if chars[end].is_whitespace() {
                lines.push(chars[start..end].iter().collect());
                start = end + 1;
                continue;
            }
            let break_at = (start..end).rev().find(|&i| chars[i].is_whitespace());
            if let Some(i) = break_at
                && i > start
            {
                lines.push(chars[start..i].iter().collect());
                start = i + 1;
                continue;
            }
            lines.push(chars[start..end].iter().collect());
            start = end;
        }
    }
    lines
}

fn centered_rect(percent_x: u16, percent_y: u16, area: Rect) -> Rect {
    let width = (area.width * percent_x / 100).clamp(1, area.width.max(1));
    let height = (area.height * percent_y / 100).clamp(1, area.height.max(1));
    Rect {
        x: area.x + (area.width - width) / 2,
        y: area.y + (area.height - height) / 2,
        width,
        height,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wraps_long_text_at_words() {
        let lines = wrap_text("hello world this is a test", 10);
        assert_eq!(lines, vec!["hello", "world this", "is a test"]);
    }

    #[test]
    fn wrap_keeps_newlines_and_breaks_long_words() {
        let lines = wrap_text("abcdefghij\n\nok", 4);
        assert_eq!(lines, vec!["abcd", "efgh", "ij", "", "ok"]);
    }

    #[test]
    fn truncates_with_ellipsis() {
        assert_eq!(truncate("systemd-resolved.service", 10), "systemd-r…");
        assert_eq!(truncate("short", 10), "short");
    }
}
