use anyhow::{Context, Result, ensure};
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::{
    collections::{BTreeMap, HashSet},
    env, fs,
    path::{Path, PathBuf},
};

pub struct Application {
    pub id: String,
    pub name: String,
    pub file: PathBuf,
}

pub fn discover(home: &Path) -> Vec<Application> {
    let local = env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .unwrap_or_else(|| home.join(".local/share"));
    let data_dirs = env::var_os("XDG_DATA_DIRS")
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    let desktops = env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    let locale = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .find_map(|key| env::var(key).ok().filter(|value| !value.is_empty()))
        .unwrap_or_default();
    let locale = locale.split('.').next().unwrap_or_default();
    let language = locale.split('_').next().unwrap_or_default();
    // Exclude Station entry points to avoid opening another frontend.
    let mut seen = HashSet::from([
        "drabi-station.desktop".to_owned(),
        "frabi.desktop".to_owned(),
    ]);
    let mut apps = Vec::new();
    for base in
        std::iter::once(local).chain(env::split_paths(&data_dirs).filter(|path| path.is_absolute()))
    {
        let root = base.join("applications");
        let files = walkdir::WalkDir::new(&root)
            .sort_by_file_name()
            .into_iter()
            .filter_map(Result::ok);
        for file in files {
            let path = file.path();
            if path.extension().is_none_or(|ext| ext != "desktop") || !path.is_file() {
                continue;
            }
            let Some(relative) = path.strip_prefix(&root).ok().and_then(Path::to_str) else {
                continue;
            };
            let id = relative.replace('/', "-");
            if !seen.insert(id.clone()) {
                continue;
            }
            let Ok(raw) = fs::read_to_string(path) else {
                continue;
            };
            let Some(name) = display_name(&raw, &desktops, locale, language) else {
                continue;
            };
            apps.push(Application {
                id,
                name,
                file: path.to_owned(),
            });
        }
    }
    apps.sort_by_cached_key(|app| (app.name.to_lowercase(), app.id.clone()));
    apps
}

fn display_name(raw: &str, desktops: &str, locale: &str, language: &str) -> Option<String> {
    let fields: BTreeMap<_, _> = raw
        .lines()
        .map(str::trim)
        .skip_while(|line| *line != "[Desktop Entry]")
        .skip(1)
        .take_while(|line| !line.starts_with('['))
        .filter_map(|line| line.split_once('='))
        .collect();
    let is_true = |key| fields.get(key).is_some_and(|value| *value == "true");
    if fields.get("Type") != Some(&"Application")
        || is_true("Hidden")
        || is_true("NoDisplay")
        || (!is_true("DBusActivatable") && fields.get("Exec").is_none_or(|exec| exec.is_empty()))
    {
        return None;
    }
    let listed = |list: &str| {
        desktops
            .split(':')
            .any(|desktop| !desktop.is_empty() && list.split(';').any(|entry| entry == desktop))
    };
    if fields.get("OnlyShowIn").is_some_and(|list| !listed(list))
        || fields.get("NotShowIn").is_some_and(|list| listed(list))
    {
        return None;
    }
    if let Some(program) = fields.get("TryExec") {
        let path = Path::new(program);
        let executable = |path: &Path| {
            use std::os::unix::fs::PermissionsExt;
            path.metadata()
                .is_ok_and(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
        };
        let valid = if path.is_absolute() {
            executable(path)
        } else {
            path.components().count() == 1
                && env::var_os("PATH").is_some_and(|paths| {
                    env::split_paths(&paths).any(|dir| executable(&dir.join(path)))
                })
        };
        if !valid {
            return None;
        }
    }
    let value = fields
        .get(format!("Name[{locale}]").as_str())
        .or_else(|| fields.get(format!("Name[{language}]").as_str()))
        .or_else(|| fields.get("Name"))?;
    let name = value.replace("\\s", " ").replace("\\\\", "\\");
    (!name.trim().is_empty()).then_some(name)
}

pub fn open(file: &Path) -> Result<()> {
    let mut command = Command::new("gio");
    command
        .arg("launch")
        .arg(file)
        .stdin(Stdio::null())
        .env_remove("STEAMGRIDDB_API_KEY");
    // Urabi can distinguish the app's new process session from Frabi.
    unsafe {
        command.pre_exec(|| {
            if libc::setsid() == -1 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
    let status = command
        .status()
        .context("Launching the application with gio")?;
    ensure!(status.success(), "gio launch failed ({status})");
    Ok(())
}
