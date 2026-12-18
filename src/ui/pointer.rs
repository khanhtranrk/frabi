use crate::{
    Library, Screen,
    modal::{Job, Modal},
    system_menu::{Input, SystemMenu},
};
use bevy::{prelude::*, window::CursorMoved};

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Tile(usize),
    Tab(Screen),
    Hint(Input),
    MenuRow(usize),
    ConfirmRow(bool),
    FormRow(usize),
    PickerRow(usize),
    SystemRow(usize),
    SystemConfirmRow(bool),
}

#[derive(Resource, Default)]
pub struct Click(pub Option<Target>);

pub fn update(
    mut library: ResMut<Library>,
    mut modal: ResMut<Modal>,
    mut menu: Option<ResMut<SystemMenu>>,
    job: Res<Job>,
    mut cursor_moved: MessageReader<CursorMoved>,
    interactions: Query<(&Interaction, &Target), Changed<Interaction>>,
    mut click: ResMut<Click>,
) {
    let pointer_moved = cursor_moved.read().next().is_some();
    for (interaction, target) in &interactions {
        match interaction {
            Interaction::Hovered if pointer_moved => match *target {
                Target::SystemRow(index) => {
                    let changed = matches!(
                        menu.as_deref(),
                        Some(SystemMenu::Actions(current)) if *current != index
                    );
                    if changed && let Some(menu) = menu.as_deref_mut() {
                        menu.select(index);
                    }
                }
                Target::SystemConfirmRow(confirmed) => {
                    let changed = matches!(
                        menu.as_deref(),
                        Some(SystemMenu::Confirm { confirmed: current, .. }) if *current != confirmed
                    );
                    if changed && let Some(menu) = menu.as_deref_mut() {
                        menu.set_confirmed(confirmed);
                    }
                }
                other => {
                    let menu_open = menu
                        .as_deref()
                        .is_some_and(|menu| *menu != SystemMenu::Closed);
                    hover(&mut library, &mut modal, menu_open, job.is_active(), other);
                }
            },
            Interaction::Pressed => click.0 = Some(*target),
            Interaction::Hovered | Interaction::None => {}
        }
    }
}

fn hover(
    library: &mut Library,
    modal: &mut Modal,
    menu_open: bool,
    job_active: bool,
    target: Target,
) {
    match target {
        Target::Tile(index) => {
            if matches!(*modal, Modal::Closed)
                && !library.details
                && !job_active
                && !menu_open
                && index < library.entries.len()
                && library.selected != index
            {
                library.selected = index;
            }
        }
        Target::MenuRow(index) => {
            let changed = matches!(&*modal, Modal::Menu(state) if state.selected != index && index < state.items.len());
            if changed && let Modal::Menu(state) = &mut *modal {
                state.selected = index;
            }
        }
        Target::ConfirmRow(confirmed) => {
            let changed = matches!(&*modal, Modal::Confirm(state) if state.confirmed != confirmed);
            if changed && let Modal::Confirm(state) = &mut *modal {
                state.confirmed = confirmed;
            }
        }
        Target::FormRow(index) => {
            let changed = matches!(&*modal, Modal::Form(form) if form.selected != index && index < form.fields.len());
            if changed && let Modal::Form(form) = &mut *modal {
                form.selected = index;
            }
        }
        Target::PickerRow(index) => {
            let changed = matches!(&*modal, Modal::Picker { picker, .. } if picker.selected != index && index < picker.rows.len());
            if changed && let Modal::Picker { picker, .. } = &mut *modal {
                picker.selected = index;
            }
        }
        Target::Tab(_) | Target::Hint(_) | Target::SystemRow(_) | Target::SystemConfirmRow(_) => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Running, modal::MenuState};

    #[test]
    fn hovering_a_menu_row_selects_it_and_clicking_records_the_target() {
        let mut app = App::new();
        app.insert_resource(Library {
            games: Vec::new(),
            running: Running::Idle,
            entries: Vec::new(),
            selected: 0,
            screen: Screen::Library,
            details: false,
        })
        .init_resource::<Modal>()
        .init_resource::<Job>()
        .init_resource::<Click>()
        .add_message::<CursorMoved>()
        .add_systems(Update, update);
        *app.world_mut().resource_mut::<Modal>() = Modal::Menu(MenuState::tools());

        app.world_mut()
            .spawn((Interaction::Hovered, Target::MenuRow(2)));
        app.world_mut().write_message(CursorMoved {
            window: Entity::PLACEHOLDER,
            position: Vec2::ZERO,
            delta: Some(Vec2::ZERO),
        });
        app.update();
        let Modal::Menu(menu) = app.world().resource::<Modal>() else {
            panic!()
        };
        assert_eq!(menu.selected, 2);

        app.world_mut()
            .spawn((Interaction::Pressed, Target::MenuRow(1)));
        app.update();
        assert_eq!(app.world().resource::<Click>().0, Some(Target::MenuRow(1)));
    }
}
