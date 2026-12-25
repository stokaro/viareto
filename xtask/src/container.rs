//! Containers that run one script and go away. `docker` follows its own
//! settings, such as `DOCKER_CONTEXT`. The files are copied, so the containers
//! can be on another machine.

use std::path::Path;
use std::process::{Command, Output, Stdio};

use crate::{Result, read};

/// The files for a desktop in a container. The scripts expect them in
/// `/checks`.
pub const DESKTOP: [(&str, &str); 3] = [
    ("desktop.sh", include_str!("package/desktop.sh")),
    ("patiently.sh", include_str!("package/patiently.sh")),
    ("session.sh", include_str!("package/session.sh")),
];

/// The folder in the container for what it leaves.
const KEPT: &str = "/kept";

/// The platform of a container for this target.
pub fn platform(target: &str) -> Result<&'static str> {
    match target.split('-').next() {
        Some("x86_64") => Ok("linux/amd64"),
        Some("aarch64") => Ok("linux/arm64"),
        _ => Err(format!("{target} has no containers").into()),
    }
}

pub struct Container(String);

impl Container {
    /// The command is for `sh`.
    pub fn new(image: &str, platform: &str, command: &[&str]) -> Result<Container> {
        let mut create = Command::new("docker");
        create.args(["create", "--quiet", "--platform", platform, image, "sh"]);
        Ok(Container(read(create.args(command))?))
    }

    pub fn put(&self, from: &Path, to: &str) -> Result<()> {
        let to = format!("{}:{to}", self.0);
        read(Command::new("docker").arg("cp").arg(from).arg(to)).map(drop)
    }

    /// Runs the command to its end and returns what it said.
    pub fn run(&self) -> Result<String> {
        let mut start = Command::new("docker");
        Ok(said(&start.args(["start", "--attach", &self.0]).output()?))
    }

    /// Copies what the scripts have left. The folder must not be there yet.
    pub fn keep(&self, to: &Path) -> Result<()> {
        let from = format!("{}:{KEPT}", self.0);
        read(
            Command::new("docker")
                .args(["cp", "--quiet", &from])
                .arg(to),
        )
        .map(drop)
    }
}

impl Drop for Container {
    fn drop(&mut self) {
        let _ = Command::new("docker")
            .args(["rm", "--force", "--volumes", &self.0])
            .stdout(Stdio::null())
            .status();
    }
}

/// The lines of the checks, and one more when they did not come to the end.
pub fn said(output: &Output) -> String {
    let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
    if !output.status.success() {
        text.push_str(&format!(
            "FAILED to the end, {}\n{}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    text
}

pub fn has_failed(text: &str) -> bool {
    text.lines().any(|line| line.starts_with("FAILED "))
}
