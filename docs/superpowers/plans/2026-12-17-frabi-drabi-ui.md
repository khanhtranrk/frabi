# Frabi Drabi UI Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Turn Frabi into a game-library-only Drabi front end that can add, install, and manage games without the Drabi CLI.

**Architecture:** Keep Bevy 0.17 and the existing Drabi CLI contract. Delete the Applications/Settings subsystems, then add a small command layer in `src/drabi.rs`, in-app modal/form/picker UI, and one background job resource. All subprocess work stays on `IoTaskPool`; destructive actions require confirmation.

**Tech Stack:** Rust 1.89, Bevy 0.17.3, serde/serde_json, clap, Drabi CLI.

**Spec:** `docs/superpowers/specs/2026-12-17-frabi-drabi-ui-design.md`

## Global Constraints

- Rust 1.89, edition 2024, Bevy 0.17.3.
- No new dependencies. Remove `walkdir`, `tempfile`, and `directories`.
- Drabi owns game data; Frabi only calls its CLI and reads JSON.
- Never block Bevy's update thread on a subprocess or directory walk.
- Confirm `Uninstall` and `Remove game` before running them.
- Preserve the selected game by ID across library reloads when possible.
- Keep the optional `--system` power menu.
- Keep controller navigation for every action; text fields require a keyboard.
- Run `cargo fmt --all -- --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked`, `cargo build --locked` before declaring done.

## Review Focus

- Paths containing spaces or Unicode must stay one argument in add/install commands.
- Empty or whitespace-only ID/name must not start a Drabi process.
- Removing the last game must leave an empty library without panic and without a stale selection.
- File picker at `/`, an empty directory, or an unreadable directory must not panic; Back/Cancel must work.
- Confirmation Cancel/Esc must close without running the destructive action.

---

### Task 1: Remove Applications and Settings

**Files:**
- Delete: `src/applications.rs`, `src/ui/hardware.rs`, `src/ui/hardware_settings.rs`
- Modify: `src/main.rs`, `src/ui/screens.rs`, `Cargo.toml`, `Cargo.lock`
- Test: existing `src/ui/screens.rs` tests

**Interfaces:**
- Consumes: current `Library`, `Screen`, `View`, `Focus`, `Layout`.
- Produces: `Screen` with only `Library` and `Recent`; `Library` without `applications`, `preferences`, `preferences_path`; `View` with only `Grid` and `Details`.

- [ ] **Step 1: Remove modules, screens, and state**

In `src/main.rs`:
- Delete `mod applications;`, the hardware module declarations, `use applications::Application;`, and `use system::SystemAction;` stays.
- `Screen` becomes `Library`, `Recent`; `TABS` becomes a 2-element array.
- Delete `Preferences` and `save_preferences`.
- `Library` keeps `games`, `running`, `entries`, `selected`, `screen`, `details`.
- `main` removes `applications::discover`, preferences file reading, `directories::BaseDirs`, and the hardware resources.
- `setup` stops initializing hardware resources.
- `navigate` removes the Settings and Applications branches and their parameters.

In `src/ui/screens.rs`:
- Remove hardware imports and `system_menu::SystemMenu` only if unused.
- `View` becomes `Grid { screen, start, layout }` and `Details(usize, Running)`.
- Delete `applications()`, `settings()`, `display_settings()`, `audio_settings()`, `panel()`, `slider()`, `setting_row()`, `diagnostic()`, `APP_ROWS`.
- Footer text becomes library-only.
- Empty-library message points to `T` / `X` Tools.

In `Cargo.toml`, remove `walkdir`, `tempfile`, and `directories`.

- [ ] **Step 2: Update the artwork-entity test**

Remove `applications`, `preferences`, and `preferences_path` from the test `Library` literal. The test still asserts that two `Artwork` entities keep their IDs when `selected` changes from 0 to 1.

- [ ] **Step 3: Verify**

Run:
```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked
```
Expected: all pass.

- [ ] **Step 4: Commit**

```bash
git add -A
git commit -m "refactor: remove applications and settings screens"
```

---

### Task 2: Drabi Command Layer

**Files:**
- Modify: `src/drabi.rs`
- Test: `src/drabi.rs` `#[cfg(test)]` module

**Interfaces:**
- Consumes: existing `GameCard`, `Running`, `read`.
- Produces:
```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Runtime { Umu, Wine }
impl Runtime { pub fn as_str(self) -> &'static str; }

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

pub fn add_args(spec: &AddSpec) -> Vec<String>;
pub fn install_args(spec: &InstallSpec) -> Vec<String>;
pub fn add(program: &Path, spec: &AddSpec) -> Result<String>;
pub fn install(program: &Path, spec: &InstallSpec) -> Result<String>;
pub fn artwork(program: &Path, id: &str) -> Result<String>;
pub fn create_shortcut(program: &Path, id: &str) -> Result<String>;
pub fn remove_shortcut(program: &Path, id: &str) -> Result<String>;
pub fn uninstall(program: &Path, id: &str, purge: bool) -> Result<String>;
pub fn remove(program: &Path, id: &str) -> Result<String>;
pub fn doctor(program: &Path) -> Result<String>;
pub fn update(program: &Path) -> Result<String>;
```

- [ ] **Step 1: Write failing argument tests**

Add tests asserting exact vectors:

```rust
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
            "game", "add", "--id", "my game", "--name", "My Game",
            "--exe", "/games/my game/game.exe", "--runtime", "wine",
            "--prefix", "/games/my game/prefix",
            "--working-dir", "/games/my game", "--runner", "wine-11",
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
            "game", "install", "/tmp/setup file.exe",
            "--id", "hoyoplay", "--runtime", "umu",
            "--prefix", "/tmp/prefix", "--isolated-prefix",
            "--runner", "GE-Proton", "--arg", "/S /D=C:\\Games",
        ]
    );
}
```

Add `run_text` tests using `sh`:
```rust
#[test]
fn run_text_combines_stdout_and_stderr_on_success() {
    let text = run_text(Path::new("sh"), &["-c".into(), "echo out; echo warn >&2".into()]).unwrap();
    assert_eq!(text, "out\nwarn");
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --locked drabi::tests`
Expected: compile errors for missing `Runtime`, `AddSpec`, `InstallSpec`, `add_args`, `install_args`, `run_text`.

- [ ] **Step 3: Implement the command layer**

`Runtime::as_str` returns `"umu"` / `"wine"`.
`add_args` starts with `["game", "add", "--id", id, "--name", name, "--exe", exe, "--runtime", runtime]`, then appends optional flags only when `Some` and non-empty.
`install_args` starts with `["game", "install", installer]`, then appends `--id`, `--runtime`, `--prefix`, `--isolated-prefix`, `--runner`, `--arg` in that order.
`run_text` runs `Command::new(program).args(args).output()`, returns `ensure!` error with stderr on non-zero, and on success returns trimmed stdout plus trimmed stderr joined by `\n`.
Each public command builds its argument vector and calls `run_text`. `uninstall` appends `--purge` when requested.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --locked drabi::tests`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add src/drabi.rs
git commit -m "feat: add Drabi command layer"
```

---

### Task 3: Modal State and Rendering

**Files:**
- Create: `src/ui/modal.rs`
- Modify: `src/main.rs` (`mod modal;`)
- Test: `src/ui/modal.rs` tests

**Interfaces:**
- Consumes: `crate::drabi::{AddSpec, InstallSpec}`; `Nav` from this module.
- Produces:
```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nav { Up, Down, Left, Right, Accept, Back }

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuAction {
    RefreshArtwork, CreateShortcut, RemoveShortcut, Uninstall, RemoveGame,
    AddGame, InstallGame, Doctor, Update,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PendingAction {
    Artwork(String), CreateShortcut(String), RemoveShortcut(String),
    Uninstall { id: String, purge: bool }, Remove(String),
    Add(AddSpec), Install(InstallSpec), Doctor, Update,
}

pub struct MenuState { pub title: String, pub items: Vec<(String, MenuAction)>, pub selected: usize, pub game_id: Option<String> }
pub struct ConfirmState { pub title: String, pub message: String, pub action: PendingAction, pub confirmed: bool }
pub struct OutputState { pub title: String, pub message: String }

pub enum Modal { Closed, Menu(MenuState), Confirm(ConfirmState), Form(FormState), Picker { form: FormState, picker: PickerState }, Output(OutputState) }

pub enum MenuOutcome { None, Chosen(MenuAction), Closed }
pub enum ConfirmOutcome { None, Confirmed(PendingAction), Closed }

impl MenuState { pub fn manage(game_id: String) -> Self; pub fn tools() -> Self; pub fn handle(&mut self, nav: Nav) -> MenuOutcome; }
impl ConfirmState { pub fn new(title: String, message: String, action: PendingAction) -> Self; pub fn handle(&mut self, nav: Nav) -> ConfirmOutcome; }
impl PendingAction { pub fn label(&self) -> String; pub fn refresh_library(&self) -> bool; }
```

- [ ] **Step 1: Write failing modal tests**

```rust
#[test]
fn manage_menu_wraps_and_returns_the_selected_action() {
    let mut menu = MenuState::manage("game-1".into());
    assert_eq!(menu.items[0].1, MenuAction::RefreshArtwork);
    assert!(matches!(menu.handle(Nav::Up), MenuOutcome::None));
    assert_eq!(menu.selected, menu.items.len() - 1);
    assert!(matches!(menu.handle(Nav::Accept), MenuOutcome::Chosen(MenuAction::RemoveGame)));
}

#[test]
fn confirm_starts_on_cancel_and_requires_a_second_accept() {
    let action = PendingAction::Remove("game-1".into());
    let mut confirm = ConfirmState::new("Remove".into(), "Remove game-1?".into(), action.clone());
    assert!(matches!(confirm.handle(Nav::Accept), ConfirmOutcome::Closed));
    let mut confirm = ConfirmState::new("Remove".into(), "Remove game-1?".into(), action.clone());
    assert!(matches!(confirm.handle(Nav::Down), ConfirmOutcome::None));
    assert_eq!(confirm.handle(Nav::Accept), ConfirmOutcome::Confirmed(action));
}

#[test]
fn only_mutating_actions_refresh_the_library() {
    assert!(PendingAction::Remove("x".into()).refresh_library());
    assert!(PendingAction::Artwork("x".into()).refresh_library());
    assert!(!PendingAction::Doctor.refresh_library());
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --locked modal::tests`
Expected: compile errors for missing module/types.

- [ ] **Step 3: Implement state and a minimal renderer**

`MenuState::manage` items: Refresh artwork, Create shortcut, Remove shortcut, Uninstall, Remove game, in that order, with `game_id`.
`MenuState::tools` items: Add game, Install game, Check runtime, Check for UMU update.
`handle` wraps Up/Down, returns `Chosen` on Accept, `Closed` on Back.
`ConfirmState` default `confirmed = false` (Cancel). Up/Down toggles; Accept on false returns `Closed`; Accept on true returns `Confirmed(action.clone())`; Back returns `Closed`.
`PendingAction::refresh_library` is true for `Artwork`, `Add`, `Install`, `Uninstall`, `Remove`; false otherwise.
Renderer: spawn a full-screen overlay with a centered panel, title, rows, and a footer. Use the existing `label` helper from `main.rs`. `Modal::Closed` spawns no children. `Modal::Form`/`Picker` delegate to `forms::render`/`picker::render` (Tasks 4-5).

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --locked modal::tests`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add src/main.rs src/ui/modal.rs
git commit -m "feat: add modal state and menu rendering"
```

---

### Task 4: Forms and Validation

**Files:**
- Create: `src/ui/forms.rs`
- Modify: `src/ui/modal.rs` (render delegate), `src/main.rs` (`mod forms;`)
- Test: `src/ui/forms.rs` tests

**Interfaces:**
- Consumes: `Nav`, `PendingAction`, `drabi::{AddSpec, InstallSpec, Runtime}`.
- Produces:
```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickerKind { File, Directory }

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FieldKind { Text, Path(PickerKind), Toggle(&'static [&'static str]), Action }

pub struct Field { pub label: &'static str, pub value: String, pub kind: FieldKind, pub required: bool }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormKind { Add, Install }

pub struct FormState { pub title: String, pub fields: Vec<Field>, pub selected: usize, pub error: Option<String>, pub kind: FormKind }

pub enum FormOutcome { None, Cancel, Browse { field: usize, kind: PickerKind }, Submit }

impl FormState {
    pub fn add() -> Self;
    pub fn install() -> Self;
    pub fn handle(&mut self, nav: Nav) -> FormOutcome;
    pub fn text(&mut self, text: &str);
    pub fn backspace(&mut self);
    pub fn to_action(&self) -> Result<PendingAction, String>;
}
```

- [ ] **Step 1: Write failing form tests**

```rust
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
    let PendingAction::Add(spec) = form.to_action().unwrap() else { panic!() };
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
    assert_eq!(form.handle(Nav::Accept), FormOutcome::Browse { field: 2, kind: PickerKind::File });
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --locked forms::tests`
Expected: compile errors for missing module/types.

- [ ] **Step 3: Implement forms**

`FormState::add` fields in order: ID (Text, required), Name (Text, required), Executable (Path File, required), Runtime (Toggle `["umu", "wine"]`, value `"umu"`), Prefix (Path Directory), Working directory (Path Directory), Runner (Text), Save (Action).
`FormState::install` fields: Installer (Path File, required), ID (Text), Runtime (Toggle), Prefix (Path Directory), Isolated prefix (Toggle `["no", "yes"]`, value `"no"`), Runner (Text), Installer arguments (Text), Save (Action).
`handle`: Up/Down move; Left/Right cycle a Toggle; Accept on Text moves to the next field; Accept on Path returns `Browse`; Accept on Toggle cycles; Accept on Action returns `Submit`; Back returns `Cancel`.
`text` appends only when the selected field is `Text` or `Path`; `backspace` pops one character. Clear `error` on edit.
`to_action`: trim values; Add requires non-empty ID, no whitespace in ID, non-empty Name, non-empty Executable. Install requires non-empty Installer. Empty optional paths become `None`; empty optional text becomes `None`. Isolated prefix is `value == "yes"`. Runtime parses `"umu"`/`"wine"`.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --locked forms::tests`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add src/main.rs src/ui/modal.rs src/ui/forms.rs
git commit -m "feat: add add/install forms"
```

---

### Task 5: In-App File Picker

**Files:**
- Create: `src/ui/picker.rs`
- Modify: `src/ui/modal.rs` (render delegate), `src/main.rs` (`mod picker;`)
- Test: `src/ui/picker.rs` tests

**Interfaces:**
- Consumes: `Nav`, `PickerKind`.
- Produces:
```rust
pub struct Row { pub label: String, pub path: PathBuf, pub kind: RowKind }
pub enum RowKind { UseFolder, Parent, Directory, File }

pub struct PickerState {
    pub title: String, pub target: usize, pub kind: PickerKind,
    pub cwd: PathBuf, pub rows: Vec<Row>, pub selected: usize,
    pub error: Option<String>, start: PathBuf,
}

pub enum PickerOutcome { None, Cancel, Selected { field: usize, path: PathBuf } }

impl PickerState {
    pub fn new(title: String, target: usize, kind: PickerKind, start: Option<PathBuf>) -> Self;
    pub fn handle(&mut self, nav: Nav) -> PickerOutcome;
}
```

- [ ] **Step 1: Write failing picker tests**

```rust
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
    std::fs::create_dir_all(&root).unwrap();
    let mut picker = PickerState::new("Pick".into(), 0, PickerKind::Directory, Some(root.clone()));
    assert_eq!(picker.rows[0].kind, RowKind::UseFolder);
    assert_eq!(picker.handle(Nav::Accept), PickerOutcome::Selected { field: 0, path: root.clone() });
    let _ = std::fs::remove_dir_all(&root);
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test --locked picker::tests`
Expected: compile errors for missing module/types.

- [ ] **Step 3: Implement the picker**

`new` resolves the start path: if it is a file, use its parent; if it is not a directory, use `$HOME`; if `$HOME` is unset, use `/`. Set `start` to that resolved path. `reload` reads the directory, adds `UseFolder` first for `Directory`, adds `Parent` unless at `/`, then sorts directories and files by file name. `File` pickers show all files; `Directory` pickers show only directories. Hidden entries are included.
`handle`: Up/Down wrap; Accept on `UseFolder` returns `Selected` with `cwd`; Accept on `Parent`/`Directory` reloads that path; Accept on `File` returns `Selected`; Back goes to the parent unless already at `start`, then returns `Cancel`. Read errors set `error` and leave rows empty.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --locked picker::tests`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add src/main.rs src/ui/modal.rs src/ui/picker.rs
git commit -m "feat: add in-app file picker"
```

---

### Task 6: Background Jobs and Library Reload

**Files:**
- Modify: `src/ui/modal.rs` (`Job`, `JobResult`, `PendingAction::run`)
- Modify: `src/main.rs` (`Library::replace_games`, `poll_job` system)
- Test: `src/main.rs` tests and `src/ui/modal.rs` tests

**Interfaces:**
- Consumes: `drabi::*`, `PendingAction`, `Library`.
- Produces:
```rust
pub struct JobResult { pub message: String, pub games: Option<Vec<GameCard>> }

#[derive(Resource, Default)]
pub struct Job { pub label: Option<String>, active: Option<Task<JobResult>> }

impl Job {
    pub fn start(&mut self, action: PendingAction, program: PathBuf);
    pub fn poll(&mut self) -> Option<(String, Result<JobResult>)>;
    pub fn is_active(&self) -> bool;
}

impl Library {
    fn replace_games(&mut self, games: Vec<GameCard>);
}
```

- [ ] **Step 1: Write a failing selection-preservation test**

In `src/main.rs` tests:
```rust
#[test]
fn reload_keeps_the_selected_game_id() {
    let games: Vec<GameCard> = serde_json::from_value(serde_json::json!([
        {"id": "a", "name": "A"}, {"id": "b", "name": "B"}
    ])).unwrap();
    let mut library = Library {
        games, running: Running::Idle, entries: Vec::new(), selected: 0,
        screen: Screen::Library, details: false,
    };
    library.browse();
    library.selected = 1;
    library.replace_games(serde_json::from_value(serde_json::json!([
        {"id": "b", "name": "B"}, {"id": "c", "name": "C"}
    ])).unwrap());
    assert_eq!(library.selected_game().unwrap().id, "b");
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test --locked reload_keeps_the_selected_game_id`
Expected: compile error for missing `replace_games`.

- [ ] **Step 3: Implement `replace_games` and jobs**

`replace_games` remembers the selected game ID, replaces `games`, calls `browse`, then selects the entry whose ID matches, or 0. It must handle an empty list.
`PendingAction::run(&self, program: &Path) -> Result<JobResult>` matches each action, calls the matching `drabi` function, and when `refresh_library()` is true also calls `drabi::library(program)` and returns `games: Some(games)`. `Doctor` and `Update` return `games: None`.
`Job::start` stores `action.label()` and spawns `IoTaskPool::get().spawn(async move { action.run(&program) })`.
`Job::poll` uses `block_on(poll_once(task))`; when done it clears `active` and returns `(label, result)`.
`poll_job` in `main.rs` runs after `refresh_running`; on completion it replaces the library when games are present and sets `Modal::Output` with the label and either the message or the error chain.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test --locked`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add src/main.rs src/ui/modal.rs
git commit -m "feat: run Drabi commands as background jobs"
```

---

### Task 7: Wire Input, Screens, and Modals

**Files:**
- Modify: `src/main.rs`, `src/ui/screens.rs`, `src/ui/modal.rs`, `src/ui/forms.rs`, `src/ui/picker.rs`
- Test: existing tests plus manual smoke test

**Interfaces:**
- Consumes: all prior tasks.
- Produces: working UI flows for Manage and Tools.

- [ ] **Step 1: Add modal resources and overlay**

In `main`:
- `mod forms; mod modal; mod picker;`
- Insert `Modal::default()` and `Job::default()`.
- Spawn `(modal::Overlay, screens::fullscreen())` in `setup`.
- Add systems `modal::render.run_if(resource_changed::<Modal>)`, `poll_job`, and route input in `navigate`.

- [ ] **Step 2: Route input**

Extend `system_menu::Input` with `Left`, `Right`, `Manage`, `Tools`; add a catch-all arm in `SystemMenu::handle`.
In `navigate`:
- Keep system menu first.
- If `Job::is_active()`, return.
- If `Modal` is not `Closed`, handle it and return.
- Details: `Manage` opens `MenuState::manage(id)`.
- Library: `Tools` opens `MenuState::tools()`.
- Keyboard `M`/`T` and gamepad `North`/`West` produce `Manage`/`Tools`.
- Read `MessageReader<KeyboardInput>`; when `Modal::Form`, append `input.text` and handle Backspace.
- On `MenuOutcome::Chosen`, map: Add/Install to forms; Uninstall/Remove to confirms; the rest to `PendingAction` jobs.
- On `ConfirmOutcome::Confirmed`, start the job.
- On `FormOutcome::Browse`, replace the modal with `Modal::Picker { form, picker }` using the field's current value as the start path.
- On `PickerOutcome::Selected`, write the path into the form field and return to `Modal::Form`.
- On `FormOutcome::Submit`, call `to_action`; on error set `form.error`; on success start the job.

- [ ] **Step 3: Update screens**

Details adds a line `M / Y  Manage` and keeps `Esc / B  Back`.
Library footer adds `T / X  Tools`.
The header shows only Library and Recently played.
The empty-library message says to open Tools.

- [ ] **Step 4: Verify**

Run:
```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked
```
Expected: all pass.

Manual smoke test with a temporary XDG setup:
```sh
tmp=$(mktemp -d /tmp/opencode/frabi-smoke.XXXXXX)
XDG_DATA_HOME="$tmp/data" XDG_CONFIG_HOME="$tmp/config" HOME="$tmp/home" \
  ./target/debug/frabi --drabi /usr/bin/drabi
```
Open Tools, add a game with a fake `.exe`, confirm it appears, open Manage, remove it, confirm the library is empty. Do not run uninstall or install in the smoke test.

- [ ] **Step 5: Commit**

```bash
git add src/main.rs src/ui/screens.rs src/ui/modal.rs src/ui/forms.rs src/ui/picker.rs
git commit -m "feat: wire game management UI"
```

---

### Task 8: Documentation and Final Verification

**Files:**
- Modify: `README.md`, `docs/user-guide.md`, `docs/architecture.md`, `AGENTS.md`
- Test: full verification commands

**Interfaces:**
- Consumes: the finished UI.
- Produces: docs that match the code.

- [ ] **Step 1: Update documentation**

- README: remove Applications/Settings tabs; document Library/Recently played, Manage (`M`/`Y`), Tools (`T`/`X`), and the keyboard requirement for text fields.
- User guide: replace the Applications/Settings section with Add/Install and Manage instructions, including confirmations and Drabi output.
- Architecture: update the module map and Drabi CLI contract with the new commands; remove hardware/application paragraphs.
- AGENTS.md: update the code map with `src/ui/forms.rs`, `src/ui/picker.rs`, `src/ui/modal.rs`; remove applications/hardware entries.

- [ ] **Step 2: Run full verification**

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked
```
Expected: all pass.

- [ ] **Step 3: Commit**

```bash
git add README.md docs/user-guide.md docs/architecture.md AGENTS.md
git commit -m "docs: document game management UI"
```

---

## Self-Review Notes

- Spec coverage: removal (Task 1), Drabi commands (Task 2), modal/confirm (Task 3), add/install forms (Task 4), file picker (Task 5), background jobs/reload (Task 6), input/screens (Task 7), docs (Task 8).
- The `--system` menu and `system.rs` are untouched.
- No new dependencies; the picker test uses `std::env::temp_dir` instead of `tempfile`.
- `GameCard`, `Running`, and `Layout` signatures are reused unchanged.
