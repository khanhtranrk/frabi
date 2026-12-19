use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use std::{
    ffi::OsString,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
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

pub fn play_args(id: &str, on_exit: &[OsString]) -> Vec<OsString> {
    let mut args: Vec<OsString> = ["game", "session", "start"].map(OsString::from).to_vec();
    if let Some((program, rest)) = on_exit.split_first() {
        args.push("--on-exit".into());
        args.push(program.clone());
        for arg in rest {
            args.push("--on-exit-arg".into());
            args.push(arg.clone());
        }
    }
    args.push("--".into());
    args.push(id.into());
    args
}

pub fn play(program: &Path, id: &str, on_exit: &[OsString]) -> Result<()> {
    let status = Command::new(program)
        .args(play_args(id, on_exit))
        .status()
        .with_context(|| format!("Running {}", program.display()))?;
    ensure!(
        status.success(),
        "Drabi game session launch failed ({status})"
    );
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Runtime {
    Umu,
    Wine,
}

impl Runtime {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Umu => "umu",
            Self::Wine => "wine",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AddSpec {
    pub id: String,
    pub name: String,
    pub exe: PathBuf,
    pub runtime: Runtime,
    pub prefix: Option<PathBuf>,
    pub working_dir: Option<PathBuf>,
    pub runner: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstallSpec {
    pub installer: PathBuf,
    pub id: Option<String>,
    pub runtime: Runtime,
    pub prefix: Option<PathBuf>,
    pub isolated_prefix: bool,
    pub runner: Option<String>,
    pub arguments: Option<String>,
}

fn push_option(args: &mut Vec<String>, flag: &str, value: Option<&str>) {
    if let Some(value) = value.filter(|value| !value.is_empty()) {
        args.push(flag.into());
        args.push(value.into());
    }
}

pub fn add_args(spec: &AddSpec) -> Vec<String> {
    let mut args = vec![
        "game".into(),
        "add".into(),
        "--id".into(),
        spec.id.clone(),
        "--name".into(),
        spec.name.clone(),
        "--exe".into(),
        spec.exe.to_string_lossy().into_owned(),
        "--runtime".into(),
        spec.runtime.as_str().into(),
    ];
    push_option(
        &mut args,
        "--prefix",
        spec.prefix
            .as_deref()
            .map(|p| p.to_string_lossy())
            .as_deref(),
    );
    push_option(
        &mut args,
        "--working-dir",
        spec.working_dir
            .as_deref()
            .map(|p| p.to_string_lossy())
            .as_deref(),
    );
    push_option(&mut args, "--runner", spec.runner.as_deref());
    args
}

pub fn install_args(spec: &InstallSpec) -> Vec<String> {
    let mut args = vec![
        "game".into(),
        "install".into(),
        spec.installer.to_string_lossy().into_owned(),
    ];
    push_option(&mut args, "--id", spec.id.as_deref());
    args.push("--runtime".into());
    args.push(spec.runtime.as_str().into());
    push_option(
        &mut args,
        "--prefix",
        spec.prefix
            .as_deref()
            .map(|p| p.to_string_lossy())
            .as_deref(),
    );
    if spec.isolated_prefix {
        args.push("--isolated-prefix".into());
    }
    push_option(&mut args, "--runner", spec.runner.as_deref());
    push_option(&mut args, "--arg", spec.arguments.as_deref());
    args
}

pub fn uninstall_args(id: &str, purge: bool) -> Vec<String> {
    let mut args = vec!["game".into(), "uninstall".into(), id.into()];
    if purge {
        args.push("--purge".into());
    }
    args
}

fn run_text(program: &Path, args: &[String], stdin: Option<&str>) -> Result<String> {
    let mut command = Command::new(program);
    command.args(args);
    let output = if let Some(input) = stdin {
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .with_context(|| format!("Running {}", program.display()))?;
        if let Some(mut pipe) = child.stdin.take() {
            pipe.write_all(input.as_bytes())?;
        }
        child
            .wait_with_output()
            .with_context(|| format!("Waiting for {}", program.display()))?
    } else {
        command
            .output()
            .with_context(|| format!("Running {}", program.display()))?
    };
    let stderr = String::from_utf8_lossy(&output.stderr);
    ensure!(
        output.status.success(),
        "drabi {} failed: {}",
        args.join(" "),
        stderr.trim()
    );
    let mut text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = stderr.trim();
    if !stderr.is_empty() {
        if !text.is_empty() {
            text.push('\n');
        }
        text.push_str(stderr);
    }
    Ok(text)
}

fn run(program: &Path, args: Vec<String>) -> Result<String> {
    run_text(program, &args, None)
}

pub fn add(program: &Path, spec: &AddSpec) -> Result<String> {
    run(program, add_args(spec))
}

pub fn install(program: &Path, spec: &InstallSpec) -> Result<String> {
    run(program, install_args(spec))
}

pub fn artwork(program: &Path, id: &str) -> Result<String> {
    run(program, vec!["game".into(), "artwork".into(), id.into()])
}

pub fn create_shortcut(program: &Path, id: &str) -> Result<String> {
    run(
        program,
        vec!["game".into(), "create-shortcut".into(), id.into()],
    )
}

pub fn remove_shortcut(program: &Path, id: &str) -> Result<String> {
    run(
        program,
        vec!["game".into(), "remove-shortcut".into(), id.into()],
    )
}

pub fn uninstall(program: &Path, id: &str, purge: bool) -> Result<String> {
    run_text(program, &uninstall_args(id, purge), Some("yes\n"))
}

pub fn remove(program: &Path, id: &str) -> Result<String> {
    run(program, vec!["game".into(), "remove".into(), id.into()])
}

pub fn doctor(program: &Path) -> Result<String> {
    run(program, vec!["doctor".into()])
}

pub fn update(program: &Path) -> Result<String> {
    run(program, vec!["update".into()])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn play_args_include_on_exit_argv() {
        let on_exit: Vec<std::ffi::OsString> = ["/usr/bin/frabi", "--drabi", "/usr/bin/drabi"]
            .iter()
            .map(|value| std::ffi::OsString::from(*value))
            .collect();
        let expected: Vec<std::ffi::OsString> = [
            "game",
            "session",
            "start",
            "--on-exit",
            "/usr/bin/frabi",
            "--on-exit-arg",
            "--drabi",
            "--on-exit-arg",
            "/usr/bin/drabi",
            "--",
            "game-1",
        ]
        .iter()
        .map(|value| std::ffi::OsString::from(*value))
        .collect();
        assert_eq!(play_args("game-1", &on_exit), expected);
    }

    #[test]
    fn play_args_without_on_exit_keep_plain_start() {
        let expected: Vec<std::ffi::OsString> = ["game", "session", "start", "--", "game-1"]
            .iter()
            .map(|value| std::ffi::OsString::from(*value))
            .collect();
        assert_eq!(play_args("game-1", &[]), expected);
    }

    #[test]
    fn add_args_include_required_and_optional_fields() {
        let spec = AddSpec {
            id: "my game".into(),
            name: "My Game".into(),
            exe: "/games/my game/game.exe".into(),
            runtime: Runtime::Wine,
            prefix: Some("/games/my game/prefix".into()),
            working_dir: Some("/games/my game".into()),
            runner: Some("wine-11".into()),
        };
        assert_eq!(
            add_args(&spec),
            vec![
                "game",
                "add",
                "--id",
                "my game",
                "--name",
                "My Game",
                "--exe",
                "/games/my game/game.exe",
                "--runtime",
                "wine",
                "--prefix",
                "/games/my game/prefix",
                "--working-dir",
                "/games/my game",
                "--runner",
                "wine-11",
            ]
        );
    }

    #[test]
    fn add_args_omit_empty_optional_fields() {
        let spec = AddSpec {
            id: "id".into(),
            name: "Name".into(),
            exe: "/tmp/game.exe".into(),
            runtime: Runtime::Umu,
            prefix: None,
            working_dir: None,
            runner: None,
        };
        assert_eq!(
            add_args(&spec),
            vec![
                "game",
                "add",
                "--id",
                "id",
                "--name",
                "Name",
                "--exe",
                "/tmp/game.exe",
                "--runtime",
                "umu",
            ]
        );
    }

    #[test]
    fn install_args_include_isolated_prefix_and_one_argument() {
        let spec = InstallSpec {
            installer: "/tmp/setup file.exe".into(),
            id: Some("hoyoplay".into()),
            runtime: Runtime::Umu,
            prefix: Some("/tmp/prefix".into()),
            isolated_prefix: true,
            runner: Some("GE-Proton".into()),
            arguments: Some("/S /D=C:\\Games".into()),
        };
        assert_eq!(
            install_args(&spec),
            vec![
                "game",
                "install",
                "/tmp/setup file.exe",
                "--id",
                "hoyoplay",
                "--runtime",
                "umu",
                "--prefix",
                "/tmp/prefix",
                "--isolated-prefix",
                "--runner",
                "GE-Proton",
                "--arg",
                "/S /D=C:\\Games",
            ]
        );
    }

    #[test]
    fn uninstall_args_add_purge_only_when_requested() {
        assert_eq!(
            uninstall_args("game-1", false),
            vec!["game", "uninstall", "game-1"]
        );
        assert_eq!(
            uninstall_args("game-1", true),
            vec!["game", "uninstall", "game-1", "--purge"]
        );
    }

    #[test]
    fn run_text_combines_stdout_and_stderr_on_success() {
        let text = run_text(
            Path::new("sh"),
            &["-c".into(), "echo out; echo warn >&2".into()],
            None,
        )
        .unwrap();
        assert_eq!(text, "out\nwarn");
    }

    #[test]
    fn run_text_sends_stdin_when_requested() {
        let text = run_text(
            Path::new("sh"),
            &["-c".into(), "read line; echo \"$line\"".into()],
            Some("yes\n"),
        )
        .unwrap();
        assert_eq!(text, "yes");
    }
}
