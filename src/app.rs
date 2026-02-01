//! Application controller - event loop and input handling.

use crate::process::{ProcessAction, ProcessEvent};
use crate::state::{AppState, InputMode, ServiceIndex, ServiceStatus, Tab};
use crate::ui;
use anyhow::{Context, Result};
use crossterm::{
    event::{self, Event, KeyCode, KeyEventKind, KeyModifiers},
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use ratatui::{Terminal, backend::CrosstermBackend};
use std::{io, time::Duration};
use tokio::sync::mpsc;

#[cfg(unix)]
use tokio::signal::unix::{signal, SignalKind};

/// The application controller.
pub struct App {
    /// The shared state of the application.
    state: AppState,
    tx_action: mpsc::Sender<ProcessAction>,
    rx_event: mpsc::Receiver<ProcessEvent>,
}

impl App {
    /// Creates a new App instance with the given state.
    pub fn new(
        state: AppState,
        tx_action: mpsc::Sender<ProcessAction>,
        rx_event: mpsc::Receiver<ProcessEvent>,
    ) -> Self {
        Self {
            state,
            tx_action,
            rx_event,
        }
    }

    /// The main entry point for the TUI.
    /// Sets up the terminal, runs the event loop, and restores the terminal on exit.
    pub async fn run(&mut self) -> Result<()> {
        // 1. Terminal Setup
        enable_raw_mode().context("Failed to enable raw mode")?;
        let mut stdout = io::stdout();
        execute!(stdout, EnterAlternateScreen).context("Failed to enter alternate screen")?;

        let backend = CrosstermBackend::new(stdout);
        let mut terminal = Terminal::new(backend).context("Failed to create terminal backend")?;

        // 2. Run the Event Loop
        let run_result = self.run_loop(&mut terminal).await;

        // 3. Terminal Teardown (always runs, even on error)
        disable_raw_mode().context("Failed to disable raw mode")?;
        execute!(terminal.backend_mut(), LeaveAlternateScreen)
            .context("Failed to leave alternate screen")?;
        terminal.show_cursor().context("Failed to show cursor")?;

        run_result
    }

    /// The core event loop.
    #[cfg(unix)]
    async fn run_loop(
        &mut self,
        terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    ) -> Result<()> {
        // Set up signal handlers
        let mut sigterm = signal(SignalKind::terminate())?;
        let mut sigint = signal(SignalKind::interrupt())?;

        // Initial Start: Launch all services
        self.start_all_services().await?;

        loop {
            // Draw UI
            terminal.draw(|f| ui::draw(f, &self.state))?;

            tokio::select! {
                // Handle process events (logs, status changes, metrics)
                Some(event) = self.rx_event.recv() => {
                    self.handle_process_event(event);
                }

                // Handle user input with polling
                _ = tokio::time::sleep(Duration::from_millis(10)) => {
                    if event::poll(Duration::from_millis(0))? {
                        if let Event::Key(key) = event::read()? {
                            if key.kind == KeyEventKind::Press {
                                self.handle_key_event(key.code, key.modifiers).await?;
                            }
                        }
                    }
                }

                // Handle Unix signals
                _ = sigterm.recv() => {
                    self.state.should_quit = true;
                }
                _ = sigint.recv() => {
                    self.state.should_quit = true;
                }
            }

            if self.state.should_quit {
                self.graceful_shutdown().await;
                break;
            }
        }
        Ok(())
    }

    /// The core event loop (Windows version without signal handling).
    #[cfg(not(unix))]
    async fn run_loop(
        &mut self,
        terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    ) -> Result<()> {
        // Initial Start: Launch all services
        self.start_all_services().await?;

        loop {
            // Draw UI
            terminal.draw(|f| ui::draw(f, &self.state))?;

            tokio::select! {
                // Handle process events (logs, status changes, metrics)
                Some(event) = self.rx_event.recv() => {
                    self.handle_process_event(event);
                }

                // Handle user input with polling
                _ = tokio::time::sleep(Duration::from_millis(10)) => {
                    if event::poll(Duration::from_millis(0))? {
                        if let Event::Key(key) = event::read()? {
                            if key.kind == KeyEventKind::Press {
                                self.handle_key_event(key.code, key.modifiers).await?;
                            }
                        }
                    }
                }
            }

            if self.state.should_quit {
                self.graceful_shutdown().await;
                break;
            }
        }
        Ok(())
    }

    /// Gracefully shutdown all services with timeout.
    async fn graceful_shutdown(&mut self) {
        tracing::info!("Starting graceful shutdown...");

        // Send stop signal to all services
        self.stop_all_services().await;

        // Wait for services to stop with timeout
        let shutdown_timeout = Duration::from_secs(5);
        let start = std::time::Instant::now();

        while start.elapsed() < shutdown_timeout {
            // Check if all services have stopped
            let all_stopped = self.state.services.iter().all(|s| s.status != ServiceStatus::Running);
            if all_stopped {
                tracing::info!("All services stopped gracefully");
                return;
            }

            // Small delay before checking again
            tokio::time::sleep(Duration::from_millis(100)).await;

            // Process any remaining events
            while let Ok(event) = self.rx_event.try_recv() {
                self.handle_process_event(event);
            }
        }

        tracing::warn!("Shutdown timeout reached, some services may not have stopped cleanly");
    }

    /// Handle incoming process events.
    fn handle_process_event(&mut self, event: ProcessEvent) {
        match event {
            ProcessEvent::Log(index, line) => {
                if let Some(service) = self.state.services.get_mut(index.0) {
                    service.append_log(line);
                }
            }
            ProcessEvent::StatusChanged(index, status) => {
                if let Some(service) = self.state.services.get_mut(index.0) {
                    match status {
                        ServiceStatus::Running => {
                            // PID will be updated via a separate event if needed
                            service.status = status;
                        }
                        _ => {
                            service.status = status;
                            service.pid = None;
                        }
                    }
                }
            }
            ProcessEvent::MetricsUpdate(index, cpu, mem) => {
                if let Some(service) = self.state.services.get_mut(index.0) {
                    service.update_metrics(cpu, mem);
                }
            }
            ProcessEvent::PidUpdate(index, pid) => {
                if let Some(service) = self.state.services.get_mut(index.0) {
                    service.mark_started(Some(pid));
                }
            }
            ProcessEvent::PortDetected(index, port) => {
                if let Some(service) = self.state.services.get_mut(index.0) {
                    service.port = Some(port);
                }
            }
        }
    }

    /// Handle keyboard input based on current mode.
    async fn handle_key_event(&mut self, code: KeyCode, modifiers: KeyModifiers) -> Result<()> {
        match self.state.input_mode {
            InputMode::Normal => self.handle_normal_mode(code, modifiers).await?,
            InputMode::Search => self.handle_search_mode(code).await?,
            InputMode::Filter => self.handle_filter_mode(code).await?,
            InputMode::ProcfileEdit => self.handle_procfile_edit_mode(code, modifiers).await?,
        }
        Ok(())
    }

    /// Handle input in normal mode.
    async fn handle_normal_mode(&mut self, code: KeyCode, modifiers: KeyModifiers) -> Result<()> {
        // Check for modal-specific keys first
        if self.state.modal.is_open {
            match code {
                KeyCode::Esc => {
                    self.state.close_modal();
                    return Ok(());
                }
                KeyCode::Char('s') => {
                    self.start_selected_service().await?;
                    return Ok(());
                }
                KeyCode::Char('x') => {
                    self.stop_selected_service().await?;
                    return Ok(());
                }
                KeyCode::Char('r') => {
                    self.restart_selected_service().await?;
                    return Ok(());
                }
                _ => return Ok(()),
            }
        }

        match code {
            // Quit
            KeyCode::Char('q') => self.state.should_quit = true,

            // Reload Procfile (Ctrl+R)
            KeyCode::Char('r') if modifiers.contains(KeyModifiers::CONTROL) => {
                self.reload_procfile().await?;
                return Ok(());
            }

            // Tab navigation
            KeyCode::Tab => {
                if modifiers.contains(KeyModifiers::SHIFT) {
                    self.state.active_tab = self.state.active_tab.prev();
                } else {
                    self.state.active_tab = self.state.active_tab.next();
                }
            }
            KeyCode::Char('1') => self.state.active_tab = Tab::Services,
            KeyCode::Char('2') => self.state.active_tab = Tab::Metrics,
            KeyCode::Char('3') => self.state.active_tab = Tab::Settings,
            KeyCode::BackTab => self.state.active_tab = self.state.active_tab.prev(),

            // Service navigation
            KeyCode::Up | KeyCode::Char('k') => self.state.previous_service(),
            KeyCode::Down | KeyCode::Char('j') => self.state.next_service(),

            // Service control
            KeyCode::Char('s') => self.start_selected_service().await?,
            KeyCode::Char('x') => self.stop_selected_service().await?,
            KeyCode::Char('r') => self.restart_selected_service().await?,
            KeyCode::Char('S') => self.start_all_services().await?,
            KeyCode::Char('X') => self.stop_all_services().await,
            KeyCode::Char('R') => self.restart_all_services().await?,

            // Modal
            KeyCode::Enter | KeyCode::Char('i') => self.state.open_modal(),
            KeyCode::Char('h') => self.state.open_help_modal(),
            KeyCode::Esc => self.state.close_modal(),

            // Log controls
            KeyCode::Char('a') => {
                self.state.log_view.auto_scroll = !self.state.log_view.auto_scroll;
            }
            KeyCode::Char('c') => {
                if let Some(ServiceIndex(idx)) = self.state.selected_index {
                    if let Some(service) = self.state.services.get_mut(idx) {
                        service.clear_logs();
                    }
                }
            }
            KeyCode::Char('/') => {
                self.state.input_mode = InputMode::Search;
                self.state.log_view.search_query.clear();
            }
            KeyCode::Char('l') => {
                self.state.log_view.show_line_numbers = !self.state.log_view.show_line_numbers;
            }

            // Log scrolling - PageUp scrolls UP (to older logs), PageDown scrolls DOWN (to newer logs)
            KeyCode::PageUp => {
                self.state.log_view.auto_scroll = false;
                // Scroll up = decrease offset to see older logs
                self.state.log_view.scroll_offset = self.state.log_view.scroll_offset.saturating_sub(10);
            }
            KeyCode::PageDown => {
                self.state.log_view.auto_scroll = false;
                // Scroll down = increase offset to see newer logs
                if let Some(ServiceIndex(idx)) = self.state.selected_index {
                    if let Some(service) = self.state.services.get(idx) {
                        let max_offset = service.logs.len();
                        self.state.log_view.scroll_offset = (self.state.log_view.scroll_offset + 10).min(max_offset);
                    }
                }
            }
            KeyCode::Home => {
                // Go to top (oldest logs)
                self.state.log_view.auto_scroll = false;
                self.state.log_view.scroll_offset = 0;
            }
            KeyCode::End => {
                // Go to bottom (newest logs) and re-enable auto-scroll
                self.state.log_view.auto_scroll = true;
                if let Some(ServiceIndex(idx)) = self.state.selected_index {
                    if let Some(service) = self.state.services.get(idx) {
                        self.state.log_view.scroll_offset = service.logs.len();
                    }
                }
            }

            // Service filtering by status
            KeyCode::Char('0') => self.state.status_filter = None,
            KeyCode::Char('!') => self.state.status_filter = Some(ServiceStatus::Running),
            KeyCode::Char('@') => self.state.status_filter = Some(ServiceStatus::Stopped),
            KeyCode::Char('#') => self.state.status_filter = Some(ServiceStatus::Error),
            KeyCode::Char('f') => {
                self.state.input_mode = InputMode::Filter;
                self.state.filter_query.clear();
            }

            // Procfile editing (only on Settings tab)
            KeyCode::Char('e') if self.state.active_tab == Tab::Settings => {
                self.state.enter_procfile_edit();
            }

            _ => {}
        }
        Ok(())
    }

    /// Handle input in search mode.
    async fn handle_search_mode(&mut self, code: KeyCode) -> Result<()> {
        match code {
            KeyCode::Esc => {
                self.state.input_mode = InputMode::Normal;
                self.state.log_view.search_query.clear();
                self.state.log_view.search_matches.clear();
            }
            KeyCode::Enter => {
                self.state.input_mode = InputMode::Normal;
                self.update_search_matches();
            }
            KeyCode::Backspace => {
                self.state.log_view.search_query.pop();
                self.update_search_matches();
            }
            KeyCode::Char(c) => {
                self.state.log_view.search_query.push(c);
                self.update_search_matches();
            }
            _ => {}
        }
        Ok(())
    }

    /// Handle input in filter mode.
    async fn handle_filter_mode(&mut self, code: KeyCode) -> Result<()> {
        match code {
            KeyCode::Esc => {
                self.state.input_mode = InputMode::Normal;
                self.state.filter_query.clear();
            }
            KeyCode::Enter => {
                self.state.input_mode = InputMode::Normal;
            }
            KeyCode::Backspace => {
                self.state.filter_query.pop();
            }
            KeyCode::Char(c) => {
                self.state.filter_query.push(c);
            }
            _ => {}
        }
        Ok(())
    }

    /// Handle input in Procfile edit mode.
    async fn handle_procfile_edit_mode(&mut self, code: KeyCode, modifiers: KeyModifiers) -> Result<()> {
        let (line, col) = self.state.procfile_cursor;

        match code {
            // Cancel editing
            KeyCode::Esc => {
                self.state.exit_procfile_edit();
            }

            // Save (Ctrl+S)
            KeyCode::Char('s') if modifiers.contains(KeyModifiers::CONTROL) => {
                self.save_procfile()?;
            }

            // Save and reload (Ctrl+R)
            KeyCode::Char('r') if modifiers.contains(KeyModifiers::CONTROL) => {
                self.save_procfile()?;
                self.state.exit_procfile_edit();
                self.reload_procfile().await?;
            }

            // Cursor movement
            KeyCode::Up => {
                if line > 0 {
                    let new_line = line - 1;
                    let new_col = col.min(self.state.procfile_edit_buffer[new_line].len());
                    self.state.procfile_cursor = (new_line, new_col);
                    self.ensure_cursor_visible();
                }
            }
            KeyCode::Down => {
                if line < self.state.procfile_edit_buffer.len() - 1 {
                    let new_line = line + 1;
                    let new_col = col.min(self.state.procfile_edit_buffer[new_line].len());
                    self.state.procfile_cursor = (new_line, new_col);
                    self.ensure_cursor_visible();
                }
            }
            KeyCode::Left => {
                if col > 0 {
                    self.state.procfile_cursor.1 = col - 1;
                } else if line > 0 {
                    let new_line = line - 1;
                    self.state.procfile_cursor = (new_line, self.state.procfile_edit_buffer[new_line].len());
                    self.ensure_cursor_visible();
                }
            }
            KeyCode::Right => {
                let line_len = self.state.procfile_edit_buffer[line].len();
                if col < line_len {
                    self.state.procfile_cursor.1 = col + 1;
                } else if line < self.state.procfile_edit_buffer.len() - 1 {
                    self.state.procfile_cursor = (line + 1, 0);
                    self.ensure_cursor_visible();
                }
            }
            KeyCode::Home => {
                self.state.procfile_cursor.1 = 0;
            }
            KeyCode::End => {
                self.state.procfile_cursor.1 = self.state.procfile_edit_buffer[line].len();
            }

            // Text editing
            KeyCode::Enter => {
                let current_line = &self.state.procfile_edit_buffer[line];
                let (before, after) = current_line.split_at(col);
                let before = before.to_string();
                let after = after.to_string();
                self.state.procfile_edit_buffer[line] = before;
                self.state.procfile_edit_buffer.insert(line + 1, after);
                self.state.procfile_cursor = (line + 1, 0);
                self.state.procfile_dirty = true;
                self.ensure_cursor_visible();
            }
            KeyCode::Backspace => {
                if col > 0 {
                    self.state.procfile_edit_buffer[line].remove(col - 1);
                    self.state.procfile_cursor.1 = col - 1;
                    self.state.procfile_dirty = true;
                } else if line > 0 {
                    let current_line = self.state.procfile_edit_buffer.remove(line);
                    let prev_line_len = self.state.procfile_edit_buffer[line - 1].len();
                    self.state.procfile_edit_buffer[line - 1].push_str(&current_line);
                    self.state.procfile_cursor = (line - 1, prev_line_len);
                    self.state.procfile_dirty = true;
                    self.ensure_cursor_visible();
                }
            }
            KeyCode::Delete => {
                let line_len = self.state.procfile_edit_buffer[line].len();
                if col < line_len {
                    self.state.procfile_edit_buffer[line].remove(col);
                    self.state.procfile_dirty = true;
                } else if line < self.state.procfile_edit_buffer.len() - 1 {
                    let next_line = self.state.procfile_edit_buffer.remove(line + 1);
                    self.state.procfile_edit_buffer[line].push_str(&next_line);
                    self.state.procfile_dirty = true;
                }
            }
            KeyCode::Char(c) => {
                self.state.procfile_edit_buffer[line].insert(col, c);
                self.state.procfile_cursor.1 = col + 1;
                self.state.procfile_dirty = true;
            }
            KeyCode::Tab => {
                // Insert 2 spaces for tab
                self.state.procfile_edit_buffer[line].insert_str(col, "  ");
                self.state.procfile_cursor.1 = col + 2;
                self.state.procfile_dirty = true;
            }

            _ => {}
        }
        Ok(())
    }

    /// Update search matches based on current query.
    fn update_search_matches(&mut self) {
        self.state.log_view.search_matches.clear();

        if self.state.log_view.search_query.is_empty() {
            return;
        }

        if let Some(ServiceIndex(idx)) = self.state.selected_index {
            if let Some(service) = self.state.services.get(idx) {
                let query = self.state.log_view.search_query.to_lowercase();
                for (i, line) in service.logs.iter().enumerate() {
                    if line.to_lowercase().contains(&query) {
                        self.state.log_view.search_matches.push(i);
                    }
                }
            }
        }

        self.state.log_view.current_match = 0;
    }

    /// Start the currently selected service.
    async fn start_selected_service(&mut self) -> Result<()> {
        if let Some(idx) = self.state.selected_index {
            if let Some(service) = self.state.services.get(idx.0) {
                if service.status != ServiceStatus::Running {
                    self.tx_action
                        .send(ProcessAction::Start {
                            index: idx,
                            name: service.name.clone(),
                            command: service.command.clone(),
                        })
                        .await
                        .context("Failed to send start action")?;
                }
            }
        }
        Ok(())
    }

    /// Stop the currently selected service.
    async fn stop_selected_service(&mut self) -> Result<()> {
        if let Some(idx) = self.state.selected_index {
            if let Some(service) = self.state.services.get(idx.0) {
                if service.status == ServiceStatus::Running {
                    self.tx_action
                        .send(ProcessAction::Stop(idx))
                        .await
                        .context("Failed to send stop action")?;
                }
            }
        }
        Ok(())
    }

    /// Restart the currently selected service.
    async fn restart_selected_service(&mut self) -> Result<()> {
        if let Some(idx) = self.state.selected_index {
            if let Some(service) = self.state.services.get(idx.0) {
                // Stop first
                self.tx_action
                    .send(ProcessAction::Stop(idx))
                    .await
                    .context("Failed to send stop action")?;
                // Then start
                self.tx_action
                    .send(ProcessAction::Start {
                        index: idx,
                        name: service.name.clone(),
                        command: service.command.clone(),
                    })
                    .await
                    .context("Failed to send start action")?;
            }
        }
        Ok(())
    }

    /// Start all services.
    async fn start_all_services(&mut self) -> Result<()> {
        for (i, service) in self.state.services.iter().enumerate() {
            if service.status != ServiceStatus::Running {
                self.tx_action
                    .send(ProcessAction::Start {
                        index: ServiceIndex(i),
                        name: service.name.clone(),
                        command: service.command.clone(),
                    })
                    .await
                    .context("Failed to send start action")?;
            }
        }
        Ok(())
    }

    /// Stop all services.
    async fn stop_all_services(&mut self) {
        for i in 0..self.state.services.len() {
            let _ = self
                .tx_action
                .send(ProcessAction::Stop(ServiceIndex(i)))
                .await;
        }
    }

    /// Restart all services.
    async fn restart_all_services(&mut self) -> Result<()> {
        // Stop all first
        self.stop_all_services().await;

        // Small delay to allow processes to stop
        tokio::time::sleep(Duration::from_millis(100)).await;

        // Start all
        self.start_all_services().await?;
        Ok(())
    }

    /// Reload Procfile and restart all services.
    async fn reload_procfile(&mut self) -> Result<()> {
        if let Some(ref path) = self.state.procfile_path {
            // Re-read the Procfile
            let contents = std::fs::read_to_string(path)
                .context("Failed to read Procfile")?;

            // Parse it
            let new_services = crate::procfile::parse(path)
                .context("Failed to parse Procfile")?;

            // Stop all current services
            self.stop_all_services().await;
            tokio::time::sleep(Duration::from_millis(500)).await;

            // Update state
            self.state.procfile_contents = contents;
            self.state.services = new_services;
            self.state.selected_index = None;
            self.state.next_service();

            // Send reload command to process manager
            let services: Vec<(String, String)> = self.state.services
                .iter()
                .map(|s| (s.name.clone(), s.command.clone()))
                .collect();

            self.tx_action
                .send(ProcessAction::ReloadAll(services))
                .await
                .context("Failed to send reload action")?;
        }
        Ok(())
    }

    /// Save the Procfile from the edit buffer.
    fn save_procfile(&mut self) -> Result<()> {
        if let Some(ref path) = self.state.procfile_path {
            let contents = self.state.procfile_buffer_as_string();
            std::fs::write(path, &contents)
                .context("Failed to write Procfile")?;
            self.state.procfile_contents = contents;
            self.state.procfile_dirty = false;
        }
        Ok(())
    }

    /// Ensure the cursor is visible by adjusting scroll.
    fn ensure_cursor_visible(&mut self) {
        let cursor_line = self.state.procfile_cursor.0;
        let scroll = self.state.procfile_scroll;
        // Assume about 20 visible lines (will be adjusted by actual terminal size)
        let visible_height = 20;

        if cursor_line < scroll {
            self.state.procfile_scroll = cursor_line;
        } else if cursor_line >= scroll + visible_height {
            self.state.procfile_scroll = cursor_line.saturating_sub(visible_height - 1);
        }
    }
}
