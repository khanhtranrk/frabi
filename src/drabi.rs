use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use std::{
    path::{Path, PathBuf},
    process::Command,
};

#[derive(Deserialize)]
pub struct GameCard {
    pub id: String,
    pub name: String,
    pub grid: Option<PathBuf>,
    pub hero: Option<PathBuf>,
    pub logo: Option<PathBuf>,
    pub icon: Option<PathBuf>,
    pub publisher: Option<String>,
    pub version: Option<String>,
    pub last_played: Option<u64>,
    pub playtime: Option<u64>,
}

#[derive(Clone, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Running {
    Idle,
    Game(String),
    Busy,
}

fn read<T: serde::de::DeserializeOwned>(program: &Path, args: &[&str]) -> Result<T> {
    let output = Command::new(program)
        .args(args)
        .output()
        .with_context(|| format!("Running {}", program.display()))?;
    ensure!(
        output.status.success(),
        "drabi {} failed: {}",
        args.join(" "),
        String::from_utf8_lossy(&output.stderr).trim()
    );
    serde_json::from_slice(&output.stdout).context("Reading Drabi JSON response")
}

pub fn library(program: &Path) -> Result<Vec<GameCard>> {
    read(program, &["game", "library"])
}

pub fn running(program: &Path) -> Result<Running> {
    read(program, &["game", "session", "status"])
}

pub fn play(program: &Path, id: &str) -> Result<()> {
    let status = Command::new(program)
        .args(["game", "session", "start", "--", id])
        .status()
        .with_context(|| format!("Running {}", program.display()))?;
    ensure!(
        status.success(),
        "Drabi game session launch failed ({status})"
    );
    Ok(())
}
