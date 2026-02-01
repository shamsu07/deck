//! Health check system for service monitoring.
//!
//! Supports HTTP, TCP, and command-based health checks.

use std::process::Stdio;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::process::Command;

/// Health status of a service.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HealthStatus {
    /// Service is healthy (all checks passing).
    Healthy,
    /// Service is degraded (some checks failing).
    Degraded,
    /// Service is unhealthy (critical checks failing).
    Unhealthy,
    /// Health status unknown (no checks configured or not yet checked).
    Unknown,
}

impl Default for HealthStatus {
    fn default() -> Self {
        Self::Unknown
    }
}

impl HealthStatus {
    /// Get the status symbol for display.
    pub fn symbol(&self) -> &'static str {
        match self {
            HealthStatus::Healthy => "●",
            HealthStatus::Degraded => "◐",
            HealthStatus::Unhealthy => "○",
            HealthStatus::Unknown => "?",
        }
    }
}

/// Type of health check to perform.
#[derive(Debug, Clone)]
pub enum HealthCheckType {
    /// HTTP health check - expects 2xx response.
    Http { url: String },
    /// TCP connection check - just verifies port is open.
    Tcp { host: String, port: u16 },
    /// Command execution check - expects exit code 0.
    Command { cmd: String },
}

impl HealthCheckType {
    /// Parse a health check specification string.
    ///
    /// Formats:
    /// - `http://localhost:3000/health` - HTTP check
    /// - `tcp://localhost:5432` - TCP check
    /// - `cmd://pg_isready -h localhost` - Command check
    pub fn parse(spec: &str) -> Option<Self> {
        if spec.starts_with("http://") || spec.starts_with("https://") {
            Some(HealthCheckType::Http { url: spec.to_string() })
        } else if let Some(rest) = spec.strip_prefix("tcp://") {
            // Parse host:port
            let parts: Vec<&str> = rest.split(':').collect();
            if parts.len() == 2 {
                if let Ok(port) = parts[1].parse::<u16>() {
                    return Some(HealthCheckType::Tcp {
                        host: parts[0].to_string(),
                        port,
                    });
                }
            }
            None
        } else if let Some(cmd) = spec.strip_prefix("cmd://") {
            Some(HealthCheckType::Command { cmd: cmd.to_string() })
        } else {
            // Default to HTTP if no prefix
            Some(HealthCheckType::Http { url: spec.to_string() })
        }
    }
}

/// Health check configuration for a service.
#[derive(Debug, Clone)]
pub struct HealthCheck {
    /// Type of check to perform.
    pub check_type: HealthCheckType,
    /// Check interval in seconds.
    pub interval_secs: u64,
    /// Timeout for each check in seconds.
    pub timeout_secs: u64,
    /// Number of consecutive failures before marking unhealthy.
    pub failure_threshold: u32,
    /// Number of consecutive successes before marking healthy.
    pub success_threshold: u32,
}

impl Default for HealthCheck {
    fn default() -> Self {
        Self {
            check_type: HealthCheckType::Http {
                url: "http://localhost/health".to_string(),
            },
            interval_secs: 10,
            timeout_secs: 5,
            failure_threshold: 3,
            success_threshold: 1,
        }
    }
}

/// Health checker that runs health checks and tracks status.
#[derive(Debug)]
pub struct HealthChecker {
    /// The health check configuration.
    pub config: HealthCheck,
    /// Current consecutive failure count.
    pub failure_count: u32,
    /// Current consecutive success count.
    pub success_count: u32,
    /// Current health status.
    pub status: HealthStatus,
    /// Last check result message.
    pub last_message: Option<String>,
}

impl HealthChecker {
    /// Create a new health checker.
    pub fn new(config: HealthCheck) -> Self {
        Self {
            config,
            failure_count: 0,
            success_count: 0,
            status: HealthStatus::Unknown,
            last_message: None,
        }
    }

    /// Run the health check and update status.
    pub async fn check(&mut self) -> HealthStatus {
        let timeout = Duration::from_secs(self.config.timeout_secs);

        let result = tokio::time::timeout(timeout, self.run_check()).await;

        match result {
            Ok(Ok(msg)) => {
                self.success_count += 1;
                self.failure_count = 0;
                self.last_message = Some(msg);

                if self.success_count >= self.config.success_threshold {
                    self.status = HealthStatus::Healthy;
                }
            }
            Ok(Err(msg)) => {
                self.failure_count += 1;
                self.success_count = 0;
                self.last_message = Some(msg);

                if self.failure_count >= self.config.failure_threshold {
                    self.status = HealthStatus::Unhealthy;
                } else if self.failure_count > 0 {
                    self.status = HealthStatus::Degraded;
                }
            }
            Err(_) => {
                self.failure_count += 1;
                self.success_count = 0;
                self.last_message = Some("Health check timed out".to_string());

                if self.failure_count >= self.config.failure_threshold {
                    self.status = HealthStatus::Unhealthy;
                } else {
                    self.status = HealthStatus::Degraded;
                }
            }
        }

        self.status
    }

    /// Run the actual health check.
    async fn run_check(&self) -> Result<String, String> {
        match &self.config.check_type {
            HealthCheckType::Http { url } => self.check_http(url).await,
            HealthCheckType::Tcp { host, port } => self.check_tcp(host, *port).await,
            HealthCheckType::Command { cmd } => self.check_command(cmd).await,
        }
    }

    /// Perform HTTP health check.
    async fn check_http(&self, url: &str) -> Result<String, String> {
        // Simple HTTP GET using TCP
        // Note: For production, consider using reqwest or hyper
        let url = url.to_string();

        // Parse URL to extract host and path
        let url_without_proto = url
            .strip_prefix("http://")
            .or_else(|| url.strip_prefix("https://"))
            .unwrap_or(&url);

        let (host_port, path) = match url_without_proto.find('/') {
            Some(idx) => (&url_without_proto[..idx], &url_without_proto[idx..]),
            None => (url_without_proto, "/"),
        };

        let (host, port) = match host_port.find(':') {
            Some(idx) => {
                let port = host_port[idx + 1..].parse::<u16>().unwrap_or(80);
                (&host_port[..idx], port)
            }
            None => (host_port, if url.starts_with("https://") { 443 } else { 80 }),
        };

        let addr = format!("{}:{}", host, port);
        let mut stream = TcpStream::connect(&addr)
            .await
            .map_err(|e| format!("Connection failed: {}", e))?;

        let request = format!(
            "GET {} HTTP/1.1\r\nHost: {}\r\nConnection: close\r\n\r\n",
            path, host
        );

        stream
            .write_all(request.as_bytes())
            .await
            .map_err(|e| format!("Write failed: {}", e))?;

        let mut response = String::new();
        stream
            .read_to_string(&mut response)
            .await
            .map_err(|e| format!("Read failed: {}", e))?;

        // Check for 2xx status code
        if let Some(status_line) = response.lines().next() {
            if status_line.contains(" 2") {
                Ok(format!("HTTP OK: {}", status_line))
            } else {
                Err(format!("HTTP error: {}", status_line))
            }
        } else {
            Err("Empty response".to_string())
        }
    }

    /// Perform TCP connection check.
    async fn check_tcp(&self, host: &str, port: u16) -> Result<String, String> {
        let addr = format!("{}:{}", host, port);

        TcpStream::connect(&addr)
            .await
            .map(|_| format!("TCP connection to {} successful", addr))
            .map_err(|e| format!("TCP connection failed: {}", e))
    }

    /// Perform command execution check.
    async fn check_command(&self, cmd: &str) -> Result<String, String> {
        #[cfg(target_os = "windows")]
        let (shell, arg) = ("cmd", "/C");
        #[cfg(not(target_os = "windows"))]
        let (shell, arg) = ("sh", "-c");

        let output = Command::new(shell)
            .arg(arg)
            .arg(cmd)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .await
            .map_err(|e| format!("Failed to execute command: {}", e))?;

        if output.status.success() {
            Ok(format!("Command '{}' succeeded", cmd))
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr);
            Err(format!("Command failed: {}", stderr.trim()))
        }
    }

    /// Reset the checker state.
    pub fn reset(&mut self) {
        self.failure_count = 0;
        self.success_count = 0;
        self.status = HealthStatus::Unknown;
        self.last_message = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_http_check() {
        let check = HealthCheckType::parse("http://localhost:3000/health");
        assert!(matches!(check, Some(HealthCheckType::Http { .. })));
    }

    #[test]
    fn test_parse_tcp_check() {
        let check = HealthCheckType::parse("tcp://localhost:5432");
        assert!(matches!(
            check,
            Some(HealthCheckType::Tcp { host, port }) if host == "localhost" && port == 5432
        ));
    }

    #[test]
    fn test_parse_command_check() {
        let check = HealthCheckType::parse("cmd://pg_isready -h localhost");
        assert!(matches!(
            check,
            Some(HealthCheckType::Command { cmd }) if cmd == "pg_isready -h localhost"
        ));
    }

    #[test]
    fn test_health_status_symbol() {
        assert_eq!(HealthStatus::Healthy.symbol(), "●");
        assert_eq!(HealthStatus::Degraded.symbol(), "◐");
        assert_eq!(HealthStatus::Unhealthy.symbol(), "○");
        assert_eq!(HealthStatus::Unknown.symbol(), "?");
    }
}
