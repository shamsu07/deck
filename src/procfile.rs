use anyhow::{Context, Result};
use std::{fs, path::Path};

use crate::state::Service;

/// Parses a Procfile and returns a vector of Services.
///
/// Expected format: `name: command`
/// Lines starting with `#` are comments.
/// Empty lines are ignored.
pub fn parse(path: impl AsRef<Path>) -> Result<Vec<Service>> {
    let path = path.as_ref();
    let content = fs::read_to_string(path)
        .with_context(|| format!("Failed to read Procfile at {:?}", path))?;

    let mut services = Vec::new();

    for (line_num, line) in content.lines().enumerate() {
        let line = line.trim();

        // Skip empty lines and comments
        if line.is_empty() || line.starts_with('#') {
            continue;
        }

        // Parse "key: value"
        if let Some((name, command)) = line.split_once(':') {
            services.push(Service::new(name.trim(), command.trim()));
        } else {
            // We choose to warn/log rather than crash the whole parser for one bad line,
            // but since we don't have a logger yet, we'll return an error for strict correctness
            // or we could just skip it.
            // For now, strict validation:
            anyhow::bail!(
                "Malformed line {} in Procfile: '{}'. Expected 'name: command'.",
                line_num + 1,
                line
            );
        }
    }

    if services.is_empty() {
        anyhow::bail!("Procfile is empty or contains no valid services.");
    }

    Ok(services)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    #[test]
    fn test_parse_valid_procfile() -> Result<()> {
        // Create a temporary Procfile
        let mut file = NamedTempFile::new()?;
        writeln!(file, "web: npm start")?;
        writeln!(file, "worker: cargo run --bin worker")?;
        writeln!(file, "# This is a comment")?;
        writeln!(file, "")?; // Empty line

        let services = parse(file.path())?;

        assert_eq!(services.len(), 2);
        assert_eq!(services[0].name, "web");
        assert_eq!(services[0].command, "npm start");
        assert_eq!(services[1].name, "worker");
        assert_eq!(services[1].command, "cargo run --bin worker");

        Ok(())
    }

    #[test]
    fn test_parse_malformed_line() -> Result<()> {
        let mut file = NamedTempFile::new()?;
        writeln!(file, "web npm start")?; // Missing colon

        let result = parse(file.path());
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("Malformed line"));

        Ok(())
    }
}
