mod drabi;
#[path = "ui/forms.rs"]
mod forms;
#[path = "ui/modal.rs"]
mod modal;
#[path = "ui/picker.rs"]
mod picker;
#[path = "ui/screens.rs"]
mod screens;
mod system;
#[path = "ui/system_menu.rs"]
mod system_menu;
#[path = "ui/textures.rs"]
mod textures;

use anyhow::Result;
use bevy::{
    prelude::*,
    tasks::{IoTaskPool, Task, block_on, poll_once},
    window::{MonitorSelection, PrimaryWindow, WindowCloseRequested, WindowMode},
    winit::{UpdateMode, WinitSettings},
};
use clap::Parser;
use drabi::{GameCard, Running};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Duration,
};
use system::SystemAction;

#[derive(Clone, Copy, PartialEq)]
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

    let action = Arc::default();
    let controls = Controls {
        action: Arc::clone(&action),
        drabi: options.drabi,
    };
    let mut app = App::new();
    app.insert_resource(library)
        .insert_resource(controls)
        .init_resource::<Layout>()
        .init_resource::<modal::Modal>()
        .init_resource::<modal::Job>()
        .init_resource::<textures::Cache>()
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
        .add_systems(Startup, setup)
        .add_systems(
            Update,
            (
                measure,
                refresh_running,
                navigate,
                poll_job,
                screens::render.run_if(resource_changed::<Library>.or(resource_changed::<Layout>)),
                screens::update_focus
                    .run_if(resource_changed::<Library>.or(resource_changed::<Layout>)),
                textures::update,
            )
                .chain(),
        );
    if options.system {
        app.init_resource::<system_menu::SystemMenu>().add_systems(
            Update,
            system_menu::render
                .after(navigate)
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

fn navigate(
    (keyboard, controllers): (Res<ButtonInput<KeyCode>>, Query<&Gamepad>),
    mut close: MessageReader<WindowCloseRequested>,
    layout: Res<Layout>,
    mut library: ResMut<Library>,
    controls: Res<Controls>,
    menu: Option<ResMut<system_menu::SystemMenu>>,
    mut exit: MessageWriter<AppExit>,
) {
    use system_menu::{Input, SystemMenu};
    let pressed = |button| controllers.iter().any(|pad| pad.just_pressed(button));
    if close.read().next().is_some() {
        exit.write(AppExit::Success);
        return;
    }
    let input = if keyboard.just_pressed(KeyCode::Escape) || pressed(GamepadButton::East) {
        Some(Input::Back)
    } else if menu.is_some()
        && (keyboard.just_pressed(KeyCode::F1) || pressed(GamepadButton::Start))
    {
        Some(Input::Open)
    } else if keyboard.just_pressed(KeyCode::ArrowUp) || pressed(GamepadButton::DPadUp) {
        Some(Input::Up)
    } else if keyboard.just_pressed(KeyCode::ArrowDown) || pressed(GamepadButton::DPadDown) {
        Some(Input::Down)
    } else if keyboard.just_pressed(KeyCode::Enter) || pressed(GamepadButton::South) {
        Some(Input::Accept)
    } else {
        None
    };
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
    if library.details {
        match input {
            Some(Input::Back) => library.details = false,
            Some(Input::Accept)
                if library.running == Running::Idle
                    && let Some(game) = library.selected_game() =>
            {
                let id = game.id.clone();
                let program = controls.drabi.clone();
                launch(move || drabi::play(&program, &id));
            }
            _ => {}
        }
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
    let left = keyboard.just_pressed(KeyCode::ArrowLeft) || pressed(GamepadButton::DPadLeft);
    let right = keyboard.just_pressed(KeyCode::ArrowRight) || pressed(GamepadButton::DPadRight);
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
}
