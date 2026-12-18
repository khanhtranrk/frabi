use crate::{forms::PickerKind, hints, label, modal::Nav, pointer};
use bevy::{prelude::*, ui::FocusPolicy};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub label: String,
    pub path: PathBuf,
    pub kind: RowKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowKind {
    UseFolder,
    Parent,
    Directory,
    File,
}

pub struct PickerState {
    pub title: String,
    pub target: usize,
    pub kind: PickerKind,
    pub cwd: PathBuf,
    pub rows: Vec<Row>,
    pub selected: usize,
    pub error: Option<String>,
    start: PathBuf,
}

#[derive(Debug, PartialEq, Eq)]
pub enum PickerOutcome {
    None,
    Cancel,
    Selected { field: usize, path: PathBuf },
}

impl PickerState {
    pub fn new(title: String, target: usize, kind: PickerKind, start: Option<PathBuf>) -> Self {
        let start = resolve_start(start);
        let mut picker = Self {
            title,
            target,
            kind,
            cwd: start.clone(),
            rows: Vec::new(),
            selected: 0,
            error: None,
            start,
        };
        picker.reload();
        picker
    }

    fn reload(&mut self) {
        self.selected = 0;
        self.error = None;
        self.rows.clear();
        if self.kind == PickerKind::Directory {
            self.rows.push(Row {
                label: "Use this folder".into(),
                path: self.cwd.clone(),
                kind: RowKind::UseFolder,
            });
        }
        if let Some(parent) = self.cwd.parent() {
            self.rows.push(Row {
                label: "..".into(),
                path: parent.to_path_buf(),
                kind: RowKind::Parent,
            });
        }
        let entries = match std::fs::read_dir(&self.cwd) {
            Ok(entries) => entries,
            Err(error) => {
                self.error = Some(error.to_string());
                return;
            }
        };
        let mut directories = Vec::new();
        let mut files = Vec::new();
        for entry in entries.flatten() {
            let path = entry.path();
            let ok = entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false);
            if ok {
                directories.push(path);
            } else if self.kind == PickerKind::File {
                files.push(path);
            }
        }
        directories.sort_by_key(|path| path.file_name().map(|name| name.to_os_string()));
        files.sort_by_key(|path| path.file_name().map(|name| name.to_os_string()));
        for path in directories {
            self.rows.push(Row {
                label: file_name(&path),
                path,
                kind: RowKind::Directory,
            });
        }
        for path in files {
            self.rows.push(Row {
                label: file_name(&path),
                path,
                kind: RowKind::File,
            });
        }
    }

    pub fn handle(&mut self, nav: Nav) -> PickerOutcome {
        match nav {
            Nav::Up if !self.rows.is_empty() => {
                self.selected = (self.selected + self.rows.len() - 1) % self.rows.len();
            }
            Nav::Down if !self.rows.is_empty() => {
                self.selected = (self.selected + 1) % self.rows.len();
            }
            Nav::Accept if !self.rows.is_empty() => {
                let row = &self.rows[self.selected];
                match row.kind {
                    RowKind::UseFolder => {
                        return PickerOutcome::Selected {
                            field: self.target,
                            path: self.cwd.clone(),
                        };
                    }
                    RowKind::Parent | RowKind::Directory => {
                        self.cwd = row.path.clone();
                        self.reload();
                    }
                    RowKind::File => {
                        return PickerOutcome::Selected {
                            field: self.target,
                            path: row.path.clone(),
                        };
                    }
                }
            }
            Nav::Back => {
                if self.cwd != self.start
                    && let Some(parent) = self.cwd.parent()
                {
                    self.cwd = parent.to_path_buf();
                    self.reload();
                } else {
                    return PickerOutcome::Cancel;
                }
            }
            _ => {}
        }
        PickerOutcome::None
    }
}

fn resolve_start(start: Option<PathBuf>) -> PathBuf {
    if let Some(path) = start {
        if path.is_file() {
            if let Some(parent) = path.parent()
                && parent.is_dir()
            {
                return parent.to_path_buf();
            }
        } else if path.is_dir() {
            return path;
        }
    }
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from)
        && home.is_dir()
    {
        return home;
    }
    PathBuf::from("/")
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

const TEXT: Color = Color::srgb(0.95, 0.97, 1.);
const MUTED: Color = Color::srgb(0.64, 0.71, 0.81);
const ACCENT: Color = Color::srgb(0.59, 0.93, 0.80);
const INK: Color = Color::srgb(0.04, 0.09, 0.12);
const ROW: Color = Color::srgb(0.14, 0.20, 0.29);

pub fn render(parent: &mut ChildSpawnerCommands, picker: &PickerState) {
    label(parent, &picker.title, 30., TEXT);
    label(parent, picker.cwd.display().to_string(), 16., MUTED);
    if let Some(error) = &picker.error {
        label(parent, error, 16., Color::srgb(1., 0.55, 0.55));
    }
    for (index, row) in picker.rows.iter().enumerate() {
        let selected = picker.selected == index;
        let (background, color) = if selected { (ACCENT, INK) } else { (ROW, TEXT) };
        parent
            .spawn((
                Node {
                    width: percent(100),
                    padding: UiRect::axes(px(12), px(6)),
                    ..default()
                },
                BackgroundColor(background),
                BorderRadius::all(px(6)),
                Interaction::default(),
                FocusPolicy::Block,
                pointer::Target::PickerRow(index),
            ))
            .with_children(|line| label(line, &row.label, 18., color));
    }
    hints::bar(parent, hints::HintKind::Picker, MUTED, 15.);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picker_lists_directories_before_files_and_navigates() {
        let root = std::env::temp_dir().join(format!("frabi-picker-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("b")).unwrap();
        std::fs::create_dir_all(root.join("a")).unwrap();
        std::fs::write(root.join("c.txt"), "x").unwrap();
        let mut picker = PickerState::new("Pick".into(), 2, PickerKind::File, Some(root.clone()));
        let labels: Vec<_> = picker.rows.iter().map(|row| row.label.as_str()).collect();
        assert_eq!(labels, vec!["..", "a", "b", "c.txt"]);

        picker.selected = 1;
        assert!(matches!(picker.handle(Nav::Accept), PickerOutcome::None));
        assert_eq!(picker.cwd, root.join("a"));
        assert_eq!(picker.rows[0].kind, RowKind::Parent);

        assert!(matches!(picker.handle(Nav::Back), PickerOutcome::None));
        assert_eq!(picker.cwd, root);
        assert!(matches!(picker.handle(Nav::Back), PickerOutcome::Cancel));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn directory_picker_has_a_use_folder_row() {
        let root = std::env::temp_dir().join(format!("frabi-picker-dir-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let mut picker =
            PickerState::new("Pick".into(), 0, PickerKind::Directory, Some(root.clone()));
        assert_eq!(picker.rows[0].kind, RowKind::UseFolder);
        assert_eq!(
            picker.handle(Nav::Accept),
            PickerOutcome::Selected {
                field: 0,
                path: root.clone()
            }
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}
