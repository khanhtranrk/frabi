use crate::{
    drabi::{self, AddSpec, GameCard, InstallSpec},
    forms::{self, FormState},
    hints, label,
    picker::{self, PickerState},
    pointer,
};
use bevy::{
    prelude::*,
    tasks::{IoTaskPool, Task, block_on, poll_once},
    ui::FocusPolicy,
};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nav {
    Up,
    Down,
    Left,
    Right,
    Accept,
    Back,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MenuAction {
    RefreshArtwork,
    CreateShortcut,
    RemoveShortcut,
    Uninstall,
    RemoveGame,
    AddGame,
    InstallGame,
    Doctor,
    Update,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PendingAction {
    Artwork(String),
    CreateShortcut(String),
    RemoveShortcut(String),
    Uninstall { id: String, purge: bool },
    Remove(String),
    Add(AddSpec),
    Install(InstallSpec),
    Doctor,
    Update,
}

impl PendingAction {
    pub fn label(&self) -> String {
        match self {
            Self::Artwork(_) => "Refresh artwork",
            Self::CreateShortcut(_) => "Create shortcut",
            Self::RemoveShortcut(_) => "Remove shortcut",
            Self::Uninstall { .. } => "Uninstall game",
            Self::Remove(_) => "Remove game",
            Self::Add(_) => "Add game",
            Self::Install(_) => "Install game",
            Self::Doctor => "Check runtime",
            Self::Update => "Check for UMU update",
        }
        .into()
    }

    pub fn refresh_library(&self) -> bool {
        matches!(
            self,
            Self::Artwork(_)
                | Self::Add(_)
                | Self::Install(_)
                | Self::Uninstall { .. }
                | Self::Remove(_)
        )
    }

    pub fn run(&self, program: &Path) -> anyhow::Result<JobResult> {
        let message = match self {
            Self::Artwork(id) => drabi::artwork(program, id)?,
            Self::CreateShortcut(id) => drabi::create_shortcut(program, id)?,
            Self::RemoveShortcut(id) => drabi::remove_shortcut(program, id)?,
            Self::Uninstall { id, purge } => drabi::uninstall(program, id, *purge)?,
            Self::Remove(id) => drabi::remove(program, id)?,
            Self::Add(spec) => drabi::add(program, spec)?,
            Self::Install(spec) => drabi::install(program, spec)?,
            Self::Doctor => drabi::doctor(program)?,
            Self::Update => drabi::update(program)?,
        };
        let games = if self.refresh_library() {
            Some(drabi::library(program)?)
        } else {
            None
        };
        Ok(JobResult { message, games })
    }
}

pub struct JobResult {
    pub message: String,
    pub games: Option<Vec<GameCard>>,
}

#[derive(Resource, Default)]
pub struct Job {
    pub label: Option<String>,
    active: Option<Task<anyhow::Result<JobResult>>>,
}

impl Job {
    pub fn start(&mut self, action: PendingAction, program: PathBuf) {
        self.label = Some(action.label());
        self.active = Some(IoTaskPool::get().spawn(async move { action.run(&program) }));
    }

    pub fn poll(&mut self) -> Option<(String, anyhow::Result<JobResult>)> {
        let task = self.active.as_mut()?;
        let result = block_on(poll_once(task))?;
        self.active = None;
        Some((self.label.take().unwrap_or_default(), result))
    }

    pub fn is_active(&self) -> bool {
        self.active.is_some()
    }
}

pub struct MenuState {
    pub title: String,
    pub items: Vec<(String, MenuAction)>,
    pub selected: usize,
    pub game_id: Option<String>,
}

impl MenuState {
    pub fn manage(game_id: String) -> Self {
        Self {
            title: "Manage game".into(),
            items: vec![
                ("Refresh artwork".into(), MenuAction::RefreshArtwork),
                ("Create shortcut".into(), MenuAction::CreateShortcut),
                ("Remove shortcut".into(), MenuAction::RemoveShortcut),
                ("Uninstall".into(), MenuAction::Uninstall),
                ("Remove game".into(), MenuAction::RemoveGame),
            ],
            selected: 0,
            game_id: Some(game_id),
        }
    }

    pub fn tools() -> Self {
        Self {
            title: "Tools".into(),
            items: vec![
                ("Add game".into(), MenuAction::AddGame),
                ("Install game".into(), MenuAction::InstallGame),
                ("Check runtime".into(), MenuAction::Doctor),
                ("Check for UMU update".into(), MenuAction::Update),
            ],
            selected: 0,
            game_id: None,
        }
    }

    pub fn handle(&mut self, nav: Nav) -> MenuOutcome {
        let len = self.items.len();
        if len == 0 {
            return MenuOutcome::Closed;
        }
        match nav {
            Nav::Up => self.selected = (self.selected + len - 1) % len,
            Nav::Down => self.selected = (self.selected + 1) % len,
            Nav::Accept => return MenuOutcome::Chosen(self.items[self.selected].1.clone()),
            Nav::Back => return MenuOutcome::Closed,
            Nav::Left | Nav::Right => {}
        }
        MenuOutcome::None
    }
}

pub struct ConfirmState {
    pub title: String,
    pub message: String,
    pub action: PendingAction,
    pub confirmed: bool,
}

impl ConfirmState {
    pub fn new(title: String, message: String, action: PendingAction) -> Self {
        Self {
            title,
            message,
            action,
            confirmed: false,
        }
    }

    pub fn handle(&mut self, nav: Nav) -> ConfirmOutcome {
        match nav {
            Nav::Up | Nav::Down => self.confirmed = !self.confirmed,
            Nav::Accept if self.confirmed => {
                return ConfirmOutcome::Confirmed(self.action.clone());
            }
            Nav::Accept | Nav::Back => return ConfirmOutcome::Closed,
            Nav::Left | Nav::Right => {}
        }
        ConfirmOutcome::None
    }
}

pub struct OutputState {
    pub title: String,
    pub message: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum MenuOutcome {
    None,
    Chosen(MenuAction),
    Closed,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ConfirmOutcome {
    None,
    Confirmed(PendingAction),
    Closed,
}

#[derive(Resource, Default)]
pub enum Modal {
    #[default]
    Closed,
    Menu(MenuState),
    Confirm(ConfirmState),
    Form(FormState),
    Picker {
        form: FormState,
        picker: PickerState,
    },
    Output(OutputState),
}

#[derive(Component)]
pub struct Overlay;

const TEXT: Color = Color::srgb(0.95, 0.97, 1.);
const MUTED: Color = Color::srgb(0.64, 0.71, 0.81);
const ACCENT: Color = Color::srgb(0.59, 0.93, 0.80);
const INK: Color = Color::srgb(0.04, 0.09, 0.12);
const ROW: Color = Color::srgb(0.14, 0.20, 0.29);

pub fn render(mut commands: Commands, modal: Res<Modal>, overlay: Single<Entity, With<Overlay>>) {
    commands
        .entity(*overlay)
        .despawn_children()
        .with_children(|root| {
            if matches!(*modal, Modal::Closed) {
                return;
            }
            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    width: percent(100),
                    height: percent(100),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    ..default()
                },
                GlobalZIndex(2),
                BackgroundColor(Color::srgba(0., 0., 0., 0.75)),
                Interaction::default(),
                FocusPolicy::Block,
            ))
            .with_children(|backdrop| {
                backdrop
                    .spawn((
                        Node {
                            width: percent(80),
                            max_width: px(620),
                            max_height: percent(86),
                            padding: UiRect::all(px(24)),
                            flex_direction: FlexDirection::Column,
                            row_gap: px(8),
                            overflow: Overflow::clip(),
                            ..default()
                        },
                        BackgroundColor(Color::srgb_u8(23, 32, 47)),
                        BorderRadius::all(px(16)),
                    ))
                    .with_children(|panel| match &*modal {
                        Modal::Closed => {}
                        Modal::Menu(menu) => {
                            label(panel, &menu.title, 30., TEXT);
                            for (index, (name, _)) in menu.items.iter().enumerate() {
                                row(
                                    panel,
                                    name,
                                    menu.selected == index,
                                    pointer::Target::MenuRow(index),
                                );
                            }
                            hints::bar(panel, hints::HintKind::Menu, MUTED, 16.);
                        }
                        Modal::Confirm(confirm) => {
                            label(panel, &confirm.title, 30., TEXT);
                            label(panel, &confirm.message, 18., MUTED);
                            row(
                                panel,
                                "Cancel",
                                !confirm.confirmed,
                                pointer::Target::ConfirmRow(false),
                            );
                            row(
                                panel,
                                &confirm.action.label(),
                                confirm.confirmed,
                                pointer::Target::ConfirmRow(true),
                            );
                            hints::bar(panel, hints::HintKind::Confirm, MUTED, 16.);
                        }
                        Modal::Form(form) => forms::render(panel, form),
                        Modal::Picker { picker, .. } => picker::render(panel, picker),
                        Modal::Output(output) => {
                            label(panel, &output.title, 30., TEXT);
                            label(panel, &output.message, 18., MUTED);
                            hints::bar(panel, hints::HintKind::Output, MUTED, 16.);
                        }
                    });
            });
        });
}

fn row(parent: &mut ChildSpawnerCommands, name: &str, selected: bool, target: pointer::Target) {
    let (background, foreground) = if selected { (ACCENT, INK) } else { (ROW, TEXT) };
    parent
        .spawn((
            Node {
                width: percent(100),
                padding: UiRect::axes(px(14), px(9)),
                ..default()
            },
            BackgroundColor(background),
            BorderRadius::all(px(8)),
            Interaction::default(),
            FocusPolicy::Block,
            target,
        ))
        .with_children(|row| label(row, name, 21., foreground));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manage_menu_wraps_and_returns_the_selected_action() {
        let mut menu = MenuState::manage("game-1".into());
        assert_eq!(menu.items[0].1, MenuAction::RefreshArtwork);
        assert!(matches!(menu.handle(Nav::Up), MenuOutcome::None));
        assert_eq!(menu.selected, menu.items.len() - 1);
        assert!(matches!(
            menu.handle(Nav::Accept),
            MenuOutcome::Chosen(MenuAction::RemoveGame)
        ));
    }

    #[test]
    fn tools_menu_lists_add_install_and_diagnostics() {
        let menu = MenuState::tools();
        let actions: Vec<_> = menu.items.iter().map(|(_, action)| action).collect();
        assert_eq!(
            actions,
            vec![
                &MenuAction::AddGame,
                &MenuAction::InstallGame,
                &MenuAction::Doctor,
                &MenuAction::Update,
            ]
        );
    }

    #[test]
    fn confirm_starts_on_cancel_and_requires_a_second_accept() {
        let action = PendingAction::Remove("game-1".into());
        let mut confirm =
            ConfirmState::new("Remove".into(), "Remove game-1?".into(), action.clone());
        assert!(matches!(
            confirm.handle(Nav::Accept),
            ConfirmOutcome::Closed
        ));
        let mut confirm =
            ConfirmState::new("Remove".into(), "Remove game-1?".into(), action.clone());
        assert!(matches!(confirm.handle(Nav::Down), ConfirmOutcome::None));
        assert_eq!(
            confirm.handle(Nav::Accept),
            ConfirmOutcome::Confirmed(action)
        );
    }

    #[test]
    fn only_mutating_actions_refresh_the_library() {
        assert!(PendingAction::Remove("x".into()).refresh_library());
        assert!(PendingAction::Artwork("x".into()).refresh_library());
        assert!(!PendingAction::Doctor.refresh_library());
    }
}
