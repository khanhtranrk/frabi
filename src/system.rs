#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SystemAction {
    Logout,
    Restart,
    Shutdown,
}
use anyhow::{Context, Result, ensure};
use std::process::Command;

pub fn require_unprivileged() -> Result<()> {
    ensure!(
        unsafe { libc::getuid() != 0 && libc::geteuid() != 0 },
        "Run frabi --system as your regular user"
    );
    Ok(())
}

pub fn perform(action: SystemAction) -> Result<()> {
    let method = match action {
        // The compositor owns its session. Logout here closes the Station client.
        SystemAction::Logout => return Ok(()),
        SystemAction::Restart => "Reboot",
        SystemAction::Shutdown => "PowerOff",
    };
    let status = Command::new("/usr/bin/busctl")
        .args([
            "--system",
            "--allow-interactive-authorization=yes",
            "--timeout=120",
            "call",
            "org.freedesktop.login1",
            "/org/freedesktop/login1",
            "org.freedesktop.login1.Manager",
            method,
            "b",
            "true",
        ])
        .status()
        .with_context(|| {
            format!("Cannot request {method} through logind. Check that busctl is installed")
        })?;
    ensure!(
        status.success(),
        "logind {method} request failed ({status})"
    );
    Ok(())
}
