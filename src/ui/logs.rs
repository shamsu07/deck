//! Log panel component - displays service logs with search and scroll support.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph, Scrollbar, ScrollbarOrientation, ScrollbarState};

use crate::state::{AppState, InputMode, ServiceIndex, service_color};
use crate::theme::Theme;

/// Draw the log panel for the selected service.
pub fn draw_logs(f: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    if let Some(ServiceIndex(idx)) = state.selected_index {
        if let Some(service) = state.services.get(idx) {
            let svc_color = service_color(idx);

            // Header with service info
            let title = format!(
                " {} │ CPU: {:.1}% │ MEM: {}MB │ {} ",
                service.name,
                service.cpu_usage,
                service.mem_usage / 1024 / 1024,
                service.uptime()
            );

            let log_block = Block::default()
                .borders(Borders::ALL)
                .title(Span::styled(title, Style::default().fg(svc_color).add_modifier(Modifier::BOLD)))
                .border_style(Style::default().fg(theme.border));

            let inner_area = log_block.inner(area);
            let visible_height = inner_area.height as usize;
            let total_lines = service.logs.len();

            // Convert logs to styled lines
            let log_lines: Vec<Line> = service
                .logs
                .iter()
                .enumerate()
                .map(|(i, line)| style_log_line(line, i, state, theme, svc_color))
                .collect();

            // Calculate scroll position
            let scroll_position = if state.log_view.auto_scroll {
                // Auto-scroll to bottom
                total_lines.saturating_sub(visible_height)
            } else {
                // Manual scroll - scroll_offset is from top
                state.log_view.scroll_offset.min(total_lines.saturating_sub(visible_height))
            };

            let paragraph = Paragraph::new(log_lines)
                .block(log_block)
                .scroll((scroll_position as u16, 0))
                .style(Style::default().fg(theme.fg));

            f.render_widget(paragraph, area);

            // Draw scrollbar if there's content to scroll
            if total_lines > visible_height {
                let scrollbar = Scrollbar::new(ScrollbarOrientation::VerticalRight)
                    .begin_symbol(Some("▲"))
                    .end_symbol(Some("▼"))
                    .track_symbol(Some("│"))
                    .thumb_symbol("█");

                let mut scrollbar_state = ScrollbarState::new(total_lines)
                    .position(scroll_position)
                    .viewport_content_length(visible_height);

                let scrollbar_area = Rect {
                    x: area.x + area.width - 1,
                    y: area.y + 1,
                    width: 1,
                    height: area.height - 2,
                };

                f.render_stateful_widget(scrollbar, scrollbar_area, &mut scrollbar_state);

                // Show scroll indicator
                let scroll_pct = if total_lines > visible_height {
                    (scroll_position * 100) / total_lines.saturating_sub(visible_height).max(1)
                } else {
                    100
                };

                let scroll_mode = if state.log_view.auto_scroll { "AUTO" } else { "MANUAL" };
                let indicator = format!(" {} {}% ", scroll_mode, scroll_pct);

                let indicator_area = Rect {
                    x: area.x + area.width - indicator.len() as u16 - 2,
                    y: area.y,
                    width: indicator.len() as u16,
                    height: 1,
                };

                f.render_widget(
                    Paragraph::new(Span::styled(
                        indicator,
                        Style::default().fg(theme.accent).add_modifier(Modifier::BOLD),
                    )),
                    indicator_area,
                );
            }
        }
    } else {
        // Fallback when no service selected
        let block = Block::default()
            .borders(Borders::ALL)
            .title(" Logs ")
            .border_style(Style::default().fg(theme.border));

        let paragraph = Paragraph::new("No service selected. Use ↑/↓ to navigate.")
            .block(block)
            .style(Style::default().fg(theme.muted));

        f.render_widget(paragraph, area);
    }

    // Draw search bar if in search mode
    if state.input_mode == InputMode::Search {
        draw_search_bar(f, area, state, theme);
    }
}

/// Style a single log line with syntax highlighting.
fn style_log_line<'a>(line: &'a str, line_idx: usize, state: &AppState, theme: &Theme, svc_color: Color) -> Line<'a> {
    let mut spans = Vec::new();

    // Add line number if enabled
    if state.log_view.show_line_numbers {
        spans.push(Span::styled(
            format!("{:>4} │ ", line_idx + 1),
            Style::default().fg(theme.muted),
        ));
    }

    // Check if this line matches search query
    let is_match = if !state.log_view.search_query.is_empty() {
        line.to_lowercase().contains(&state.log_view.search_query.to_lowercase())
    } else {
        false
    };

    // Determine log level and style
    let style = if is_match {
        Style::default().fg(theme.accent).add_modifier(Modifier::BOLD | Modifier::REVERSED)
    } else if line.starts_with("▶") {
        // Start message
        Style::default().fg(theme.success).add_modifier(Modifier::BOLD)
    } else if line.starts_with("■") {
        // Stop message
        Style::default().fg(theme.warning)
    } else if line.starts_with("✖") || line.starts_with("⚠") {
        // Error/warning message
        Style::default().fg(theme.error)
    } else {
        // Detect log levels
        let lower = line.to_lowercase();
        if lower.contains("error") || lower.contains("[err]") || lower.contains("fatal") || lower.contains("exception") {
            Style::default().fg(theme.log_error)
        } else if lower.contains("warn") || lower.contains("[wrn]") {
            Style::default().fg(theme.log_warn)
        } else if lower.contains("info") || lower.contains("[inf]") {
            Style::default().fg(theme.log_info)
        } else if lower.contains("debug") || lower.contains("[dbg]") || lower.contains("trace") {
            Style::default().fg(theme.log_debug)
        } else {
            Style::default().fg(theme.fg)
        }
    };

    spans.push(Span::styled(line.to_string(), style));

    Line::from(spans)
}

/// Draw search bar at bottom of log area.
fn draw_search_bar(f: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    let search_area = Rect {
        x: area.x + 1,
        y: area.y + area.height - 2,
        width: area.width - 2,
        height: 1,
    };

    let search_text = format!("/{}", state.log_view.search_query);
    let matches_text = if !state.log_view.search_matches.is_empty() {
        format!(
            " ({}/{})",
            state.log_view.current_match + 1,
            state.log_view.search_matches.len()
        )
    } else if !state.log_view.search_query.is_empty() {
        " (no matches)".to_string()
    } else {
        String::new()
    };

    let cursor = "█";

    let line = Line::from(vec![
        Span::styled(search_text, Style::default().fg(theme.accent)),
        Span::styled(cursor, Style::default().fg(theme.accent).add_modifier(Modifier::SLOW_BLINK)),
        Span::styled(matches_text, Style::default().fg(theme.muted)),
    ]);

    f.render_widget(
        Paragraph::new(line).style(Style::default().bg(theme.highlight_bg)),
        search_area,
    );
}
