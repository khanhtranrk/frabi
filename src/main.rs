mod drabi;
#[path = "ui/forms.rs"]
mod forms;
#[path = "ui/hints.rs"]
mod hints;
#[path = "ui/modal.rs"]
mod modal;
#[path = "ui/picker.rs"]
mod picker;
#[path = "ui/pointer.rs"]
mod pointer;
#[path = "ui/screens.rs"]
mod screens;
mod system;
#[path = "ui/system_menu.rs"]
mod system_menu;
#[path = "ui/textures.rs"]
mod textures;

use anyhow::Result;
use bevy::{
    input::{ButtonState, keyboard::KeyboardInput},
    prelude::*,
    tasks::{IoTaskPool, Task, block_on, poll_once},
    window::{MonitorSelection, PrimaryWindow, WindowCloseRequested, WindowMode},
    winit::{UpdateMode, WinitSettings},
};
use clap::Parser;
use drabi::{GameCard, Running};
use std::{
    ffi::OsString,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use system::SystemAction;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Screen {
    Library,
    Recent,
}

impl Screen {
    const TABS: [(Self, &'static str); 2] = [
        (Self::Library, "Library"),
        (Self::Recent, "Recently played"),
    ];
}

#[derive(Resource)]
struct Library {
    games: Vec<GameCard>,
    running: Running,
    entries: Vec<usize>,
    selected: usize,
    screen: Screen,
    details: bool,
}

impl Library {
    fn browse(&mut self) {
        self.entries = (0..self.games.len())
            .filter(|&index| {
                self.screen != Screen::Recent || self.games[index].last_played.is_some()
            })
            .collect();
        if self.screen == Screen::Recent {
            self.entries
                .sort_by_key(|&index| std::cmp::Reverse(self.games[index].last_played));
        }
        self.selected = 0;
    }

    fn selected_game(&self) -> Option<&GameCard> {
        self.entries
            .get(self.selected)
            .map(|&index| &self.games[index])
    }

    fn replace_games(&mut self, games: Vec<GameCard>) {
        let selected_id = self.selected_game().map(|game| game.id.clone());
        self.games = games;
        self.browse();
        if let Some(id) = selected_id
            && let Some(index) = self
                .entries
                .iter()
                .position(|&index| self.games[index].id == id)
        {
            self.selected = index;
        }
    }

    fn running_label(&self) -> String {
        match &self.running {
            Running::Idle => String::new(),
            Running::Game(id) => {
                let name = self
                    .games
                    .iter()
                    .find(|game| game.id == *id)
                    .map_or(id.as_str(), |game| game.name.as_str());
                format!("Running · {name}")
            }
            Running::Busy => "Game session busy".into(),
        }
    }
}

#[derive(Resource, Clone, Copy, Default, PartialEq)]
struct Layout {
    columns: usize,
    rows: usize,
    cover_width: f32,
    cover_height: f32,
}

#[derive(Resource)]
struct Controls {
    action: Arc<Mutex<Option<SystemAction>>>,
    drabi: PathBuf,
    relaunch: Vec<OsString>,
    launched: Arc<AtomicBool>,
}

fn relaunch_args(exe: &Path, drabi: &Path, system: bool) -> Vec<OsString> {
    let mut args = vec![
        exe.as_os_str().to_os_string(),
        "--drabi".into(),
        drabi.as_os_str().to_os_string(),
    ];
    if system {
        args.push("--system".into());
    }
    args
}

fn play_and_signal(
    program: &Path,
    id: &str,
    on_exit: &[OsString],
    launched: &AtomicBool,
) -> Result<()> {
    drabi::play(program, id, on_exit)?;
    launched.store(true, Ordering::Relaxed);
    Ok(())
}

fn exit_after_launch(controls: Res<Controls>, mut exit: MessageWriter<AppExit>) {
    if controls.launched.swap(false, Ordering::Relaxed) {
        exit.write(AppExit::Success);
    }
}

fn launch(task: impl FnOnce() -> Result<()> + Send + 'static) {
    IoTaskPool::get()
        .spawn(async move {
            if let Err(error) = task() {
                eprintln!("error: {error:#}");
            }
        })
        .detach();
}

#[derive(Parser)]
#[command(version, about = "Fullscreen library for games managed by Drabi")]
struct Cli {
    /// Drabi executable to use for the game library and sessions.
    #[arg(long, default_value = "drabi")]
    drabi: PathBuf,
    /// Enable the session and power menu.
    #[arg(long)]
    system: bool,
}

fn main() -> Result<()> {
    let options = Cli::parse();
    if options.system {
        system::require_unprivileged()?;
    }
    let games = drabi::library(&options.drabi)?;
    let running = drabi::running(&options.drabi)?;
    let mut library = Library {
        games,
        running,
        entries: Vec::new(),
        selected: 0,
        screen: Screen::Library,
        details: false,
    };
    library.browse();

    let relaunch = relaunch_args(&std::env::current_exe()?, &options.drabi, options.system);
    let action = Arc::default();
    let controls = Controls {
        action: Arc::clone(&action),
        drabi: options.drabi,
        relaunch,
        launched: Arc::default(),
    };
    let mut app = App::new();
    app.insert_resource(library)
        .insert_resource(controls)
        .init_resource::<Layout>()
        .init_resource::<modal::Modal>()
        .init_resource::<modal::Job>()
        .init_resource::<textures::Cache>()
        .init_resource::<hints::InputMode>()
        .init_resource::<pointer::Click>()
        .insert_resource(WinitSettings {
            focused_mode: UpdateMode::reactive(Duration::from_millis(32)),
            unfocused_mode: UpdateMode::reactive_low_power(Duration::from_millis(250)),
        })
        .insert_resource(ClearColor(Color::srgb_u8(9, 15, 25)))
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Frabi".into(),
                mode: WindowMode::BorderlessFullscreen(MonitorSelection::Primary),
                ..default()
            }),
            close_when_requested: false,
            ..default()
        }))
        .add_systems(Startup, (setup, hints::setup_icons))
        .add_systems(
            Update,
            (
                measure,
                refresh_running,
                pointer::update,
                navigate,
                poll_job,
                exit_after_launch,
                screens::render.run_if(resource_changed::<Library>.or(resource_changed::<Layout>)),
                modal::render.run_if(resource_changed::<modal::Modal>),
                screens::update_focus
                    .run_if(resource_changed::<Library>.or(resource_changed::<Layout>)),
                textures::update,
                hints::update,
            )
                .chain(),
        );
    if options.system {
        app.init_resource::<system_menu::SystemMenu>().add_systems(
            Update,
            system_menu::render
                .after(navigate)
                .before(hints::update)
                .run_if(resource_changed::<system_menu::SystemMenu>),
        );
    }
    match app.run() {
        AppExit::Success => {
            if let Some(action) = action.lock().unwrap().take() {
                system::perform(action)?;
            }
            Ok(())
        }
        AppExit::Error(code) => anyhow::bail!("Station rendering exited with code {code}"),
    }
}

fn setup(mut commands: Commands, system: Option<Res<system_menu::SystemMenu>>) {
    commands.spawn(Camera2d);
    commands.spawn((screens::Root, screens::fullscreen()));
    commands.spawn((modal::Overlay, screens::fullscreen()));
    if system.is_some() {
        commands.spawn((system_menu::Overlay, screens::fullscreen()));
    }
}

fn poll_job(
    mut job: ResMut<modal::Job>,
    mut modal: ResMut<modal::Modal>,
    mut library: ResMut<Library>,
    mut textures: ResMut<textures::Cache>,
) {
    if let Some((title, result)) = job.poll() {
        let message = match result {
            Ok(result) => {
                if let Some(games) = result.games {
                    library.replace_games(games);
                    textures.clear();
                }
                result.message
            }
            Err(error) => format!("{error:#}"),
        };
        *modal = modal::Modal::Output(modal::OutputState { title, message });
    }
}

fn refresh_running(
    time: Res<Time<Real>>,
    controls: Res<Controls>,
    mut elapsed: Local<Duration>,
    mut task: Local<Option<Task<Running>>>,
    mut library: ResMut<Library>,
) {
    if let Some(pending) = task.as_mut() {
        if let Some(status) = block_on(poll_once(pending)) {
            *task = None;
            if library.running != status {
                library.running = status;
            }
        }
        return;
    }
    *elapsed += time.delta();
    if *elapsed >= Duration::from_secs(1) {
        *elapsed = Duration::ZERO;
        let program = controls.drabi.clone();
        *task = Some(
            IoTaskPool::get()
                .spawn(async move { drabi::running(&program).unwrap_or(Running::Busy) }),
        );
    }
}

fn measure(window: Single<&Window, With<PrimaryWindow>>, mut layout: ResMut<Layout>) {
    let width = window.width() * 0.9;
    let height = window.height();
    let columns = (width / 180.).floor().clamp(1., 7.) as usize;
    let rows = if height >= 860. { 2 } else { 1 };
    let cover_height = ((height - 210.) / rows as f32 - 54.).clamp(100., 320.);
    let cover_width =
        (cover_height * 2. / 3.).min((width - (columns - 1) as f32 * 16.) / columns as f32);
    let next = Layout {
        columns,
        rows,
        cover_width,
        cover_height: cover_width * 1.5,
    };
    layout.set_if_neq(next);
}

fn label(parent: &mut ChildSpawnerCommands, text: impl Into<String>, size: f32, color: Color) {
    parent.spawn((
        Text::new(text),
        TextFont::from_font_size(size),
        TextColor(color),
    ));
}

fn start_action(
    job: &mut modal::Job,
    modal: &mut modal::Modal,
    action: modal::PendingAction,
    program: PathBuf,
) {
    let title = action.label();
    job.start(action, program);
    *modal = modal::Modal::Output(modal::OutputState {
        title,
        message: "Working…".into(),
    });
}

#[allow(clippy::too_many_arguments)]
fn navigate(
    keyboard: Res<ButtonInput<KeyCode>>,
    controllers: Query<(&Gamepad, Option<&Name>)>,
    mut close: MessageReader<WindowCloseRequested>,
    mut typed: MessageReader<KeyboardInput>,
    mut input_mode: ResMut<hints::InputMode>,
    layout: Res<Layout>,
    mut library: ResMut<Library>,
    controls: Res<Controls>,
    mut menu: Option<ResMut<system_menu::SystemMenu>>,
    mut modal: ResMut<modal::Modal>,
    mut job: ResMut<modal::Job>,
    mut click: ResMut<pointer::Click>,
    mut exit: MessageWriter<AppExit>,
) {
    use forms::{FieldKind, FormOutcome, FormState};
    use modal::{
        ConfirmOutcome, ConfirmState, MenuAction, MenuOutcome, MenuState, Modal, OutputState,
        PendingAction,
    };
    use picker::PickerOutcome;
    use system_menu::{Input, SystemMenu};
    let pressed = |button| controllers.iter().any(|(pad, _)| pad.just_pressed(button));
    if keyboard.get_just_pressed().next().is_some() {
        input_mode.keyboard();
    } else if let Some(pad) = controllers.iter().find_map(|(pad, name)| {
        pad.get_just_pressed()
            .next()
            .map(|_| hints::pad_family(name))
    }) {
        input_mode.gamepad(pad);
    }
    if close.read().next().is_some() {
        exit.write(AppExit::Success);
        return;
    }
    let typed: String = typed
        .read()
        .filter(|event| event.state == ButtonState::Pressed)
        .filter_map(|event| event.text.as_ref().map(|text| text.to_string()))
        .collect();
    let mut input = if keyboard.just_pressed(KeyCode::Escape) || pressed(GamepadButton::East) {
        Some(Input::Back)
    } else if menu.is_some()
        && (keyboard.just_pressed(KeyCode::F1) || pressed(GamepadButton::Start))
    {
        Some(Input::Open)
    } else if keyboard.just_pressed(KeyCode::ArrowUp) || pressed(GamepadButton::DPadUp) {
        Some(Input::Up)
    } else if keyboard.just_pressed(KeyCode::ArrowDown) || pressed(GamepadButton::DPadDown) {
        Some(Input::Down)
    } else if keyboard.just_pressed(KeyCode::ArrowLeft) || pressed(GamepadButton::DPadLeft) {
        Some(Input::Left)
    } else if keyboard.just_pressed(KeyCode::ArrowRight) || pressed(GamepadButton::DPadRight) {
        Some(Input::Right)
    } else if keyboard.just_pressed(KeyCode::Enter) || pressed(GamepadButton::South) {
        Some(Input::Accept)
    } else if keyboard.just_pressed(KeyCode::KeyM) || pressed(GamepadButton::North) {
        Some(Input::Manage)
    } else if keyboard.just_pressed(KeyCode::KeyT) || pressed(GamepadButton::West) {
        Some(Input::Tools)
    } else {
        None
    };
    if let Some(target) = click.0.take() {
        match target {
            pointer::Target::Hint(action) => input = Some(action),
            pointer::Target::Tile(index) => {
                if matches!(*modal, Modal::Closed)
                    && !library.details
                    && !job.is_active()
                    && index < library.entries.len()
                {
                    library.selected = index;
                    input = Some(Input::Accept);
                }
            }
            pointer::Target::Tab(screen) => {
                if matches!(*modal, Modal::Closed)
                    && !library.details
                    && !job.is_active()
                    && library.screen != screen
                {
                    library.screen = screen;
                    library.browse();
                }
            }
            pointer::Target::MenuRow(index) => {
                if let Modal::Menu(state) = &mut *modal
                    && index < state.items.len()
                {
                    state.selected = index;
                    input = Some(Input::Accept);
                }
            }
            pointer::Target::ConfirmRow(confirmed) => {
                if let Modal::Confirm(state) = &mut *modal {
                    state.confirmed = confirmed;
                    input = Some(Input::Accept);
                }
            }
            pointer::Target::FormRow(index) => {
                if let Modal::Form(form) = &mut *modal
                    && index < form.fields.len()
                {
                    form.selected = index;
                    match form.fields[index].kind {
                        FieldKind::Text => {}
                        FieldKind::Path(_) | FieldKind::Action => input = Some(Input::Accept),
                        FieldKind::Toggle(_) => input = Some(Input::Right),
                    }
                }
            }
            pointer::Target::PickerRow(index) => {
                if let Modal::Picker { picker, .. } = &mut *modal
                    && index < picker.rows.len()
                {
                    picker.selected = index;
                    input = Some(Input::Accept);
                }
            }
            pointer::Target::SystemRow(index) => {
                if let Some(menu) = menu.as_deref_mut() {
                    menu.select(index);
                    input = Some(Input::Accept);
                }
            }
            pointer::Target::SystemConfirmRow(confirmed) => {
                if let Some(menu) = menu.as_deref_mut() {
                    menu.set_confirmed(confirmed);
                    input = Some(Input::Accept);
                }
            }
        }
    }
    if let Some(mut menu) = menu
        && (*menu != SystemMenu::Closed || matches!(input, Some(Input::Open)))
    {
        if let Some(input) = input
            && let Some(action) = menu.handle(input)
        {
            *controls.action.lock().unwrap() = Some(action);
            exit.write(AppExit::Success);
        }
        return;
    }
    if job.is_active() {
        return;
    }
    if !matches!(*modal, Modal::Closed) {
        let nav = input.and_then(|input| match input {
            Input::Up => Some(modal::Nav::Up),
            Input::Down => Some(modal::Nav::Down),
            Input::Left => Some(modal::Nav::Left),
            Input::Right => Some(modal::Nav::Right),
            Input::Accept => Some(modal::Nav::Accept),
            Input::Back => Some(modal::Nav::Back),
            Input::Open | Input::Manage | Input::Tools => None,
        });
        match std::mem::replace(&mut *modal, Modal::Closed) {
            Modal::Closed => {}
            Modal::Menu(mut state) => {
                if let Some(nav) = nav {
                    match state.handle(nav) {
                        MenuOutcome::None => *modal = Modal::Menu(state),
                        MenuOutcome::Closed => {}
                        MenuOutcome::Chosen(action) => {
                            let id = state
                                .game_id
                                .clone()
                                .or_else(|| library.selected_game().map(|game| game.id.clone()))
                                .unwrap_or_default();
                            let name = library
                                .games
                                .iter()
                                .find(|game| game.id == id)
                                .map(|game| game.name.clone())
                                .unwrap_or_else(|| id.clone());
                            let program = controls.drabi.clone();
                            match action {
                                MenuAction::RefreshArtwork => start_action(
                                    &mut job,
                                    &mut modal,
                                    PendingAction::Artwork(id),
                                    program,
                                ),
                                MenuAction::CreateShortcut => start_action(
                                    &mut job,
                                    &mut modal,
                                    PendingAction::CreateShortcut(id),
                                    program,
                                ),
                                MenuAction::RemoveShortcut => start_action(
                                    &mut job,
                                    &mut modal,
                                    PendingAction::RemoveShortcut(id),
                                    program,
                                ),
                                MenuAction::Uninstall => {
                                    *modal = Modal::Confirm(ConfirmState::new(
                                        "Uninstall game".into(),
                                        format!("Uninstall {name}? Prefix files are kept."),
                                        PendingAction::Uninstall { id, purge: false },
                                    ));
                                }
                                MenuAction::RemoveGame => {
                                    *modal = Modal::Confirm(ConfirmState::new(
                                        "Remove game".into(),
                                        format!("Remove {name} from the library?"),
                                        PendingAction::Remove(id),
                                    ));
                                }
                                MenuAction::AddGame => {
                                    *modal = Modal::Form(FormState::add());
                                }
                                MenuAction::InstallGame => {
                                    *modal = Modal::Form(FormState::install());
                                }
                                MenuAction::Doctor => start_action(
                                    &mut job,
                                    &mut modal,
                                    PendingAction::Doctor,
                                    program,
                                ),
                                MenuAction::Update => start_action(
                                    &mut job,
                                    &mut modal,
                                    PendingAction::Update,
                                    program,
                                ),
                            }
                        }
                    }
                } else {
                    *modal = Modal::Menu(state);
                }
            }
            Modal::Confirm(mut state) => {
                if let Some(nav) = nav {
                    match state.handle(nav) {
                        ConfirmOutcome::None => *modal = Modal::Confirm(state),
                        ConfirmOutcome::Closed => {}
                        ConfirmOutcome::Confirmed(action) => {
                            start_action(&mut job, &mut modal, action, controls.drabi.clone());
                        }
                    }
                } else {
                    *modal = Modal::Confirm(state);
                }
            }
            Modal::Form(mut form) => {
                if !typed.is_empty() {
                    form.text(&typed);
                }
                if keyboard.just_pressed(KeyCode::Backspace) {
                    form.backspace();
                }
                if let Some(nav) = nav {
                    match form.handle(nav) {
                        FormOutcome::None => *modal = Modal::Form(form),
                        FormOutcome::Cancel => {}
                        FormOutcome::Browse { field, kind } => {
                            let start = std::path::PathBuf::from(form.fields[field].value.trim());
                            let start = (!start.as_os_str().is_empty()).then_some(start);
                            let title = format!("Choose {}", form.fields[field].label);
                            *modal = Modal::Picker {
                                form,
                                picker: picker::PickerState::new(title, field, kind, start),
                            };
                        }
                        FormOutcome::Submit => match form.to_action() {
                            Ok(action) => {
                                start_action(&mut job, &mut modal, action, controls.drabi.clone());
                            }
                            Err(error) => {
                                form.error = Some(error);
                                *modal = Modal::Form(form);
                            }
                        },
                    }
                } else {
                    *modal = Modal::Form(form);
                }
            }
            Modal::Picker {
                mut form,
                mut picker,
            } => {
                if let Some(nav) = nav {
                    match picker.handle(nav) {
                        PickerOutcome::None => {
                            *modal = Modal::Picker { form, picker };
                        }
                        PickerOutcome::Cancel => *modal = Modal::Form(form),
                        PickerOutcome::Selected { field, path } => {
                            form.fields[field].value = path.display().to_string();
                            *modal = Modal::Form(form);
                        }
                    }
                } else {
                    *modal = Modal::Picker { form, picker };
                }
            }
            Modal::Output(state) => {
                if !matches!(input, Some(Input::Accept) | Some(Input::Back)) {
                    *modal = Modal::Output(state);
                }
            }
        }
        return;
    }
    if library.details {
        match input {
            Some(Input::Back) => library.details = false,
            Some(Input::Accept) if library.running == Running::Idle => {
                if let Some(game) = library.selected_game() {
                    let id = game.id.clone();
                    let program = controls.drabi.clone();
                    let on_exit = controls.relaunch.clone();
                    let launched = Arc::clone(&controls.launched);
                    launch(move || play_and_signal(&program, &id, &on_exit, &launched));
                }
            }
            Some(Input::Manage) => {
                if library.running != Running::Idle {
                    *modal = Modal::Output(OutputState {
                        title: "Manage game".into(),
                        message: "A game is running. Close it first.".into(),
                    });
                } else if let Some(game) = library.selected_game() {
                    *modal = Modal::Menu(MenuState::manage(game.id.clone()));
                }
            }
            _ => {}
        }
        return;
    }
    if matches!(input, Some(Input::Tools)) {
        *modal = Modal::Menu(MenuState::tools());
        return;
    }
    let tab = if keyboard.just_pressed(KeyCode::KeyQ) || pressed(GamepadButton::LeftTrigger) {
        Some(Screen::TABS.len() - 1)
    } else if keyboard.just_pressed(KeyCode::KeyE) || pressed(GamepadButton::RightTrigger) {
        Some(1)
    } else {
        None
    };
    if let Some(step) = tab {
        let index = Screen::TABS
            .iter()
            .position(|(screen, _)| *screen == library.screen)
            .unwrap();
        library.screen = Screen::TABS[(index + step) % Screen::TABS.len()].0;
        library.browse();
        return;
    }
    if matches!(input, Some(Input::Back)) {
        if library.screen == Screen::Library {
            exit.write(AppExit::Success);
        } else {
            library.screen = Screen::Library;
            library.browse();
        }
        return;
    }
    let left = matches!(input, Some(Input::Left));
    let right = matches!(input, Some(Input::Right));
    let count = library.entries.len();
    if count == 0 {
        return;
    }
    let selected = library.selected;
    if left {
        library.selected = (selected + count - 1) % count;
    } else if right {
        library.selected = (selected + 1) % count;
    } else {
        match input {
            Some(Input::Up) => library.selected = selected.saturating_sub(layout.columns),
            Some(Input::Down) => library.selected = (selected + layout.columns).min(count - 1),
            Some(Input::Accept) => library.details = true,
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reload_keeps_the_selected_game_id() {
        let games: Vec<GameCard> = serde_json::from_value(serde_json::json!([
            {"id": "a", "name": "A"},
            {"id": "b", "name": "B"}
        ]))
        .unwrap();
        let mut library = Library {
            games,
            running: Running::Idle,
            entries: Vec::new(),
            selected: 0,
            screen: Screen::Library,
            details: false,
        };
        library.browse();
        library.selected = 1;
        library.replace_games(
            serde_json::from_value(serde_json::json!([
                {"id": "b", "name": "B"},
                {"id": "c", "name": "C"}
            ]))
            .unwrap(),
        );
        assert_eq!(library.selected_game().unwrap().id, "b");
    }

    #[test]
    fn reload_to_an_empty_library_does_not_panic() {
        let games: Vec<GameCard> =
            serde_json::from_value(serde_json::json!([{"id": "a", "name": "A"}])).unwrap();
        let mut library = Library {
            games,
            running: Running::Idle,
            entries: Vec::new(),
            selected: 0,
            screen: Screen::Library,
            details: false,
        };
        library.browse();
        library.replace_games(Vec::new());
        assert!(library.selected_game().is_none());
        assert_eq!(library.selected, 0);
    }

    #[test]
    fn relaunch_args_keep_drabi_path_and_system_flag() {
        let with_system: Vec<std::ffi::OsString> =
            ["/usr/bin/frabi", "--drabi", "/opt/drabi", "--system"]
                .iter()
                .map(|value| std::ffi::OsString::from(*value))
                .collect();
        assert_eq!(
            relaunch_args(Path::new("/usr/bin/frabi"), Path::new("/opt/drabi"), true),
            with_system
        );
        let without_system: Vec<std::ffi::OsString> = ["/usr/bin/frabi", "--drabi", "/opt/drabi"]
            .iter()
            .map(|value| std::ffi::OsString::from(*value))
            .collect();
        assert_eq!(
            relaunch_args(Path::new("/usr/bin/frabi"), Path::new("/opt/drabi"), false),
            without_system
        );
    }

    #[test]
    fn play_signals_only_after_success() {
        use std::sync::atomic::{AtomicBool, Ordering};
        let launched = AtomicBool::new(false);
        assert!(play_and_signal(Path::new("false"), "id", &[], &launched).is_err());
        assert!(!launched.load(Ordering::Relaxed));
        play_and_signal(Path::new("true"), "id", &[], &launched).unwrap();
        assert!(launched.load(Ordering::Relaxed));
    }
}
