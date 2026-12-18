use crate::{
    GameCard, Layout, Library, Running, Screen, hints, label, pointer,
    textures::{Artwork, Kind},
};
use bevy::{prelude::*, ui::FocusPolicy, ui::widget::NodeImageMode};

const TEXT: Color = Color::srgb(0.95, 0.97, 1.);
const MUTED: Color = Color::srgb(0.64, 0.71, 0.81);
const ACCENT: Color = Color::srgb(0.59, 0.93, 0.80);
const INK: Color = Color::srgb(0.04, 0.09, 0.12);
const PANEL: Color = Color::srgb(0.09, 0.14, 0.21);

#[derive(Component)]
pub struct Root;

#[derive(PartialEq)]
pub enum View {
    Grid {
        screen: Screen,
        start: usize,
        layout: Layout,
    },
    Details(usize, Running),
}

#[derive(Component)]
pub enum Focus {
    Title,
    Position,
    RunningStatus,
    Tile(usize),
}

fn page_start(library: &Library, layout: &Layout) -> usize {
    let size = (layout.columns * layout.rows).max(1);
    library.selected / size * size
}

pub fn fullscreen() -> Node {
    Node {
        position_type: PositionType::Absolute,
        width: percent(100),
        height: percent(100),
        ..default()
    }
}

pub fn render(
    mut commands: Commands,
    library: Res<Library>,
    layout: Res<Layout>,
    root: Single<Entity, With<Root>>,
    mut current: Local<Option<View>>,
) {
    let view = if library.details {
        View::Details(library.selected, library.running.clone())
    } else {
        View::Grid {
            screen: library.screen,
            start: page_start(&library, &layout),
            layout: *layout,
        }
    };
    // Keep artwork entities (and their current opacity) through focus changes.
    if current.as_ref() == Some(&view) {
        return;
    }
    *current = Some(view);
    commands
        .entity(*root)
        .despawn_children()
        .with_children(|root| {
            if library.details
                && let Some(game) = library.selected_game()
            {
                details(root, game, &library);
                return;
            }
            root.spawn(Node {
                width: percent(100),
                height: percent(100),
                padding: UiRect::axes(percent(5), percent(4)),
                flex_direction: FlexDirection::Column,
                row_gap: px(16),
                overflow: Overflow::clip(),
                ..default()
            })
            .with_children(|page| {
                page.spawn(Node {
                    align_items: AlignItems::Center,
                    column_gap: px(22),
                    flex_wrap: FlexWrap::Wrap,
                    ..default()
                })
                .with_children(|bar| {
                    label(bar, "Frabi", 30., TEXT);
                    for (screen, name) in Screen::TABS {
                        bar.spawn((
                            Node::default(),
                            Interaction::default(),
                            FocusPolicy::Block,
                            pointer::Target::Tab(screen),
                        ))
                        .with_children(|tab| {
                            if library.screen == screen {
                                pill(tab, name);
                            } else {
                                label(tab, name, 18., MUTED);
                            }
                        });
                    }
                });
                page.spawn((
                    Focus::RunningStatus,
                    Text::default(),
                    TextFont::from_font_size(18.),
                    TextColor(ACCENT),
                ));
                shelf(page, &library, &layout);
                hints::bar(page, hints::HintKind::Grid, MUTED, 15.);
            });
        });
}

fn pill(parent: &mut ChildSpawnerCommands, text: &str) {
    parent
        .spawn((
            Node {
                padding: UiRect::axes(px(16), px(8)),
                ..default()
            },
            BackgroundColor(ACCENT),
            BorderRadius::all(px(8)),
        ))
        .with_children(|item| label(item, text, 19., INK));
}

fn shelf(parent: &mut ChildSpawnerCommands, library: &Library, layout: &Layout) {
    let page_size = (layout.columns * layout.rows).max(1);
    let start = page_start(library, layout);
    parent
        .spawn(Node {
            flex_grow: 1.,
            flex_direction: FlexDirection::Column,
            row_gap: px(12),
            ..default()
        })
        .with_children(|body| {
            if library.entries.is_empty() {
                let (title, message) = if library.screen == Screen::Recent {
                    ("No recent games", "Play a registered game to see it here.")
                } else {
                    (
                        "Your library is empty",
                        "Open Tools to add or install a game.",
                    )
                };
                label(body, title, 34., TEXT);
                label(body, message, 18., MUTED);
                return;
            }
            body.spawn((
                Focus::Title,
                Text::default(),
                TextFont::from_font_size(36.),
                TextColor(TEXT),
            ));
            let page = &library.entries[start..library.entries.len().min(start + page_size)];
            for (row, games) in page.chunks(layout.columns.max(1)).enumerate() {
                body.spawn(Node {
                    column_gap: px(16),
                    ..default()
                })
                .with_children(|line| {
                    for (column, &index) in games.iter().enumerate() {
                        tile(
                            line,
                            &library.games[index],
                            layout,
                            start + row * layout.columns + column,
                        );
                    }
                });
            }
            body.spawn((
                Focus::Position,
                Text::default(),
                TextFont::from_font_size(16.),
                TextColor(MUTED),
            ));
        });
}

fn tile(parent: &mut ChildSpawnerCommands, game: &GameCard, layout: &Layout, index: usize) {
    parent
        .spawn((
            Node {
                width: px(layout.cover_width),
                flex_direction: FlexDirection::Column,
                flex_shrink: 0.,
                row_gap: px(6),
                ..default()
            },
            Interaction::default(),
            FocusPolicy::Block,
            pointer::Target::Tile(index),
        ))
        .with_children(|tile| {
            tile.spawn((
                Node {
                    height: px(layout.cover_height),
                    width: percent(100),
                    border: UiRect::all(px(3)),
                    padding: UiRect::all(px(3)),
                    ..default()
                },
                Focus::Tile(index),
                BorderColor::all(Color::NONE),
                BorderRadius::all(px(12)),
            ))
            .with_children(|frame| {
                frame
                    .spawn((
                        Node {
                            width: percent(100),
                            height: percent(100),
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            overflow: Overflow::clip(),
                            ..default()
                        },
                        BackgroundColor(PANEL),
                        BorderRadius::all(px(8)),
                    ))
                    .with_children(|cover| {
                        let initials: String = game
                            .name
                            .split_whitespace()
                            .filter_map(|word| word.chars().next())
                            .take(2)
                            .flat_map(char::to_uppercase)
                            .collect();
                        label(cover, initials, 44., MUTED);
                        if let Some(path) = &game.grid {
                            cover.spawn((
                                Artwork(path.clone(), Kind::Cover),
                                full_image(),
                                fullscreen(),
                            ));
                        } else if let Some(path) = &game.icon {
                            cover.spawn((
                                Artwork(path.clone(), Kind::Icon),
                                ImageNode::default(),
                                Node {
                                    position_type: PositionType::Absolute,
                                    ..default()
                                },
                            ));
                        }
                    });
            });
            tile.spawn(Node {
                width: percent(100),
                height: px(24),
                overflow: Overflow::clip(),
                ..default()
            })
            .with_children(|caption| {
                caption.spawn((
                    Focus::Tile(index),
                    Text::new(&game.name),
                    TextFont::from_font_size(17.),
                    TextColor(TEXT),
                ));
            });
        });
}

type FocusElements<'a> = (
    &'a Focus,
    Option<&'a mut Text>,
    Option<&'a mut BorderColor>,
    Option<&'a mut TextColor>,
);

pub fn update_focus(library: Res<Library>, mut elements: Query<FocusElements>) {
    for (focus, text, border, color) in &mut elements {
        match focus {
            Focus::Title => {
                if let (Some(mut text), Some(game)) = (text, library.selected_game()) {
                    text.0.clone_from(&game.name);
                }
            }
            Focus::Position => {
                if let Some(mut text) = text {
                    text.0 = format!("{} / {}", library.selected + 1, library.entries.len());
                }
            }
            Focus::RunningStatus => {
                if let Some(mut text) = text {
                    text.0 = library.running_label();
                }
            }
            Focus::Tile(index) => {
                let selected = *index == library.selected;
                if let Some(mut border) = border {
                    *border = BorderColor::all(if selected { ACCENT } else { Color::NONE });
                }
                if let Some(mut color) = color {
                    color.0 = if selected { ACCENT } else { TEXT };
                }
            }
        }
    }
}

fn full_image() -> ImageNode {
    ImageNode {
        image_mode: NodeImageMode::Stretch,
        ..default()
    }
}

fn details(parent: &mut ChildSpawnerCommands, game: &GameCard, library: &Library) {
    if let Some(path) = &game.hero {
        parent.spawn((
            Artwork(path.clone(), Kind::Hero),
            full_image(),
            fullscreen(),
        ));
        parent.spawn((
            fullscreen(),
            BackgroundColor(Color::srgba(0.03, 0.05, 0.08, 0.64)),
        ));
    }
    parent
        .spawn(Node {
            width: percent(100),
            height: percent(100),
            padding: UiRect::axes(percent(6), percent(6)),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Start,
            justify_content: JustifyContent::End,
            row_gap: px(14),
            ..default()
        })
        .with_children(|body| {
            if let Some(path) = game.logo.as_ref().or(game.icon.as_ref()) {
                let kind = if game.logo.is_some() {
                    Kind::Logo
                } else {
                    Kind::Icon
                };
                body.spawn((
                    Artwork(path.clone(), kind),
                    ImageNode::default(),
                    Node::default(),
                ));
            }
            label(body, &game.name, 48., TEXT);
            let metadata: Vec<_> = [game.publisher.as_deref(), game.version.as_deref()]
                .into_iter()
                .flatten()
                .collect();
            if !metadata.is_empty() {
                label(body, metadata.join("  /  "), 20., TEXT);
            }
            if let Some(seconds) = game.playtime {
                label(
                    body,
                    format!("Played {} h {} min", seconds / 3600, seconds / 60 % 60),
                    18.,
                    MUTED,
                );
            }
            if library.running == Running::Idle {
                hints::play(body);
            } else {
                label(body, library.running_label(), 20., ACCENT);
            }
            hints::bar(body, hints::HintKind::Details, TEXT, 17.);
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moving_focus_on_a_page_keeps_artwork_entities() {
        let games: Vec<GameCard> = serde_json::from_value(serde_json::json!([
            {"id": "first", "name": "First", "grid": "first.jpg"},
            {"id": "second", "name": "Second", "grid": "second.jpg"}
        ]))
        .unwrap();
        let mut app = App::new();
        let mut library = Library {
            games,
            running: Running::Idle,
            entries: Vec::new(),
            selected: 0,
            screen: Screen::Library,
            details: false,
        };
        library.browse();
        app.insert_resource(library)
            .insert_resource(Layout {
                columns: 2,
                rows: 1,
                cover_width: 160.,
                cover_height: 240.,
            })
            .add_systems(Update, (render, update_focus).chain());
        app.world_mut().spawn((Root, fullscreen()));
        app.update();
        let world = app.world_mut();
        let mut artwork = world.query_filtered::<Entity, With<Artwork>>();
        let before: Vec<_> = artwork.iter(world).collect();
        assert_eq!(before.len(), 2);

        world.resource_mut::<Library>().selected = 1;
        app.update();
        let world = app.world_mut();
        assert_eq!(artwork.iter(world).collect::<Vec<_>>(), before);
        let mut focus = world.query::<(&Focus, &BorderColor)>();
        assert!(focus.iter(world).any(|(marker, border)| {
            matches!(marker, Focus::Tile(1)) && *border == BorderColor::all(ACCENT)
        }));
    }
}
