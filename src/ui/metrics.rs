//! Metrics dashboard view - system-wide and per-service resource monitoring.

use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Gauge, Paragraph, Sparkline};

use crate::state::{AppState, ServiceStatus, service_color};
use crate::theme::Theme;

/// Draw the metrics dashboard.
pub fn draw_metrics(f: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(5),  // System overview
            Constraint::Min(0),     // Per-service metrics
        ])
        .split(area);

    draw_system_overview(f, chunks[0], state, theme);
    draw_service_metrics(f, chunks[1], state, theme);
}

/// Draw system-wide overview stats.
fn draw_system_overview(f: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    let block = Block::default()
        .borders(Borders::ALL)
        .title(" System Overview ")
        .border_style(Style::default().fg(theme.border));

    let inner = block.inner(area);
    f.render_widget(block, area);

    let chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Ratio(1, 4),  // Running services
            Constraint::Ratio(1, 4),  // Total CPU
            Constraint::Ratio(1, 4),  // Total Memory
            Constraint::Ratio(1, 4),  // Uptime
        ])
        .split(inner);

    // Running services
    let running = state.running_count();
    let total = state.services.len();
    let ratio = if total > 0 { running as f64 / total as f64 } else { 0.0 };

    let gauge = Gauge::default()
        .block(Block::default().title(" Services "))
        .gauge_style(Style::default().fg(theme.success))
        .ratio(ratio)
        .label(format!("{}/{}", running, total));
    f.render_widget(gauge, chunks[0]);

    // Total CPU gauge
    let cpu = state.total_cpu().min(100.0);
    let cpu_color = if cpu > 80.0 { theme.error } else if cpu > 50.0 { theme.warning } else { theme.success };
    let cpu_gauge = Gauge::default()
        .block(Block::default().title(" CPU "))
        .gauge_style(Style::default().fg(cpu_color))
        .ratio((cpu / 100.0) as f64)
        .label(format!("{:.1}%", cpu));
    f.render_widget(cpu_gauge, chunks[1]);

    // Total Memory
    let mem = state.total_memory();
    let mem_mb = mem / 1024 / 1024;
    let mem_str = if mem_mb >= 1024 {
        format!("{:.1}GB", mem_mb as f64 / 1024.0)
    } else {
        format!("{}MB", mem_mb)
    };

    let mem_info = Paragraph::new(vec![
        Line::from(""),
        Line::from(vec![
            Span::styled("  Memory: ", Style::default().fg(theme.muted)),
            Span::styled(mem_str, Style::default().fg(theme.fg).add_modifier(Modifier::BOLD)),
        ]),
    ])
    .block(Block::default().title(" Memory "));
    f.render_widget(mem_info, chunks[2]);

    // Uptime
    let uptime = state.uptime();
    let uptime_info = Paragraph::new(vec![
        Line::from(""),
        Line::from(vec![
            Span::styled("  Uptime: ", Style::default().fg(theme.muted)),
            Span::styled(uptime, Style::default().fg(theme.fg).add_modifier(Modifier::BOLD)),
        ]),
    ])
    .block(Block::default().title(" Uptime "));
    f.render_widget(uptime_info, chunks[3]);
}

/// Draw per-service metrics with sparklines.
fn draw_service_metrics(f: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    let block = Block::default()
        .borders(Borders::ALL)
        .title(" Service Metrics ")
        .border_style(Style::default().fg(theme.border));

    let inner = block.inner(area);
    f.render_widget(block, area);

    if state.services.is_empty() {
        let msg = Paragraph::new("No services configured.")
            .style(Style::default().fg(theme.muted));
        f.render_widget(msg, inner);
        return;
    }

    // Get services with metrics (running or with history)
    let services_with_metrics: Vec<_> = state.services.iter()
        .enumerate()
        .filter(|(_, s)| s.status == ServiceStatus::Running || !s.metrics_history.cpu_history.is_empty())
        .collect();

    if services_with_metrics.is_empty() {
        let msg = Paragraph::new("No running services. Start services to see metrics.")
            .style(Style::default().fg(theme.muted));
        f.render_widget(msg, inner);
        return;
    }

    // Create a grid layout for services (2 columns)
    let rows = (services_with_metrics.len() + 1) / 2;
    let row_height = (inner.height / rows.max(1) as u16).max(6);

    let row_constraints: Vec<Constraint> = (0..rows)
        .map(|_| Constraint::Length(row_height))
        .collect();

    let row_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints(row_constraints)
        .split(inner);

    for (row_idx, chunk) in row_chunks.iter().enumerate() {
        let col_chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Ratio(1, 2), Constraint::Ratio(1, 2)])
            .split(*chunk);

        for col in 0..2 {
            let service_idx = row_idx * 2 + col;
            if service_idx < services_with_metrics.len() {
                let (idx, service) = services_with_metrics[service_idx];
                draw_service_card(f, col_chunks[col], idx, service, theme);
            }
        }
    }
}

/// Draw a single service's metrics card with CPU and memory sparklines.
fn draw_service_card(f: &mut Frame, area: Rect, idx: usize, service: &crate::state::Service, theme: &Theme) {
    let svc_color = service_color(idx);

    let status_indicator = match service.status {
        ServiceStatus::Running => ("●", theme.success),
        ServiceStatus::Stopped => ("○", theme.muted),
        ServiceStatus::Error => ("✖", theme.error),
    };

    let title = format!(" {} {} ", status_indicator.0, service.name);

    let block = Block::default()
        .borders(Borders::ALL)
        .title(Span::styled(title, Style::default().fg(status_indicator.1)))
        .border_style(Style::default().fg(theme.border));

    let inner = block.inner(area);
    f.render_widget(block, area);

    // Split into CPU and Memory sections
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Ratio(1, 2),  // CPU
            Constraint::Ratio(1, 2),  // Memory
        ])
        .split(inner);

    // CPU section
    draw_metric_sparkline(
        f,
        chunks[0],
        "CPU",
        &service.metrics_history.cpu_as_slice(),
        1000, // max 100% * 10
        format!("{:.1}%", service.cpu_usage),
        svc_color,
        theme,
    );

    // Memory section
    let mem_data = service.metrics_history.mem_as_slice();
    let max_mem = mem_data.iter().max().copied().unwrap_or(1024).max(1024);
    let mem_mb = service.mem_usage / 1024 / 1024;
    draw_metric_sparkline(
        f,
        chunks[1],
        "MEM",
        &mem_data,
        max_mem,
        format!("{}MB", mem_mb),
        svc_color,
        theme,
    );
}

/// Draw a metric label with sparkline and current value.
fn draw_metric_sparkline(
    f: &mut Frame,
    area: Rect,
    label: &str,
    data: &[u64],
    max_value: u64,
    current_value: String,
    color: ratatui::style::Color,
    theme: &Theme,
) {
    if area.height < 2 {
        return;
    }

    // Split into label line and sparkline
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),  // Label
            Constraint::Min(1),     // Sparkline
        ])
        .split(area);

    // Label with current value
    let label_line = Line::from(vec![
        Span::styled(format!(" {}: ", label), Style::default().fg(theme.muted)),
        Span::styled(current_value, Style::default().fg(color).add_modifier(Modifier::BOLD)),
    ]);
    f.render_widget(Paragraph::new(label_line), chunks[0]);

    // Sparkline
    let display_data: Vec<u64> = if data.is_empty() {
        vec![0; 30]
    } else {
        data.to_vec()
    };

    let sparkline_area = Rect {
        x: chunks[1].x + 1,
        y: chunks[1].y,
        width: chunks[1].width.saturating_sub(2),
        height: chunks[1].height,
    };

    if sparkline_area.width > 2 {
        let sparkline = Sparkline::default()
            .data(&display_data)
            .max(max_value)
            .style(Style::default().fg(color));

        f.render_widget(sparkline, sparkline_area);
    }
}
