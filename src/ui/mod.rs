//! UI module for Deck TUI.
//!
//! Contains all rendering logic for the terminal interface.

mod logs;
mod metrics;
mod modal;
mod sidebar;
mod statusbar;
mod tabs;

use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};

use crate::state::{AppState, Tab};
use crate::theme::current_theme;

pub use logs::draw_logs;
pub use metrics::draw_metrics;
pub use modal::draw_modal;
pub use sidebar::draw_sidebar;
pub use statusbar::draw_statusbar;
pub use tabs::draw_tabs;

/// Minimum terminal width for proper display.
const MIN_WIDTH: u16 = 60;
/// Minimum terminal height for proper display.
const MIN_HEIGHT: u16 = 15;

/// Main draw function - renders the complete UI.
pub fn draw(f: &mut Frame, state: &AppState) {
    let theme = current_theme();
    let size = f.size();

    // Check minimum size
    if size.width < MIN_WIDTH || size.height < MIN_HEIGHT {
        draw_size_warning(f, size);
        return;
    }

    // Main layout: tabs at top, content in middle, status bar at bottom
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),  // Tab bar
            Constraint::Min(0),     // Main content
            Constraint::Length(1),  // Status bar
        ])
        .split(f.size());

    // Draw tab bar
    draw_tabs(f, chunks[0], state, theme);

    // Draw content based on active tab
    match state.active_tab {
        Tab::Services => draw_services_tab(f, chunks[1], state, theme),
        Tab::Metrics => draw_metrics(f, chunks[1], state, theme),
        Tab::Settings => draw_settings_tab(f, chunks[1], state, theme),
    }

    // Draw status bar
    draw_statusbar(f, chunks[2], state, theme);

    // Draw modal overlay if open
    if state.modal.is_open {
        draw_modal(f, state, theme);
    }
}

/// Draw the Services tab content (sidebar + logs).
fn draw_services_tab(f: &mut Frame, area: Rect, state: &AppState, theme: &crate::theme::Theme) {
    // Adaptive sidebar width based on terminal size
    let sidebar_constraint = if area.width < 100 {
        Constraint::Length(25) // Fixed width for narrow terminals
    } else {
        Constraint::Ratio(1, 5) // 20% for wide terminals
    };

    let chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            sidebar_constraint,
            Constraint::Min(0), // Logs take remaining space
        ])
        .split(area);

    draw_sidebar(f, chunks[0], state, theme);
    draw_logs(f, chunks[1], state, theme);
}

/// Draw a warning when terminal is too small.
fn draw_size_warning(f: &mut Frame, area: Rect) {
    let theme = current_theme();

    let warning_lines = vec![
        Line::from(""),
        Line::from(vec![
            Span::styled("  Terminal too small", Style::default().fg(theme.warning).add_modifier(Modifier::BOLD)),
        ]),
        Line::from(""),
        Line::from(vec![
            Span::styled(format!("  Minimum size: {}x{}", MIN_WIDTH, MIN_HEIGHT), Style::default().fg(theme.muted)),
        ]),
        Line::from(vec![
            Span::styled(format!("  Current size: {}x{}", area.width, area.height), Style::default().fg(theme.muted)),
        ]),
        Line::from(""),
        Line::from(vec![
            Span::styled("  Please resize your terminal.", Style::default().fg(theme.fg)),
        ]),
    ];

    let block = Block::default()
        .borders(Borders::ALL)
        .title(" Deck ")
        .border_style(Style::default().fg(theme.warning));

    let paragraph = Paragraph::new(warning_lines).block(block);
    f.render_widget(paragraph, area);
}

/// Draw the Settings tab content - shows Procfile and keybindings.
fn draw_settings_tab(f: &mut Frame, area: Rect, state: &AppState, theme: &crate::theme::Theme) {
    use crate::state::InputMode;

    // If in edit mode, show editor fullscreen
    if state.input_mode == InputMode::ProcfileEdit {
        draw_procfile_editor(f, area, state, theme);
        return;
    }

    let chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Ratio(1, 2),  // Procfile
            Constraint::Ratio(1, 2),  // Keybindings
        ])
        .split(area);

    // Left side - Procfile viewer
    let procfile_path = state.procfile_path.as_ref()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "Procfile".to_string());

    let procfile_title = format!(" Procfile: {} ", procfile_path);

    let mut procfile_lines: Vec<Line> = state.procfile_contents
        .lines()
        .enumerate()
        .map(|(i, line)| {
            let line_num = Span::styled(
                format!("{:>3} │ ", i + 1),
                Style::default().fg(theme.muted),
            );

            if line.starts_with('#') {
                Line::from(vec![
                    line_num,
                    Span::styled(line.to_string(), Style::default().fg(theme.muted))
                ])
            } else if line.contains(':') {
                let parts: Vec<&str> = line.splitn(2, ':').collect();
                if parts.len() == 2 {
                    let svc_idx = state.services.iter().position(|s| s.name == parts[0].trim());
                    let svc_color = svc_idx.map(|idx| crate::state::service_color(idx)).unwrap_or(theme.fg);
                    Line::from(vec![
                        line_num,
                        Span::styled(parts[0].to_string(), Style::default().fg(svc_color).add_modifier(Modifier::BOLD)),
                        Span::styled(":".to_string(), Style::default().fg(theme.muted)),
                        Span::styled(parts[1].to_string(), Style::default().fg(theme.fg)),
                    ])
                } else {
                    Line::from(vec![line_num, Span::styled(line.to_string(), Style::default().fg(theme.fg))])
                }
            } else {
                Line::from(vec![line_num, Span::styled(line.to_string(), Style::default().fg(theme.fg))])
            }
        })
        .collect();

    // Add hints at bottom
    procfile_lines.push(Line::from(""));
    procfile_lines.push(Line::from(vec![
        Span::styled("  Press ".to_string(), Style::default().fg(theme.muted)),
        Span::styled("e".to_string(), Style::default().fg(theme.accent).add_modifier(Modifier::BOLD)),
        Span::styled(" to edit  |  ".to_string(), Style::default().fg(theme.muted)),
        Span::styled("Ctrl+R".to_string(), Style::default().fg(theme.accent).add_modifier(Modifier::BOLD)),
        Span::styled(" to reload".to_string(), Style::default().fg(theme.muted)),
    ]));

    let procfile_block = Block::default()
        .borders(Borders::ALL)
        .title(Span::styled(procfile_title, Style::default().fg(theme.accent)))
        .border_style(Style::default().fg(theme.border));

    let procfile_widget = Paragraph::new(procfile_lines)
        .block(procfile_block)
        .style(Style::default().fg(theme.fg));

    f.render_widget(procfile_widget, chunks[0]);

    // Right side - Keybindings
    let keybindings = vec![
        Line::from(""),
        Line::from(vec![
            Span::styled("  Keybindings".to_string(), Style::default().fg(theme.accent).add_modifier(Modifier::BOLD)),
        ]),
        Line::from(vec![Span::styled("  ════════════════════════════".to_string(), Style::default().fg(theme.border))]),
        Line::from(""),
        Line::from(vec![
            Span::styled("  Navigation".to_string(), Style::default().fg(theme.warning).add_modifier(Modifier::BOLD)),
        ]),
        keybinding_line("  Tab / 1,2,3", "Switch tabs", theme),
        keybinding_line("  ↑/↓ or j/k", "Navigate services", theme),
        keybinding_line("  PageUp/Down", "Scroll logs", theme),
        keybinding_line("  Home/End", "Jump to start/end", theme),
        Line::from(""),
        Line::from(vec![
            Span::styled("  Service Control".to_string(), Style::default().fg(theme.success).add_modifier(Modifier::BOLD)),
        ]),
        keybinding_line("  s", "Start service", theme),
        keybinding_line("  x", "Stop service", theme),
        keybinding_line("  r", "Restart service", theme),
        keybinding_line("  S", "Start ALL", theme),
        keybinding_line("  X", "Stop ALL", theme),
        keybinding_line("  R", "Restart ALL", theme),
        Line::from(""),
        Line::from(vec![
            Span::styled("  Logs & Search".to_string(), Style::default().fg(theme.log_info).add_modifier(Modifier::BOLD)),
        ]),
        keybinding_line("  /", "Search logs", theme),
        keybinding_line("  a", "Toggle auto-scroll", theme),
        keybinding_line("  c", "Clear logs", theme),
        keybinding_line("  l", "Toggle line numbers", theme),
        Line::from(""),
        Line::from(vec![
            Span::styled("  Other".to_string(), Style::default().fg(theme.muted).add_modifier(Modifier::BOLD)),
        ]),
        keybinding_line("  Enter / i", "Service details", theme),
        keybinding_line("  h", "Help", theme),
        keybinding_line("  Ctrl+R", "Reload Procfile", theme),
        keybinding_line("  q", "Quit", theme),
    ];

    let keybindings_block = Block::default()
        .borders(Borders::ALL)
        .title(Span::styled(" Help ", Style::default().fg(theme.accent)))
        .border_style(Style::default().fg(theme.border));

    let keybindings_widget = Paragraph::new(keybindings)
        .block(keybindings_block);

    f.render_widget(keybindings_widget, chunks[1]);
}

/// Draw the Procfile editor.
fn draw_procfile_editor(f: &mut Frame, area: Rect, state: &AppState, theme: &crate::theme::Theme) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(0),      // Editor
            Constraint::Length(2),   // Instructions
        ])
        .split(area);

    // Editor title with dirty indicator
    let procfile_path = state.procfile_path.as_ref()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "Procfile".to_string());

    let dirty_indicator = if state.procfile_dirty { " *" } else { "" };
    let title = format!(" Editing: {}{} ", procfile_path, dirty_indicator);

    let block = Block::default()
        .borders(Borders::ALL)
        .title(Span::styled(title, Style::default().fg(theme.accent).add_modifier(Modifier::BOLD)))
        .border_style(Style::default().fg(theme.accent));

    let inner = block.inner(chunks[0]);
    f.render_widget(block, chunks[0]);

    // Calculate visible lines
    let visible_height = inner.height as usize;
    let total_lines = state.procfile_edit_buffer.len();
    let scroll = state.procfile_scroll;
    let cursor_line = state.procfile_cursor.0;

    // Build editor lines with syntax highlighting
    let mut editor_lines: Vec<Line> = Vec::new();

    for (i, line) in state.procfile_edit_buffer.iter().enumerate().skip(scroll).take(visible_height) {
        let line_num = Span::styled(
            format!("{:>3} │ ", i + 1),
            Style::default().fg(theme.muted),
        );

        let is_cursor_line = i == cursor_line;

        // Syntax highlighting
        let line_content = if line.starts_with('#') {
            // Comment line
            Span::styled(line.clone(), Style::default().fg(theme.muted))
        } else if line.contains(':') {
            // Service definition - show full line, syntax coloring happens at render
            let parts: Vec<&str> = line.splitn(2, ':').collect();
            if parts.len() == 2 {
                let svc_idx = state.services.iter().position(|s| s.name == parts[0].trim());
                let svc_color = svc_idx.map(|idx| crate::state::service_color(idx)).unwrap_or(theme.success);
                // For cursor line, we'll show the raw text
                if is_cursor_line {
                    Span::styled(line.clone(), Style::default().fg(theme.fg))
                } else {
                    Span::styled(line.clone(), Style::default().fg(svc_color))
                }
            } else {
                Span::styled(line.clone(), Style::default().fg(theme.fg))
            }
        } else {
            Span::styled(line.clone(), Style::default().fg(theme.fg))
        };

        // Highlight cursor line
        let line_style = if is_cursor_line {
            Style::default().bg(theme.highlight_bg)
        } else {
            Style::default()
        };

        editor_lines.push(Line::from(vec![line_num, line_content]).style(line_style));
    }

    let paragraph = Paragraph::new(editor_lines);
    f.render_widget(paragraph, inner);

    // Show cursor
    let cursor_x = inner.x + 6 + state.procfile_cursor.1 as u16; // 6 = line number width
    let cursor_y = inner.y + (cursor_line - scroll) as u16;
    if cursor_y >= inner.y && cursor_y < inner.y + inner.height {
        f.set_cursor(cursor_x.min(inner.x + inner.width - 1), cursor_y);
    }

    // Instructions bar
    let instructions = Line::from(vec![
        Span::styled(" ", Style::default()),
        Span::styled("[Ctrl+S]", Style::default().fg(theme.success).add_modifier(Modifier::BOLD)),
        Span::styled(" Save  ", Style::default().fg(theme.muted)),
        Span::styled("[Esc]", Style::default().fg(theme.warning).add_modifier(Modifier::BOLD)),
        Span::styled(" Cancel  ", Style::default().fg(theme.muted)),
        Span::styled("[Ctrl+R]", Style::default().fg(theme.accent).add_modifier(Modifier::BOLD)),
        Span::styled(" Save & Reload", Style::default().fg(theme.muted)),
    ]);

    let instructions_block = Block::default()
        .borders(Borders::TOP);

    let instructions_widget = Paragraph::new(instructions)
        .block(instructions_block);

    f.render_widget(instructions_widget, chunks[1]);
}

/// Helper to create a keybinding line.
fn keybinding_line<'a>(key: &'a str, desc: &'a str, theme: &crate::theme::Theme) -> ratatui::text::Line<'a> {
    use ratatui::style::Style;
    use ratatui::text::{Line, Span};

    Line::from(vec![
        Span::styled(format!("{:<14}", key), Style::default().fg(theme.accent)),
        Span::styled(desc.to_string(), Style::default().fg(theme.fg)),
    ])
}

/// Helper to create a centered rect for modals.
pub fn centered_rect(percent_x: u16, percent_y: u16, r: Rect) -> Rect {
    let popup_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(r);

    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(popup_layout[1])[1]
}
