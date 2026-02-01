//! Tab bar component - navigation between different views.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Tabs as RataTabs};

use crate::state::{AppState, Tab};
use crate::theme::Theme;

/// Draw the tab bar at the top of the screen.
pub fn draw_tabs(f: &mut Frame, area: Rect, state: &AppState, theme: &Theme) {
    let titles: Vec<Line> = [Tab::Services, Tab::Metrics, Tab::Settings]
        .iter()
        .enumerate()
        .map(|(i, tab)| {
            let is_active = state.active_tab == *tab;

            // Create tab label with keyboard shortcut hint
            let shortcut = format!("[{}] ", i + 1);
            let title = tab.title();

            if is_active {
                Line::from(vec![
                    Span::styled(shortcut, Style::default().fg(theme.tab_active)),
                    Span::styled(
                        title,
                        Style::default()
                            .fg(theme.tab_active)
                            .add_modifier(Modifier::BOLD),
                    ),
                ])
            } else {
                Line::from(vec![
                    Span::styled(shortcut, Style::default().fg(theme.tab_inactive)),
                    Span::styled(title, Style::default().fg(theme.tab_inactive)),
                ])
            }
        })
        .collect();

    let selected = match state.active_tab {
        Tab::Services => 0,
        Tab::Metrics => 1,
        Tab::Settings => 2,
    };

    let block = Block::default()
        .borders(Borders::ALL)
        .title(" Deck ")
        .border_style(Style::default().fg(theme.border));

    let tabs = RataTabs::new(titles)
        .block(block)
        .select(selected)
        .style(Style::default().fg(theme.fg))
        .highlight_style(
            Style::default()
                .fg(theme.tab_active)
                .add_modifier(Modifier::BOLD),
        )
        .divider(Span::styled(" │ ", Style::default().fg(theme.border)));

    f.render_widget(tabs, area);
}
