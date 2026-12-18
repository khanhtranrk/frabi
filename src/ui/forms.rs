use crate::{
    drabi::{AddSpec, InstallSpec, Runtime},
    hints, label,
    modal::{Nav, PendingAction},
    pointer,
};
use bevy::{prelude::*, ui::FocusPolicy};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickerKind {
    File,
    Directory,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldKind {
    Text,
    Path(PickerKind),
    Toggle(&'static [&'static str]),
    Action,
}

pub struct Field {
    pub label: &'static str,
    pub value: String,
    pub kind: FieldKind,
    pub required: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormKind {
    Add,
    Install,
}

pub struct FormState {
    pub title: String,
    pub fields: Vec<Field>,
    pub selected: usize,
    pub error: Option<String>,
    pub kind: FormKind,
}

#[derive(Debug, PartialEq, Eq)]
pub enum FormOutcome {
    None,
    Cancel,
    Browse { field: usize, kind: PickerKind },
    Submit,
}

const RUNTIMES: &[&str] = &["umu", "wine"];
const BOOLEANS: &[&str] = &["no", "yes"];

fn text_field(label: &'static str, required: bool) -> Field {
    Field {
        label,
        value: String::new(),
        kind: FieldKind::Text,
        required,
    }
}

fn path_field(label: &'static str, kind: PickerKind, required: bool) -> Field {
    Field {
        label,
        value: String::new(),
        kind: FieldKind::Path(kind),
        required,
    }
}

fn toggle_field(label: &'static str, values: &'static [&'static str]) -> Field {
    Field {
        label,
        value: values[0].into(),
        kind: FieldKind::Toggle(values),
        required: false,
    }
}

fn action_field(label: &'static str) -> Field {
    Field {
        label,
        value: String::new(),
        kind: FieldKind::Action,
        required: false,
    }
}

impl FormState {
    pub fn add() -> Self {
        Self {
            title: "Add game".into(),
            fields: vec![
                text_field("ID", true),
                text_field("Name", true),
                path_field("Executable", PickerKind::File, true),
                toggle_field("Runtime", RUNTIMES),
                path_field("Prefix", PickerKind::Directory, false),
                path_field("Working directory", PickerKind::Directory, false),
                text_field("Runner", false),
                action_field("Save"),
            ],
            selected: 0,
            error: None,
            kind: FormKind::Add,
        }
    }

    pub fn install() -> Self {
        Self {
            title: "Install game".into(),
            fields: vec![
                path_field("Installer", PickerKind::File, true),
                text_field("ID", false),
                toggle_field("Runtime", RUNTIMES),
                path_field("Prefix", PickerKind::Directory, false),
                toggle_field("Isolated prefix", BOOLEANS),
                text_field("Runner", false),
                text_field("Installer arguments", false),
                action_field("Save"),
            ],
            selected: 0,
            error: None,
            kind: FormKind::Install,
        }
    }

    pub fn handle(&mut self, nav: Nav) -> FormOutcome {
        let len = self.fields.len();
        match nav {
            Nav::Up => self.selected = (self.selected + len - 1) % len,
            Nav::Down => self.selected = (self.selected + 1) % len,
            Nav::Left => self.cycle(-1),
            Nav::Right => self.cycle(1),
            Nav::Accept => match self.fields[self.selected].kind {
                FieldKind::Text => self.selected = (self.selected + 1) % len,
                FieldKind::Path(kind) => {
                    return FormOutcome::Browse {
                        field: self.selected,
                        kind,
                    };
                }
                FieldKind::Toggle(_) => self.cycle(1),
                FieldKind::Action => return FormOutcome::Submit,
            },
            Nav::Back => return FormOutcome::Cancel,
        }
        FormOutcome::None
    }

    fn cycle(&mut self, direction: i32) {
        let field = &mut self.fields[self.selected];
        if let FieldKind::Toggle(values) = field.kind {
            let index = values
                .iter()
                .position(|value| *value == field.value)
                .unwrap_or(0);
            let next = (index as i32 + direction).rem_euclid(values.len() as i32) as usize;
            field.value = values[next].into();
            self.error = None;
        }
    }

    pub fn text(&mut self, text: &str) {
        // On Linux, winit reports keys such as Backspace, Enter and Escape as control characters in text.
        let text: String = text
            .chars()
            .filter(|character| !character.is_control())
            .collect();
        if text.is_empty() {
            return;
        }
        let field = &mut self.fields[self.selected];
        if matches!(field.kind, FieldKind::Text | FieldKind::Path(_)) {
            field.value.push_str(&text);
            self.error = None;
        }
    }

    pub fn backspace(&mut self) {
        let field = &mut self.fields[self.selected];
        if matches!(field.kind, FieldKind::Text | FieldKind::Path(_)) {
            field.value.pop();
            self.error = None;
        }
    }

    fn trimmed(&self, index: usize) -> String {
        self.fields[index].value.trim().to_string()
    }

    pub fn to_action(&self) -> Result<PendingAction, String> {
        match self.kind {
            FormKind::Add => {
                let id = self.trimmed(0);
                if id.is_empty() {
                    return Err("ID is required".into());
                }
                if id.chars().any(char::is_whitespace) {
                    return Err("ID must not contain whitespace".into());
                }
                let name = self.trimmed(1);
                if name.is_empty() {
                    return Err("Name is required".into());
                }
                let exe = self.trimmed(2);
                if exe.is_empty() {
                    return Err("Executable is required".into());
                }
                Ok(PendingAction::Add(AddSpec {
                    id,
                    name,
                    exe: PathBuf::from(exe),
                    runtime: runtime(&self.fields[3].value),
                    prefix: optional_path(&self.trimmed(4)),
                    working_dir: optional_path(&self.trimmed(5)),
                    runner: optional_text(&self.trimmed(6)),
                }))
            }
            FormKind::Install => {
                let installer = self.trimmed(0);
                if installer.is_empty() {
                    return Err("Installer is required".into());
                }
                Ok(PendingAction::Install(InstallSpec {
                    installer: PathBuf::from(installer),
                    id: optional_text(&self.trimmed(1)),
                    runtime: runtime(&self.fields[2].value),
                    prefix: optional_path(&self.trimmed(3)),
                    isolated_prefix: self.fields[4].value == "yes",
                    runner: optional_text(&self.trimmed(5)),
                    arguments: optional_text(&self.trimmed(6)),
                }))
            }
        }
    }
}

fn runtime(value: &str) -> Runtime {
    if value == "wine" {
        Runtime::Wine
    } else {
        Runtime::Umu
    }
}

fn optional_path(value: &str) -> Option<PathBuf> {
    (!value.is_empty()).then(|| PathBuf::from(value))
}

fn optional_text(value: &str) -> Option<String> {
    (!value.is_empty()).then(|| value.to_string())
}

const TEXT: Color = Color::srgb(0.95, 0.97, 1.);
const MUTED: Color = Color::srgb(0.64, 0.71, 0.81);
const ACCENT: Color = Color::srgb(0.59, 0.93, 0.80);
const INK: Color = Color::srgb(0.04, 0.09, 0.12);
const ERROR: Color = Color::srgb(1., 0.55, 0.55);
const ROW: Color = Color::srgb(0.14, 0.20, 0.29);

pub fn render(parent: &mut ChildSpawnerCommands, form: &FormState) {
    label(parent, &form.title, 30., TEXT);
    for (index, field) in form.fields.iter().enumerate() {
        let selected = form.selected == index;
        let (background, color) = if selected { (ACCENT, INK) } else { (ROW, TEXT) };
        let value = match field.kind {
            FieldKind::Text | FieldKind::Path(_) => {
                format!("{}{}", field.value, if selected { "_" } else { "" })
            }
            FieldKind::Toggle(_) => {
                let text = if selected {
                    format!("< {} >", field.value)
                } else {
                    field.value.clone()
                };
                if field.required {
                    format!("{text} *")
                } else {
                    text
                }
            }
            FieldKind::Action => {
                if selected {
                    format!("> {} <", field.label)
                } else {
                    field.label.into()
                }
            }
        };
        parent
            .spawn((
                Node {
                    width: percent(100),
                    padding: UiRect::axes(px(12), px(7)),
                    justify_content: JustifyContent::SpaceBetween,
                    column_gap: px(12),
                    ..default()
                },
                BackgroundColor(background),
                BorderRadius::all(px(6)),
                Interaction::default(),
                FocusPolicy::Block,
                pointer::Target::FormRow(index),
            ))
            .with_children(|row| {
                if field.kind == FieldKind::Action {
                    label(row, &value, 19., color);
                } else {
                    label(row, field.label, 17., color);
                    label(row, &value, 17., color);
                }
            });
    }
    if let Some(error) = &form.error {
        label(parent, error, 16., ERROR);
    }
    hints::bar(parent, hints::HintKind::Form, MUTED, 15.);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_characters_are_not_typed_and_backspace_removes_the_last_character() {
        let mut form = FormState::add();
        form.text("ab");
        form.text("\u{8}");
        form.backspace();
        assert_eq!(form.fields[0].value, "a");

        form.text("b");
        form.text("\r");
        form.text("\t");
        form.text("\u{1b}");
        assert_eq!(form.fields[0].value, "ab");
    }

    #[test]
    fn add_form_rejects_whitespace_in_the_id() {
        let mut form = FormState::add();
        form.fields[0].value = "my game".into();
        form.fields[1].value = "My Game".into();
        form.fields[2].value = "/tmp/game.exe".into();
        assert!(form.to_action().unwrap_err().contains("ID"));
    }

    #[test]
    fn add_form_builds_the_expected_action() {
        let mut form = FormState::add();
        form.fields[0].value = "my-game".into();
        form.fields[1].value = "My Game".into();
        form.fields[2].value = "/tmp/game.exe".into();
        form.fields[3].value = "wine".into();
        form.fields[4].value = "/tmp/prefix".into();
        let PendingAction::Add(spec) = form.to_action().unwrap() else {
            panic!()
        };
        assert_eq!(spec.id, "my-game");
        assert_eq!(spec.runtime, Runtime::Wine);
        assert_eq!(spec.prefix, Some("/tmp/prefix".into()));
        assert_eq!(spec.working_dir, None);
    }

    #[test]
    fn install_form_requires_an_installer() {
        let form = FormState::install();
        assert!(form.to_action().unwrap_err().contains("Installer"));
    }

    #[test]
    fn toggle_cycles_values_and_enter_on_path_requests_a_picker() {
        let mut form = FormState::add();
        form.selected = 3;
        form.handle(Nav::Right);
        assert_eq!(form.fields[3].value, "wine");
        form.selected = 2;
        assert_eq!(
            form.handle(Nav::Accept),
            FormOutcome::Browse {
                field: 2,
                kind: PickerKind::File
            }
        );
    }
}
