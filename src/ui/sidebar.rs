//! Sidebar component - service list with status indicators and details box.

use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, List, ListItem, ListState, Paragraph};

use crate::state::{AppState, ServiceIndex, ServiceStatus, service_color};
use crate::theme::Theme;

/// Draw the sidebar with service list and details box.
pub fn draw_sidebar(f: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    // Split sidebar into list and details
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(5),       // Service list
            Constraint::Length(10),   // Details section
        ])
        .split(area);

    draw_service_list(f, chunks[0], state, theme);
    draw_service_details(f, chunks[1], state, theme);
}

/// Truncate a string to fit width, adding ellipsis if needed.
fn truncate_name(name: &str, max_width: usize) -> String {
    if name.len() <= max_width {
        name.to_string()
    } else if max_width > 2 {
        format!("{}..", &name[..max_width - 2])
    } else {
        name[..max_width].to_string()
    }
}

/// Draw the service list with status indicators.
fn draw_service_list(f: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    let filtered = state.filtered_services();

    // Calculate max name width based on area (leave room for status, color block, and stats)
    // Format: "▶ ● █ name stats" where stats is approximately " 99% 999MB"
    let available_width = area.width.saturating_sub(2) as usize; // borders
    let prefix_width = 6; // "▶ ● █ "
    let stats_width = 12; // " 99% 999MB"
    let max_name_width = available_width.saturating_sub(prefix_width + stats_width).max(4);

    let items: Vec<ListItem> = filtered
        .iter()
        .map(|(idx, service)| {
            let svc_color = service_color(*idx);

            // Status indicator
            let (status_symbol, status_color) = match service.status {
                ServiceStatus::Running => ("●", theme.success),
                ServiceStatus::Stopped => ("○", theme.muted),
                ServiceStatus::Error => ("✖", theme.error),
            };

            // CPU/MEM mini stats
            let stats = format!(
                " {:.0}% {}MB",
                service.cpu_usage,
                service.mem_usage / 1024 / 1024
            );

            // Truncate name for narrow terminals
            let display_name = truncate_name(&service.name, max_name_width);

            let content = Line::from(vec![
                Span::styled(format!("{} ", status_symbol), Style::default().fg(status_color)),
                Span::styled("█ ", Style::default().fg(svc_color)),
                Span::styled(display_name, Style::default().fg(theme.fg)),
                Span::styled(stats, Style::default().fg(theme.muted)),
            ]);

            ListItem::new(content)
        })
        .collect();

    // Highlight style for selection
    let selected_style = Style::default()
        .add_modifier(Modifier::BOLD)
        .bg(theme.highlight_bg)
        .fg(theme.highlight_fg);

    let running = state.running_count();
    let total = state.services.len();
    let title = format!(" Services ({}/{}) ", running, total);

    let list = List::new(items)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(Span::styled(title, Style::default().fg(theme.accent).add_modifier(Modifier::BOLD)))
                .border_style(Style::default().fg(theme.border)),
        )
        .highlight_style(selected_style)
        .highlight_symbol("▶ ");

    // Convert selected_index to filtered index
    let mut list_state = ListState::default();
    if let Some(ServiceIndex(idx)) = state.selected_index {
        if let Some(pos) = filtered.iter().position(|(i, _)| *i == idx) {
            list_state.select(Some(pos));
        }
    }

    f.render_stateful_widget(list, area, &mut list_state);
}

/// Draw service details box for the selected service.
fn draw_service_details(f: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    let block = Block::default()
        .borders(Borders::ALL)
        .title(Span::styled(" Details ", Style::default().fg(theme.accent)))
        .border_style(Style::default().fg(theme.border));

    let inner = block.inner(area);
    f.render_widget(block, area);

    // Get selected service
    let service = match state.selected_index {
        Some(ServiceIndex(idx)) => state.services.get(idx),
        None => None,
    };

    let Some(service) = service else {
        let msg = Paragraph::new("  Select a service")
            .style(Style::default().fg(theme.muted));
        f.render_widget(msg, inner);
        return;
    };

    // Status line
    let (status_text, status_color) = match service.status {
        ServiceStatus::Running => ("Running", theme.success),
        ServiceStatus::Stopped => ("Stopped", theme.muted),
        ServiceStatus::Error => ("Error", theme.error),
    };

    // Port display
    let port_display = service.port
        .map(|p| format!(":{}", p))
        .unwrap_or_else(|| "-".to_string());

    // PID display
    let pid_display = service.pid
        .map(|p| p.to_string())
        .unwrap_or_else(|| "-".to_string());

    // Memory in MB
    let mem_mb = service.mem_usage / 1024 / 1024;

    let lines = vec![
        Line::from(vec![
            Span::styled(" Status: ", Style::default().fg(theme.muted)),
            Span::styled(status_text, Style::default().fg(status_color).add_modifier(Modifier::BOLD)),
        ]),
        Line::from(vec![
            Span::styled(" Port:   ", Style::default().fg(theme.muted)),
            Span::styled(port_display, Style::default().fg(theme.fg)),
        ]),
        Line::from(vec![
            Span::styled(" PID:    ", Style::default().fg(theme.muted)),
            Span::styled(pid_display, Style::default().fg(theme.fg)),
        ]),
        Line::from(vec![
            Span::styled(" CPU:    ", Style::default().fg(theme.muted)),
            Span::styled(format!("{:.1}%", service.cpu_usage), Style::default().fg(theme.fg)),
        ]),
        Line::from(vec![
            Span::styled(" Memory: ", Style::default().fg(theme.muted)),
            Span::styled(format!("{}MB", mem_mb), Style::default().fg(theme.fg)),
        ]),
        Line::from(vec![
            Span::styled(" Uptime: ", Style::default().fg(theme.muted)),
            Span::styled(service.uptime(), Style::default().fg(theme.fg)),
        ]),
    ];

    let paragraph = Paragraph::new(lines);
    f.render_widget(paragraph, inner);
}
