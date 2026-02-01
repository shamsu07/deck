//! Modal dialog component - service detail and help popups.

use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph, Sparkline};

use crate::state::{AppState, ModalType, ServiceStatus};
use crate::theme::Theme;

use super::centered_rect;

/// Draw the modal based on current type.
pub fn draw_modal(f: &mut Frame, state: &AppState, theme: &Theme) {
    match state.modal.modal_type {
        ModalType::ServiceDetail => draw_service_detail_modal(f, state, theme),
        ModalType::Help => draw_help_modal(f, state, theme),
    }
}

/// Draw the service detail modal.
fn draw_service_detail_modal(f: &mut Frame, state: &AppState, theme: &Theme) {
    let service_idx = match state.modal.service_index {
        Some(idx) => idx.0,
        None => return,
    };

    let service = match state.services.get(service_idx) {
        Some(s) => s,
        None => return,
    };

    // Create modal area (60% width, 70% height)
    let area = centered_rect(60, 70, f.size());

    // Clear the area behind the modal
    f.render_widget(Clear, area);

    // Modal block
    let title = format!(" {} ", service.name);
    let block = Block::default()
        .borders(Borders::ALL)
        .title(title)
        .border_style(Style::default().fg(theme.accent))
        .style(Style::default().bg(theme.bg));

    f.render_widget(block.clone(), area);

    let inner = block.inner(area);

    // Split modal into sections
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(8),  // Service info
            Constraint::Length(5),  // CPU sparkline
            Constraint::Length(5),  // Memory sparkline
            Constraint::Min(0),     // Spacer
            Constraint::Length(2),  // Actions
        ])
        .split(inner);

    // Service info section
    draw_service_info(f, chunks[0], service, theme);

    // CPU sparkline
    draw_sparkline_section(f, chunks[1], "CPU", &service.metrics_history.cpu_as_slice(), 1000,
        format!("{:.1}%", service.cpu_usage), theme);

    // Memory sparkline
    let mem_data = service.metrics_history.mem_as_slice();
    let max_mem = mem_data.iter().max().copied().unwrap_or(1);
    draw_sparkline_section(f, chunks[2], "Memory", &mem_data, max_mem,
        format!("{}MB", service.mem_usage / 1024 / 1024), theme);

    // Actions
    draw_actions(f, chunks[4], theme);
}

/// Draw service info section.
fn draw_service_info(f: &mut Frame, area: Rect, service: &crate::state::Service, theme: &Theme) {
    let status_color = match service.status {
        ServiceStatus::Running => theme.success,
        ServiceStatus::Stopped => theme.muted,
        ServiceStatus::Error => theme.error,
    };

    let status_symbol = match service.status {
        ServiceStatus::Running => "● Running",
        ServiceStatus::Stopped => "○ Stopped",
        ServiceStatus::Error => "✖ Error",
    };

    let port_display = service.port
        .map(|p| format!(":{}", p))
        .unwrap_or_else(|| "-".to_string());

    let lines = vec![
        Line::from(vec![
            Span::styled("  Status:   ", Style::default().fg(theme.muted)),
            Span::styled(status_symbol, Style::default().fg(status_color).add_modifier(Modifier::BOLD)),
        ]),
        Line::from(vec![
            Span::styled("  Port:     ", Style::default().fg(theme.muted)),
            Span::styled(port_display, Style::default().fg(theme.fg)),
        ]),
        Line::from(vec![
            Span::styled("  PID:      ", Style::default().fg(theme.muted)),
            Span::styled(
                service.pid.map(|p| p.to_string()).unwrap_or_else(|| "-".to_string()),
                Style::default().fg(theme.fg),
            ),
        ]),
        Line::from(vec![
            Span::styled("  Uptime:   ", Style::default().fg(theme.muted)),
            Span::styled(service.uptime(), Style::default().fg(theme.fg)),
        ]),
        Line::from(vec![
            Span::styled("  Command:  ", Style::default().fg(theme.muted)),
            Span::styled(&service.command, Style::default().fg(theme.fg)),
        ]),
        Line::from(""),
    ];

    f.render_widget(Paragraph::new(lines), area);
}

/// Draw a sparkline section with label and current value.
fn draw_sparkline_section(
    f: &mut Frame,
    area: Rect,
    label: &str,
    data: &[u64],
    max_value: u64,
    current_value: String,
    theme: &Theme,
) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),  // Label
            Constraint::Min(0),     // Sparkline
        ])
        .split(area);

    // Label with current value
    let label_line = Line::from(vec![
        Span::styled(format!("  {}:  ", label), Style::default().fg(theme.muted)),
        Span::styled(current_value, Style::default().fg(theme.accent).add_modifier(Modifier::BOLD)),
    ]);
    f.render_widget(Paragraph::new(label_line), chunks[0]);

    // Sparkline
    let display_data: Vec<u64> = if data.is_empty() {
        vec![0; 20]
    } else {
        data.to_vec()
    };

    let sparkline_area = Rect {
        x: chunks[1].x + 2,
        y: chunks[1].y,
        width: chunks[1].width.saturating_sub(4),
        height: chunks[1].height,
    };

    let sparkline = Sparkline::default()
        .data(&display_data)
        .max(max_value)
        .style(Style::default().fg(theme.sparkline));

    f.render_widget(sparkline, sparkline_area);
}

/// Draw action buttons hint.
fn draw_actions(f: &mut Frame, area: Rect, theme: &Theme) {
    let actions = Line::from(vec![
        Span::styled("  ", Style::default()),
        Span::styled("[s]", Style::default().fg(theme.success).add_modifier(Modifier::BOLD)),
        Span::styled(" Start  ", Style::default().fg(theme.muted)),
        Span::styled("[x]", Style::default().fg(theme.error).add_modifier(Modifier::BOLD)),
        Span::styled(" Stop  ", Style::default().fg(theme.muted)),
        Span::styled("[r]", Style::default().fg(theme.warning).add_modifier(Modifier::BOLD)),
        Span::styled(" Restart  ", Style::default().fg(theme.muted)),
        Span::styled("[Esc]", Style::default().fg(theme.accent).add_modifier(Modifier::BOLD)),
        Span::styled(" Close", Style::default().fg(theme.muted)),
    ]);

    f.render_widget(Paragraph::new(actions), area);
}

/// Draw the help modal with keybindings in two columns.
fn draw_help_modal(f: &mut Frame, _state: &AppState, theme: &Theme) {
    // Create modal area (70% width, 80% height)
    let area = centered_rect(70, 80, f.size());

    // Clear the area behind the modal
    f.render_widget(Clear, area);

    // Modal block
    let block = Block::default()
        .borders(Borders::ALL)
        .title(" Help - Keybindings ")
        .border_style(Style::default().fg(theme.accent))
        .style(Style::default().bg(theme.bg));

    f.render_widget(block.clone(), area);

    let inner = block.inner(area);

    // Split into two columns
    let columns = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Ratio(1, 2),
            Constraint::Ratio(1, 2),
        ])
        .split(inner);

    // Left column: Navigation + Service Control
    let left_lines = vec![
        Line::from(""),
        Line::from(vec![
            Span::styled("  Navigation", Style::default().fg(theme.warning).add_modifier(Modifier::BOLD)),
        ]),
        Line::from(vec![Span::styled("  ─────────────────────", Style::default().fg(theme.border))]),
        help_line("  Tab / 1,2,3", "Switch tabs", theme),
        help_line("  ↑/↓ or j/k", "Navigate services", theme),
        help_line("  PageUp/Down", "Scroll logs", theme),
        help_line("  Home/End", "Jump to start/end", theme),
        Line::from(""),
        Line::from(vec![
            Span::styled("  Service Control", Style::default().fg(theme.success).add_modifier(Modifier::BOLD)),
        ]),
        Line::from(vec![Span::styled("  ─────────────────────", Style::default().fg(theme.border))]),
        help_line("  s", "Start service", theme),
        help_line("  x", "Stop service", theme),
        help_line("  r", "Restart service", theme),
        help_line("  S", "Start ALL services", theme),
        help_line("  X", "Stop ALL services", theme),
        help_line("  R", "Restart ALL services", theme),
    ];

    f.render_widget(Paragraph::new(left_lines), columns[0]);

    // Right column: Logs & Search + Filtering + Other
    let right_lines = vec![
        Line::from(""),
        Line::from(vec![
            Span::styled("  Logs & Search", Style::default().fg(theme.log_info).add_modifier(Modifier::BOLD)),
        ]),
        Line::from(vec![Span::styled("  ─────────────────────", Style::default().fg(theme.border))]),
        help_line("  /", "Search logs", theme),
        help_line("  a", "Toggle auto-scroll", theme),
        help_line("  c", "Clear logs", theme),
        help_line("  l", "Toggle line numbers", theme),
        Line::from(""),
        Line::from(vec![
            Span::styled("  Filtering", Style::default().fg(theme.accent).add_modifier(Modifier::BOLD)),
        ]),
        Line::from(vec![Span::styled("  ─────────────────────", Style::default().fg(theme.border))]),
        help_line("  f", "Filter services by name", theme),
        help_line("  0", "Show all services", theme),
        help_line("  !", "Show running only", theme),
        help_line("  @", "Show stopped only", theme),
        help_line("  #", "Show errors only", theme),
        Line::from(""),
        Line::from(vec![
            Span::styled("  Other", Style::default().fg(theme.muted).add_modifier(Modifier::BOLD)),
        ]),
        Line::from(vec![Span::styled("  ─────────────────────", Style::default().fg(theme.border))]),
        help_line("  Enter / i", "Service details", theme),
        help_line("  h", "Show this help", theme),
        help_line("  e", "Edit Procfile (Settings)", theme),
        help_line("  Ctrl+R", "Reload Procfile", theme),
        help_line("  q", "Quit", theme),
    ];

    f.render_widget(Paragraph::new(right_lines), columns[1]);

    // Footer
    let footer_area = Rect {
        x: inner.x,
        y: inner.y + inner.height.saturating_sub(2),
        width: inner.width,
        height: 2,
    };

    let footer = Line::from(vec![
        Span::styled("  ", Style::default()),
        Span::styled("[Esc]", Style::default().fg(theme.accent).add_modifier(Modifier::BOLD)),
        Span::styled(" Close", Style::default().fg(theme.muted)),
    ]);

    f.render_widget(Paragraph::new(footer), footer_area);
}

/// Helper to create a help line with key and description.
fn help_line<'a>(key: &'a str, desc: &'a str, theme: &Theme) -> Line<'a> {
    Line::from(vec![
        Span::styled(format!("{:<14}", key), Style::default().fg(theme.accent)),
        Span::styled(desc.to_string(), Style::default().fg(theme.fg)),
    ])
}
