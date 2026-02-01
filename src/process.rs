//! Process management for spawning and monitoring services.

use std::{collections::HashMap, process::Stdio, time::Duration};
use sysinfo::{Pid, System};
use tokio::{
    io::{AsyncBufReadExt, BufReader},
    process::{Child, Command},
    sync::mpsc,
    task::JoinHandle,
};

use crate::state::{ServiceIndex, ServiceStatus};

/// Events sent FROM the Process Manager TO the App.
#[derive(Debug)]
pub enum ProcessEvent {
    Log(ServiceIndex, String),
    StatusChanged(ServiceIndex, ServiceStatus),
    /// Updates resource usage for a specific service (CPU %, MEM bytes).
    MetricsUpdate(ServiceIndex, f32, u64),
    /// Updates the PID of a running service.
    PidUpdate(ServiceIndex, u32),
    /// Updates the detected listening port for a service.
    PortDetected(ServiceIndex, u16),
}

/// Actions sent FROM the App TO the Process Manager.
#[derive(Debug)]
pub enum ProcessAction {
    Start {
        index: ServiceIndex,
        name: String,
        command: String,
    },
    Stop(ServiceIndex),
    /// Reload Procfile and restart all services.
    ReloadAll(Vec<(String, String)>),
}

/// Tracks a running process and its log reader tasks.
struct ProcessInfo {
    child: Child,
    stdout_task: Option<JoinHandle<()>>,
    stderr_task: Option<JoinHandle<()>>,
}

pub struct ProcessManager {
    rx_actions: mpsc::Receiver<ProcessAction>,
    tx_events: mpsc::Sender<ProcessEvent>,
    processes: HashMap<usize, ProcessInfo>,
    /// System monitor instance
    sys: System,
}

impl ProcessManager {
    pub fn new(
        rx_actions: mpsc::Receiver<ProcessAction>,
        tx_events: mpsc::Sender<ProcessEvent>,
    ) -> Self {
        Self {
            rx_actions,
            tx_events,
            processes: HashMap::new(),
            sys: System::new_all(),
        }
    }

    pub async fn run(&mut self) {
        // Use a tick interval to update metrics every 1 second
        let mut interval = tokio::time::interval(Duration::from_secs(1));

        loop {
            tokio::select! {
                // Handle incoming actions
                Some(action) = self.rx_actions.recv() => {
                    match action {
                        ProcessAction::Start { index, name, command } => {
                            self.start_service(index, name, command).await;
                        }
                        ProcessAction::Stop(index) => {
                            self.stop_service(index).await;
                        }
                        ProcessAction::ReloadAll(services) => {
                            self.reload_all(services).await;
                        }
                    }
                }

                // Handle metrics tick
                _ = interval.tick() => {
                    self.update_metrics().await;
                    self.check_process_status().await;
                }
            }
        }
    }

    async fn update_metrics(&mut self) {
        // Refresh all processes to get latest stats
        self.sys.refresh_processes();

        for (&idx, proc_info) in &self.processes {
            if let Some(pid) = proc_info.child.id() {
                let sys_pid = Pid::from_u32(pid);

                // Get metrics for this process and all its children
                let (total_cpu, total_mem) = self.get_process_tree_metrics(sys_pid);

                if total_cpu > 0.0 || total_mem > 0 {
                    let _ = self
                        .tx_events
                        .send(ProcessEvent::MetricsUpdate(ServiceIndex(idx), total_cpu, total_mem))
                        .await;
                }

                // Detect listening port for the process tree
                if let Some(port) = self.detect_listening_port(pid) {
                    let _ = self
                        .tx_events
                        .send(ProcessEvent::PortDetected(ServiceIndex(idx), port))
                        .await;
                }
            }
        }
    }

    /// Detect listening TCP port for a process and its children.
    #[cfg(target_os = "linux")]
    fn detect_listening_port(&self, pid: u32) -> Option<u16> {
        // Get all PIDs in the process tree
        let mut pids = vec![pid];
        let root_pid = Pid::from_u32(pid);
        for (child_pid, process) in self.sys.processes() {
            if let Some(parent_pid) = process.parent() {
                if parent_pid == root_pid || self.is_descendant_of(parent_pid, root_pid) {
                    pids.push(child_pid.as_u32());
                }
            }
        }

        // Read /proc/net/tcp to find listening sockets
        let tcp_content = std::fs::read_to_string("/proc/net/tcp").ok()?;

        for line in tcp_content.lines().skip(1) {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() < 10 {
                continue;
            }

            // Check if socket is in LISTEN state (0A)
            let state = parts[3];
            if state != "0A" {
                continue;
            }

            // Get inode
            let inode: u64 = parts[9].parse().ok()?;

            // Check if any of our PIDs own this socket
            for &check_pid in &pids {
                let fd_path = format!("/proc/{}/fd", check_pid);
                if let Ok(entries) = std::fs::read_dir(&fd_path) {
                    for entry in entries.flatten() {
                        if let Ok(link) = std::fs::read_link(entry.path()) {
                            let link_str = link.to_string_lossy();
                            if link_str.contains(&format!("socket:[{}]", inode)) {
                                // Parse the local address to get port
                                // Format: "local_address" is like "0100007F:1F90" (127.0.0.1:8080)
                                let local_addr = parts[1];
                                if let Some(port_hex) = local_addr.split(':').nth(1) {
                                    if let Ok(port) = u16::from_str_radix(port_hex, 16) {
                                        return Some(port);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        None
    }

    #[cfg(not(target_os = "linux"))]
    fn detect_listening_port(&self, _pid: u32) -> Option<u16> {
        // Port detection not implemented for non-Linux platforms
        None
    }

    /// Get CPU and memory usage for a process and all its descendants.
    fn get_process_tree_metrics(&self, root_pid: Pid) -> (f32, u64) {
        let mut total_cpu = 0.0f32;
        let mut total_mem = 0u64;

        // Get the root process metrics
        if let Some(process) = self.sys.process(root_pid) {
            total_cpu += process.cpu_usage();
            total_mem += process.memory();
        }

        // Find and add all child processes
        for (pid, process) in self.sys.processes() {
            if let Some(parent_pid) = process.parent() {
                if parent_pid == root_pid || self.is_descendant_of(parent_pid, root_pid) {
                    total_cpu += process.cpu_usage();
                    total_mem += process.memory();
                }
            }
        }

        (total_cpu, total_mem)
    }

    /// Check if a process is a descendant of another.
    fn is_descendant_of(&self, pid: Pid, ancestor: Pid) -> bool {
        let mut current = pid;
        for _ in 0..10 {
            // Limit depth to avoid infinite loops
            if let Some(process) = self.sys.process(current) {
                if let Some(parent) = process.parent() {
                    if parent == ancestor {
                        return true;
                    }
                    current = parent;
                } else {
                    return false;
                }
            } else {
                return false;
            }
        }
        false
    }

    /// Check if any processes have exited unexpectedly.
    async fn check_process_status(&mut self) {
        let mut exited = Vec::new();

        for (&idx, proc_info) in &mut self.processes {
            if let Ok(Some(status)) = proc_info.child.try_wait() {
                exited.push((idx, status.success()));
            }
        }

        for (idx, success) in exited {
            if let Some(mut proc_info) = self.processes.remove(&idx) {
                if let Some(task) = proc_info.stdout_task.take() {
                    task.abort();
                }
                if let Some(task) = proc_info.stderr_task.take() {
                    task.abort();
                }

                let status = if success {
                    ServiceStatus::Stopped
                } else {
                    ServiceStatus::Error
                };

                let _ = self
                    .tx_events
                    .send(ProcessEvent::StatusChanged(ServiceIndex(idx), status))
                    .await;

                let msg = if success {
                    "Process exited normally.".to_string()
                } else {
                    "Process exited with error.".to_string()
                };
                let _ = self
                    .tx_events
                    .send(ProcessEvent::Log(ServiceIndex(idx), msg))
                    .await;
            }
        }
    }

    async fn start_service(&mut self, index: ServiceIndex, name: String, command: String) {
        let ServiceIndex(idx) = index;

        if self.processes.contains_key(&idx) {
            return;
        }

        // Use bash with login shell to get proper environment (PATH, etc.)
        #[cfg(target_os = "windows")]
        let (shell, args) = ("cmd", vec!["/C", &command]);
        #[cfg(not(target_os = "windows"))]
        let (shell, args) = ("bash", vec!["-l", "-c", &command]);

        let mut cmd = Command::new(shell);
        cmd.args(&args);
        cmd.stdout(Stdio::piped());
        cmd.stderr(Stdio::piped());

        // Inherit environment from parent process
        cmd.env("TERM", "xterm-256color");
        cmd.env("FORCE_COLOR", "1");

        // Create new process group so we can kill all children
        #[cfg(unix)]
        unsafe {
            cmd.pre_exec(|| {
                // Create new process group
                libc::setpgid(0, 0);
                Ok(())
            });
        }

        // Log the command being executed
        let _ = self
            .tx_events
            .send(ProcessEvent::Log(
                index,
                format!("▶ Starting: {}", command),
            ))
            .await;

        match cmd.spawn() {
            Ok(mut child) => {
                // Send PID update
                if let Some(pid) = child.id() {
                    let _ = self
                        .tx_events
                        .send(ProcessEvent::PidUpdate(index, pid))
                        .await;
                }

                let _ = self
                    .tx_events
                    .send(ProcessEvent::StatusChanged(index, ServiceStatus::Running))
                    .await;

                // Capture stdout
                let stdout = child.stdout.take();
                let tx_stdout = self.tx_events.clone();
                let stdout_task = tokio::spawn(async move {
                    if let Some(out) = stdout {
                        let mut reader = BufReader::new(out).lines();
                        while let Ok(Some(line)) = reader.next_line().await {
                            if tx_stdout
                                .send(ProcessEvent::Log(index, line))
                                .await
                                .is_err()
                            {
                                break;
                            }
                        }
                    }
                });

                // Capture stderr
                let stderr = child.stderr.take();
                let tx_stderr = self.tx_events.clone();
                let stderr_task = tokio::spawn(async move {
                    if let Some(err) = stderr {
                        let mut reader = BufReader::new(err).lines();
                        while let Ok(Some(line)) = reader.next_line().await {
                            // Prefix stderr lines to distinguish them
                            let formatted = format!("⚠ {}", line);
                            if tx_stderr
                                .send(ProcessEvent::Log(index, formatted))
                                .await
                                .is_err()
                            {
                                break;
                            }
                        }
                    }
                });

                self.processes.insert(
                    idx,
                    ProcessInfo {
                        child,
                        stdout_task: Some(stdout_task),
                        stderr_task: Some(stderr_task),
                    },
                );
            }
            Err(e) => {
                let _ = self
                    .tx_events
                    .send(ProcessEvent::Log(
                        index,
                        format!("✖ Failed to spawn: {}", e),
                    ))
                    .await;
                let _ = self
                    .tx_events
                    .send(ProcessEvent::StatusChanged(index, ServiceStatus::Error))
                    .await;
            }
        }
    }

    async fn stop_service(&mut self, index: ServiceIndex) {
        let ServiceIndex(idx) = index;

        if let Some(mut proc_info) = self.processes.remove(&idx) {
            // Log stopping
            let _ = self
                .tx_events
                .send(ProcessEvent::Log(index, "■ Stopping service...".into()))
                .await;

            // Kill the process group on Unix to ensure all children are killed
            #[cfg(unix)]
            if let Some(pid) = proc_info.child.id() {
                unsafe {
                    // Send SIGTERM to process group
                    libc::kill(-(pid as i32), libc::SIGTERM);
                }
                // Give it a moment to clean up
                tokio::time::sleep(Duration::from_millis(500)).await;

                // Force kill if still running
                if proc_info.child.try_wait().ok().flatten().is_none() {
                    unsafe {
                        libc::kill(-(pid as i32), libc::SIGKILL);
                    }
                }
            }

            #[cfg(not(unix))]
            let _ = proc_info.child.kill().await;

            // Abort log tasks
            if let Some(task) = proc_info.stdout_task.take() {
                task.abort();
            }
            if let Some(task) = proc_info.stderr_task.take() {
                task.abort();
            }

            let _ = self
                .tx_events
                .send(ProcessEvent::StatusChanged(index, ServiceStatus::Stopped))
                .await;
            let _ = self
                .tx_events
                .send(ProcessEvent::Log(index, "■ Process stopped.".into()))
                .await;
        }
    }

    async fn reload_all(&mut self, services: Vec<(String, String)>) {
        // Stop all running services
        let indices: Vec<usize> = self.processes.keys().copied().collect();
        for idx in indices {
            self.stop_service(ServiceIndex(idx)).await;
        }

        // Small delay
        tokio::time::sleep(Duration::from_millis(500)).await;

        // Start all services from the new list
        for (i, (name, command)) in services.into_iter().enumerate() {
            self.start_service(ServiceIndex(i), name, command).await;
        }
    }
}
