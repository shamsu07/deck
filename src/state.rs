use std::collections::VecDeque;
use ratatui::style::Color;

use crate::health::HealthStatus;

/// Maximum number of log lines to keep in memory per service to prevent OOM.
const MAX_LOG_LINES: usize = 1000;

/// Maximum number of metrics samples to keep (60 samples = 1 minute at 1s interval).
const MAX_METRICS_SAMPLES: usize = 60;

/// Colors assigned to each service for easy identification.
pub const SERVICE_COLORS: &[Color] = &[
    Color::Cyan,
    Color::Magenta,
    Color::Yellow,
    Color::Blue,
    Color::Green,
    Color::Red,
    Color::LightCyan,
    Color::LightMagenta,
    Color::LightYellow,
    Color::LightBlue,
];

/// Get the color for a service by its index.
pub fn service_color(index: usize) -> Color {
    SERVICE_COLORS[index % SERVICE_COLORS.len()]
}

/// Represents the current health of a service.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServiceStatus {
    Stopped,
    Running,
    Error,
}

/// Newtype pattern to prevent using raw integers for service indexing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ServiceIndex(pub usize);

/// Historical metrics data for sparkline visualization.
#[derive(Debug, Clone)]
pub struct MetricsHistory {
    /// CPU usage history (percentage, 0-100).
    pub cpu_history: VecDeque<u64>,
    /// Memory usage history (bytes).
    pub mem_history: VecDeque<u64>,
}

impl Default for MetricsHistory {
    fn default() -> Self {
        Self {
            cpu_history: VecDeque::with_capacity(MAX_METRICS_SAMPLES),
            mem_history: VecDeque::with_capacity(MAX_METRICS_SAMPLES),
        }
    }
}

impl MetricsHistory {
    /// Add a new CPU sample, maintaining the max sample limit.
    pub fn push_cpu(&mut self, cpu: f32) {
        if self.cpu_history.len() >= MAX_METRICS_SAMPLES {
            self.cpu_history.pop_front();
        }
        // Convert percentage to u64 for sparkline (0-100 scale)
        self.cpu_history.push_back((cpu.clamp(0.0, 100.0) * 10.0) as u64);
    }

    /// Add a new memory sample, maintaining the max sample limit.
    pub fn push_mem(&mut self, mem: u64) {
        if self.mem_history.len() >= MAX_METRICS_SAMPLES {
            self.mem_history.pop_front();
        }
        // Store memory in KB for better sparkline resolution
        self.mem_history.push_back(mem / 1024);
    }

    /// Get CPU history as a slice for sparkline rendering.
    pub fn cpu_as_slice(&self) -> Vec<u64> {
        self.cpu_history.iter().copied().collect()
    }

    /// Get memory history as a slice for sparkline rendering.
    pub fn mem_as_slice(&self) -> Vec<u64> {
        self.mem_history.iter().copied().collect()
    }
}

/// Represents a single service in the development stack.
#[derive(Debug, Clone)]
pub struct Service {
    pub name: String,
    pub command: String,
    pub status: ServiceStatus,
    pub logs: VecDeque<String>,
    pub cpu_usage: f32,
    pub mem_usage: u64,
    /// Historical metrics for sparkline visualization.
    pub metrics_history: MetricsHistory,
    /// Process ID when running.
    pub pid: Option<u32>,
    /// Timestamp when service was last started.
    pub started_at: Option<chrono::DateTime<chrono::Utc>>,
    /// Health check status.
    pub health_status: HealthStatus,
    /// Number of times service has been restarted.
    pub restart_count: u32,
    /// Detected port from log output.
    pub port: Option<u16>,
}

impl Service {
    pub fn new(name: impl Into<String>, command: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            command: command.into(),
            status: ServiceStatus::Stopped,
            logs: VecDeque::with_capacity(MAX_LOG_LINES),
            cpu_usage: 0.0,
            mem_usage: 0,
            metrics_history: MetricsHistory::default(),
            pid: None,
            started_at: None,
            health_status: HealthStatus::Unknown,
            restart_count: 0,
            port: None,
        }
    }

    pub fn append_log(&mut self, line: String) {
        if self.logs.len() >= MAX_LOG_LINES {
            self.logs.pop_front();
        }
        self.logs.push_back(line);
    }

    /// Update metrics and record to history.
    pub fn update_metrics(&mut self, cpu: f32, mem: u64) {
        self.cpu_usage = cpu;
        self.mem_usage = mem;
        self.metrics_history.push_cpu(cpu);
        self.metrics_history.push_mem(mem);
    }

    /// Mark service as started with PID.
    pub fn mark_started(&mut self, pid: Option<u32>) {
        self.status = ServiceStatus::Running;
        self.pid = pid;
        self.started_at = Some(chrono::Utc::now());
    }

    /// Mark service as stopped.
    pub fn mark_stopped(&mut self) {
        self.status = ServiceStatus::Stopped;
        self.pid = None;
    }

    /// Get uptime as a formatted string.
    pub fn uptime(&self) -> String {
        match self.started_at {
            Some(started) => {
                let duration = chrono::Utc::now().signed_duration_since(started);
                let hours = duration.num_hours();
                let minutes = duration.num_minutes() % 60;
                let seconds = duration.num_seconds() % 60;
                if hours > 0 {
                    format!("{}h {}m {}s", hours, minutes, seconds)
                } else if minutes > 0 {
                    format!("{}m {}s", minutes, seconds)
                } else {
                    format!("{}s", seconds)
                }
            }
            None => "-".to_string(),
        }
    }

    /// Clear logs for this service.
    pub fn clear_logs(&mut self) {
        self.logs.clear();
    }
}

/// Application tabs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Services,
    Metrics,
    Settings,
}

impl Tab {
    pub fn next(&self) -> Self {
        match self {
            Tab::Services => Tab::Metrics,
            Tab::Metrics => Tab::Settings,
            Tab::Settings => Tab::Services,
        }
    }

    pub fn prev(&self) -> Self {
        match self {
            Tab::Services => Tab::Settings,
            Tab::Metrics => Tab::Services,
            Tab::Settings => Tab::Metrics,
        }
    }

    pub fn title(&self) -> &'static str {
        match self {
            Tab::Services => "Services",
            Tab::Metrics => "Metrics",
            Tab::Settings => "Settings",
        }
    }
}

/// Input mode for the application.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum InputMode {
    #[default]
    Normal,
    /// Search mode for log filtering.
    Search,
    /// Filter mode for service filtering.
    Filter,
    /// Procfile edit mode.
    ProcfileEdit,
}

/// State for log view controls.
#[derive(Debug, Clone, Default)]
pub struct LogViewState {
    /// Current scroll offset from bottom (0 = auto-scroll to bottom).
    pub scroll_offset: usize,
    /// Whether auto-scroll is enabled.
    pub auto_scroll: bool,
    /// Current search query.
    pub search_query: String,
    /// Line indices that match the search.
    pub search_matches: Vec<usize>,
    /// Current match index being highlighted.
    pub current_match: usize,
    /// Show line numbers.
    pub show_line_numbers: bool,
}

impl LogViewState {
    pub fn new() -> Self {
        Self {
            auto_scroll: true,
            ..Default::default()
        }
    }
}

/// Type of modal dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ModalType {
    /// Service detail modal.
    #[default]
    ServiceDetail,
    /// Help/keybindings modal.
    Help,
}

/// State for modal dialogs.
#[derive(Debug, Clone, Default)]
pub struct ModalState {
    /// Whether a modal is currently open.
    pub is_open: bool,
    /// Type of modal being displayed.
    pub modal_type: ModalType,
    /// Index of the service being viewed in the modal (for ServiceDetail).
    pub service_index: Option<ServiceIndex>,
}

/// The global application state containing all services and UI state.
#[derive(Debug)]
pub struct AppState {
    pub services: Vec<Service>,
    pub selected_index: Option<ServiceIndex>,
    pub should_quit: bool,
    /// Currently active tab.
    pub active_tab: Tab,
    /// Current input mode.
    pub input_mode: InputMode,
    /// Log view state (per-service would be better, but keeping simple for now).
    pub log_view: LogViewState,
    /// Modal state.
    pub modal: ModalState,
    /// Filter query for service list.
    pub filter_query: String,
    /// Status filter (None = show all).
    pub status_filter: Option<ServiceStatus>,
    /// Application start time for uptime display.
    pub started_at: chrono::DateTime<chrono::Utc>,
    /// Path to the Procfile being used.
    pub procfile_path: Option<std::path::PathBuf>,
    /// Raw contents of the Procfile.
    pub procfile_contents: String,
    /// Procfile edit buffer (lines).
    pub procfile_edit_buffer: Vec<String>,
    /// Procfile editor cursor position (line, column).
    pub procfile_cursor: (usize, usize),
    /// Whether the Procfile has been modified.
    pub procfile_dirty: bool,
    /// Scroll offset for Procfile editor.
    pub procfile_scroll: usize,
}

impl AppState {
    pub fn new() -> Self {
        Self {
            services: Vec::new(),
            selected_index: None,
            should_quit: false,
            active_tab: Tab::default(),
            input_mode: InputMode::default(),
            log_view: LogViewState::new(),
            modal: ModalState::default(),
            filter_query: String::new(),
            status_filter: None,
            started_at: chrono::Utc::now(),
            procfile_path: None,
            procfile_contents: String::new(),
            procfile_edit_buffer: Vec::new(),
            procfile_cursor: (0, 0),
            procfile_dirty: false,
            procfile_scroll: 0,
        }
    }

    /// Enter Procfile edit mode.
    pub fn enter_procfile_edit(&mut self) {
        self.procfile_edit_buffer = self.procfile_contents.lines().map(String::from).collect();
        if self.procfile_edit_buffer.is_empty() {
            self.procfile_edit_buffer.push(String::new());
        }
        self.procfile_cursor = (0, 0);
        self.procfile_dirty = false;
        self.procfile_scroll = 0;
        self.input_mode = InputMode::ProcfileEdit;
    }

    /// Exit Procfile edit mode without saving.
    pub fn exit_procfile_edit(&mut self) {
        self.procfile_edit_buffer.clear();
        self.procfile_dirty = false;
        self.input_mode = InputMode::Normal;
    }

    /// Get the current edit buffer as a string.
    pub fn procfile_buffer_as_string(&self) -> String {
        self.procfile_edit_buffer.join("\n")
    }

    /// Get filtered services based on current filter settings.
    pub fn filtered_services(&self) -> Vec<(usize, &Service)> {
        self.services
            .iter()
            .enumerate()
            .filter(|(_, service)| {
                // Apply status filter
                if let Some(ref status) = self.status_filter {
                    if &service.status != status {
                        return false;
                    }
                }
                // Apply name filter
                if !self.filter_query.is_empty() {
                    if !service.name.to_lowercase().contains(&self.filter_query.to_lowercase()) {
                        return false;
                    }
                }
                true
            })
            .collect()
    }

    /// Get total CPU usage across all running services.
    pub fn total_cpu(&self) -> f32 {
        self.services
            .iter()
            .filter(|s| s.status == ServiceStatus::Running)
            .map(|s| s.cpu_usage)
            .sum()
    }

    /// Get total memory usage across all running services.
    pub fn total_memory(&self) -> u64 {
        self.services
            .iter()
            .filter(|s| s.status == ServiceStatus::Running)
            .map(|s| s.mem_usage)
            .sum()
    }

    /// Get count of running services.
    pub fn running_count(&self) -> usize {
        self.services
            .iter()
            .filter(|s| s.status == ServiceStatus::Running)
            .count()
    }

    /// Get application uptime as a formatted string.
    pub fn uptime(&self) -> String {
        let duration = chrono::Utc::now().signed_duration_since(self.started_at);
        let hours = duration.num_hours();
        let minutes = duration.num_minutes() % 60;
        let seconds = duration.num_seconds() % 60;
        if hours > 0 {
            format!("{}h {}m", hours, minutes)
        } else if minutes > 0 {
            format!("{}m {}s", minutes, seconds)
        } else {
            format!("{}s", seconds)
        }
    }

    /// Open service detail modal for the currently selected service.
    pub fn open_modal(&mut self) {
        if self.selected_index.is_some() {
            self.modal.is_open = true;
            self.modal.modal_type = ModalType::ServiceDetail;
            self.modal.service_index = self.selected_index;
        }
    }

    /// Open the help modal.
    pub fn open_help_modal(&mut self) {
        self.modal.is_open = true;
        self.modal.modal_type = ModalType::Help;
        self.modal.service_index = None;
    }

    /// Close any open modal.
    pub fn close_modal(&mut self) {
        self.modal.is_open = false;
        self.modal.modal_type = ModalType::ServiceDetail;
        self.modal.service_index = None;
    }

    pub fn next_service(&mut self) {
        if self.services.is_empty() {
            return;
        }
        let next_index = match self.selected_index {
            Some(ServiceIndex(i)) => {
                if i >= self.services.len() - 1 {
                    0
                } else {
                    i + 1
                }
            }
            None => 0,
        };
        self.selected_index = Some(ServiceIndex(next_index));
    }
    pub fn previous_service(&mut self) {
        if self.services.is_empty() {
            return;
        }

        let prev_index = match self.selected_index {
            Some(ServiceIndex(i)) => {
                if i == 0 {
                    self.services.len() - 1
                } else {
                    i - 1
                }
            }
            None => 0,
        };

        self.selected_index = Some(ServiceIndex(prev_index));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_service_log_truncation() {
        let mut service = Service::new("test", "echo hello");
        // Fill buffer beyond capacity
        for i in 0..MAX_LOG_LINES + 10 {
            service.append_log(format!("log {}", i));
        }

        assert_eq!(service.logs.len(), MAX_LOG_LINES);
        // Verify the oldest logs were dropped (FIFO)
        assert_eq!(service.logs.back().unwrap(), "log 1009");
    }

    #[test]
    fn test_navigation_wraparound() {
        let mut state = AppState::new();
        state.services.push(Service::new("1", "cmd"));
        state.services.push(Service::new("2", "cmd"));
        state.services.push(Service::new("3", "cmd"));

        // Initial selection
        state.next_service();
        assert_eq!(state.selected_index, Some(ServiceIndex(0)));

        // Go to end
        state.next_service(); // 1
        state.next_service(); // 2

        // Wrap to start
        state.next_service();
        assert_eq!(state.selected_index, Some(ServiceIndex(0)));

        // Wrap backwards to end
        state.previous_service();
        assert_eq!(state.selected_index, Some(ServiceIndex(2)));
    }
}
