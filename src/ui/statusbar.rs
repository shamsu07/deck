//! Status bar component - bottom bar with system stats and help.

use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

use crate::state::{AppState, InputMode};
use crate::theme::Theme;

/// Draw the status bar at the bottom of the screen.
pub fn draw_statusbar(f: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    let chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Min(0),      // Left: stats
            Constraint::Length(20),  // Right: help hint
        ])
        .split(area);

    draw_stats(f, chunks[0], state, theme);
    draw_help_hint(f, chunks[1], state, theme);
}

/// Draw system stats on the left side.
fn draw_stats(f: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    let running = state.running_count();
    let total = state.services.len();
    let cpu = state.total_cpu();
    let mem_bytes = state.total_memory();
    let mem_mb = mem_bytes / 1024 / 1024;
    let uptime = state.uptime();

    // Format memory with appropriate units
    let mem_str = if mem_mb >= 1024 {
        format!("{:.1}GB", mem_mb as f64 / 1024.0)
    } else {
        format!("{}MB", mem_mb)
    };

    // Get current time
    let now = chrono::Local::now();
    let time_str = now.format("%H:%M:%S").to_string();

    let spans = vec![
        Span::styled(" ", Style::default()),
        // Running count
        Span::styled(
            format!("{}/{}", running, total),
            Style::default()
                .fg(if running == total { theme.success } else { theme.warning })
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(" Running", Style::default().fg(theme.muted)),
        Span::styled(" │ ", Style::default().fg(theme.border)),
        // CPU
        Span::styled("CPU: ", Style::default().fg(theme.muted)),
        Span::styled(
            format!("{:.1}%", cpu),
            Style::default().fg(if cpu > 80.0 { theme.error } else if cpu > 50.0 { theme.warning } else { theme.fg }),
        ),
        Span::styled(" │ ", Style::default().fg(theme.border)),
        // Memory
        Span::styled("MEM: ", Style::default().fg(theme.muted)),
        Span::styled(mem_str, Style::default().fg(theme.fg)),
        Span::styled(" │ ", Style::default().fg(theme.border)),
        // Uptime
        Span::styled("Up: ", Style::default().fg(theme.muted)),
        Span::styled(uptime, Style::default().fg(theme.fg)),
        Span::styled(" │ ", Style::default().fg(theme.border)),
        // Time
        Span::styled(time_str, Style::default().fg(theme.muted)),
    ];

    f.render_widget(
        Paragraph::new(Line::from(spans)).style(Style::default().bg(theme.tab_bg)),
        area,
    );
}

/// Draw help hint on the right side.
fn draw_help_hint(f: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    let hint = match state.input_mode {
        InputMode::Normal => "h: Help │ q: Quit",
        InputMode::Search => "Enter: Search │ Esc: Cancel",
        InputMode::Filter => "Enter: Filter │ Esc: Cancel",
        InputMode::ProcfileEdit => "Ctrl+S: Save │ Ctrl+R: Save & Reload │ Esc: Cancel",
    };

    let line = Line::from(Span::styled(
        hint,
        Style::default().fg(theme.muted),
    ));

    f.render_widget(
        Paragraph::new(line)
            .style(Style::default().bg(theme.tab_bg))
            .alignment(ratatui::layout::Alignment::Right),
        area,
    );
}
