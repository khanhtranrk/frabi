use crate::{
    label, pointer,
    system_menu::{Input, SystemMenu},
};
use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    ui::FocusPolicy,
    ui::widget::NodeImageMode,
};

const ACCENT: Color = Color::srgb(0.59, 0.93, 0.80);
const INK: Color = Color::srgb(0.04, 0.09, 0.12);
const KEY_BG: Color = Color::srgb(0.14, 0.20, 0.29);
const KEY_FG: Color = Color::srgb(0.95, 0.97, 1.);
const FACE_X: Color = Color::srgb(0.45, 0.73, 1.);
const FACE_Y: Color = Color::srgb(1., 0.82, 0.32);
const FACE_B: Color = Color::srgb(0.93, 0.45, 0.43);
const FACE_A: Color = Color::srgb(0.43, 0.80, 0.47);
const PS_BG: Color = Color::srgb(0.14, 0.20, 0.29);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Device {
    Keyboard,
    Gamepad,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PadFamily {
    Xbox,
    PlayStation,
}

#[derive(Resource, Clone, Copy, Debug, PartialEq, Eq)]
pub struct InputMode {
    pub device: Device,
    pub pad: PadFamily,
}

impl Default for InputMode {
    fn default() -> Self {
        Self {
            device: Device::Keyboard,
            pad: PadFamily::Xbox,
        }
    }
}

impl InputMode {
    pub fn keyboard(&mut self) {
        self.device = Device::Keyboard;
    }

    pub fn gamepad(&mut self, pad: PadFamily) {
        self.device = Device::Gamepad;
        self.pad = pad;
    }
}

pub fn pad_family(name: Option<&Name>) -> PadFamily {
    let Some(name) = name else {
        return PadFamily::Xbox;
    };
    let name = name.as_str().to_ascii_lowercase();
    if name.contains("xbox") || name.contains("xinput") {
        PadFamily::Xbox
    } else if name.contains("playstation")
        || name.contains("dualshock")
        || name.contains("dualsense")
        || name.contains("sony")
        || name.contains("ps4")
        || name.contains("ps5")
        || name.contains("wireless controller")
    {
        PadFamily::PlayStation
    } else {
        PadFamily::Xbox
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum HintKind {
    Grid,
    Details,
    Play,
    Menu,
    Confirm,
    Output,
    Form,
    Picker,
    System,
    SystemConfirm,
}

type Rendered = (InputMode, bool);

#[derive(Component)]
pub(crate) struct HintBar {
    kind: HintKind,
    color: Color,
    size: f32,
    rendered: Option<Rendered>,
}

pub fn bar(parent: &mut ChildSpawnerCommands, kind: HintKind, color: Color, size: f32) {
    parent.spawn((
        Node {
            align_items: AlignItems::Center,
            flex_wrap: FlexWrap::Wrap,
            column_gap: px(16),
            row_gap: px(6),
            ..default()
        },
        HintBar {
            kind,
            color,
            size,
            rendered: None,
        },
    ));
}

pub fn play(parent: &mut ChildSpawnerCommands) {
    parent.spawn((
        Node {
            padding: UiRect::axes(px(16), px(8)),
            align_items: AlignItems::Center,
            flex_wrap: FlexWrap::Wrap,
            column_gap: px(8),
            row_gap: px(4),
            ..default()
        },
        BackgroundColor(ACCENT),
        BorderRadius::all(px(8)),
        HintBar {
            kind: HintKind::Play,
            color: INK,
            size: 19.,
            rendered: None,
        },
    ));
}

#[derive(Clone, Copy)]
enum Arrow {
    Up,
    Down,
    Left,
    Right,
}

#[derive(Clone, Copy)]
enum Face {
    South,
    East,
    West,
    North,
}

#[derive(Clone, Copy)]
enum Button {
    Text(&'static str),
    Arrows(&'static [Arrow]),
    DPad,
    Pill(&'static str),
    Face(Face),
}

const UP_DOWN: &[Arrow] = &[Arrow::Up, Arrow::Down];
const LEFT_RIGHT: &[Arrow] = &[Arrow::Left, Arrow::Right];

#[derive(Resource)]
pub(crate) struct Icons {
    up: Handle<Image>,
    down: Handle<Image>,
    left: Handle<Image>,
    right: Handle<Image>,
    dpad: Handle<Image>,
    cross: Handle<Image>,
    circle: Handle<Image>,
    square: Handle<Image>,
    triangle: Handle<Image>,
}

impl Icons {
    fn arrow(&self, arrow: Arrow) -> &Handle<Image> {
        match arrow {
            Arrow::Up => &self.up,
            Arrow::Down => &self.down,
            Arrow::Left => &self.left,
            Arrow::Right => &self.right,
        }
    }

    fn ps_face(&self, face: Face) -> &Handle<Image> {
        match face {
            Face::South => &self.cross,
            Face::East => &self.circle,
            Face::West => &self.square,
            Face::North => &self.triangle,
        }
    }
}

pub fn setup_icons(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    let mut add = |draw: fn(Vec2) -> bool| images.add(draw_icon(draw));
    commands.insert_resource(Icons {
        up: add(|p| arrow(p, 0)),
        down: add(|p| arrow(p, 1)),
        left: add(|p| arrow(p, 2)),
        right: add(|p| arrow(p, 3)),
        dpad: add(|p| {
            (p.x.abs() <= 0.28 && p.y.abs() <= 0.85) || (p.y.abs() <= 0.28 && p.x.abs() <= 0.85)
        }),
        cross: add(|p| {
            let u = (p.x + p.y) / 2f32.sqrt();
            let v = (p.x - p.y) / 2f32.sqrt();
            (u.abs() <= 0.20 && v.abs() <= 0.72) || (v.abs() <= 0.20 && u.abs() <= 0.72)
        }),
        circle: add(|p| ((p.x * p.x + p.y * p.y).sqrt() - 0.54).abs() <= 0.16),
        square: add(|p| (p.x.abs().max(p.y.abs()) - 0.55).abs() <= 0.14),
        triangle: add(|p| triangle(p, -0.68, 0.58, 0.72) && !triangle(p, -0.36, 0.30, 0.38)),
    });
}

fn arrow(p: Vec2, direction: usize) -> bool {
    let p = match direction {
        0 => p,
        1 => Vec2::new(p.x, -p.y),
        2 => Vec2::new(-p.y, p.x),
        _ => Vec2::new(p.y, -p.x),
    };
    if p.y < -0.05 {
        p.x.abs() <= 0.70 * ((-0.05 - p.y) / 0.75)
    } else {
        p.x.abs() <= 0.24 && p.y <= 0.82
    }
}

fn triangle(p: Vec2, apex: f32, base: f32, half_width: f32) -> bool {
    p.y >= apex && p.y <= base && p.x.abs() <= (p.y - apex) / (base - apex) * half_width
}

fn draw_icon(draw: fn(Vec2) -> bool) -> Image {
    const SIZE: u32 = 32;
    const SAMPLES: u32 = 4;
    let mut data = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let mut hits = 0;
            for sy in 0..SAMPLES {
                for sx in 0..SAMPLES {
                    let fx = (x as f32 + (sx as f32 + 0.5) / SAMPLES as f32) / SIZE as f32;
                    let fy = (y as f32 + (sy as f32 + 0.5) / SAMPLES as f32) / SIZE as f32;
                    if draw(Vec2::new(fx * 2. - 1., fy * 2. - 1.)) {
                        hits += 1;
                    }
                }
            }
            let alpha = (hits as f32 / (SAMPLES * SAMPLES) as f32 * 255.) as u8;
            data.extend_from_slice(&[255, 255, 255, alpha]);
        }
    }
    Image::new(
        Extent3d {
            width: SIZE,
            height: SIZE,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    )
}

pub fn update(
    mode: Res<InputMode>,
    icons: Res<Icons>,
    system: Option<Res<SystemMenu>>,
    mut commands: Commands,
    mut bars: Query<(Entity, &mut HintBar)>,
) {
    let rendered = (*mode, system.is_some());
    for (entity, mut bar) in &mut bars {
        if bar.rendered == Some(rendered) {
            continue;
        }
        bar.rendered = Some(rendered);
        let kind = bar.kind;
        let color = bar.color;
        let size = bar.size;
        commands
            .entity(entity)
            .despawn_children()
            .with_children(|parent| {
                fill(parent, kind, *mode, &icons, system.is_some(), size, color)
            });
    }
}

fn fill(
    parent: &mut ChildSpawnerCommands,
    kind: HintKind,
    mode: InputMode,
    icons: &Icons,
    has_system: bool,
    size: f32,
    color: Color,
) {
    let mut items: Vec<(Vec<Button>, &'static str)> = Vec::new();
    match (kind, mode.device) {
        (HintKind::Grid, Device::Keyboard) => {
            items.push((vec![Button::Arrows(UP_DOWN)], "Browse"));
            items.push((vec![Button::Text("Enter")], "Details"));
            items.push((vec![Button::Text("T")], "Tools"));
            items.push((vec![Button::Text("Q"), Button::Text("E")], "Tabs"));
            items.push((vec![Button::Text("Esc")], "Back"));
        }
        (HintKind::Grid, Device::Gamepad) => {
            items.push((vec![Button::DPad], "Browse"));
            items.push((vec![Button::Face(Face::South)], "Details"));
            items.push((vec![Button::Face(Face::West)], "Tools"));
            items.push((vec![Button::Pill("LB"), Button::Pill("RB")], "Tabs"));
            items.push((vec![Button::Face(Face::East)], "Back"));
        }
        (HintKind::Details, Device::Keyboard) => {
            items.push((vec![Button::Text("M")], "Manage"));
            items.push((vec![Button::Text("Esc")], "Back"));
        }
        (HintKind::Details, Device::Gamepad) => {
            items.push((vec![Button::Face(Face::North)], "Manage"));
            items.push((vec![Button::Face(Face::East)], "Back"));
        }
        (HintKind::Play, Device::Keyboard) => {
            items.push((vec![Button::Text("Enter")], "Play"));
        }
        (HintKind::Play, Device::Gamepad) => {
            items.push((vec![Button::Face(Face::South)], "Play"));
        }
        (
            HintKind::Menu | HintKind::Confirm | HintKind::System | HintKind::SystemConfirm,
            Device::Keyboard,
        ) => {
            items.push((vec![Button::Text("Enter")], "Select"));
            items.push((vec![Button::Text("Esc")], "Back"));
        }
        (
            HintKind::Menu | HintKind::Confirm | HintKind::System | HintKind::SystemConfirm,
            Device::Gamepad,
        ) => {
            items.push((vec![Button::Face(Face::South)], "Select"));
            items.push((vec![Button::Face(Face::East)], "Back"));
        }
        (HintKind::Output, Device::Keyboard) => {
            items.push((vec![Button::Text("Enter")], "Close"));
        }
        (HintKind::Output, Device::Gamepad) => {
            items.push((vec![Button::Face(Face::South)], "Close"));
        }
        (HintKind::Form, Device::Keyboard) => {
            items.push((vec![Button::Arrows(UP_DOWN)], "Field"));
            items.push((vec![Button::Arrows(LEFT_RIGHT)], "Toggle"));
            items.push((vec![Button::Text("Enter")], "Activate"));
            items.push((vec![Button::Text("Esc")], "Cancel"));
        }
        (HintKind::Form, Device::Gamepad) => {
            items.push((vec![Button::DPad], "Field"));
            items.push((vec![Button::DPad], "Toggle"));
            items.push((vec![Button::Face(Face::South)], "Activate"));
            items.push((vec![Button::Face(Face::East)], "Cancel"));
        }
        (HintKind::Picker, Device::Keyboard) => {
            items.push((vec![Button::Arrows(UP_DOWN)], "Browse"));
            items.push((vec![Button::Text("Enter")], "Open or select"));
            items.push((vec![Button::Text("Esc")], "Back"));
        }
        (HintKind::Picker, Device::Gamepad) => {
            items.push((vec![Button::DPad], "Browse"));
            items.push((vec![Button::Face(Face::South)], "Open or select"));
            items.push((vec![Button::Face(Face::East)], "Back"));
        }
    }
    if kind == HintKind::Grid && has_system {
        match mode.device {
            Device::Keyboard => items.push((vec![Button::Text("F1")], "System")),
            Device::Gamepad => items.push((vec![Button::Pill("Start")], "System")),
        }
    }
    let on_accent = kind == HintKind::Play;
    for (buttons, text) in items {
        let mut item = parent.spawn((
            Node {
                align_items: AlignItems::Center,
                column_gap: px(6),
                ..default()
            },
            Interaction::default(),
            FocusPolicy::Block,
        ));
        if let Some(action) = hint_action(kind, text) {
            item.insert(pointer::Target::Hint(action));
        }
        item.with_children(|item| {
            item.spawn(Node {
                align_items: AlignItems::Center,
                column_gap: px(4),
                ..default()
            })
            .with_children(|keys| {
                for button in buttons {
                    spawn_button(keys, button, mode, icons, on_accent);
                }
            });
            label(item, text, size, color);
        });
    }
    if kind == HintKind::Form && mode.device == Device::Gamepad {
        label(parent, "Typing needs a keyboard", size - 1., color);
    }
}

fn hint_action(kind: HintKind, text: &str) -> Option<Input> {
    use HintKind::*;
    match (kind, text) {
        (Grid, "Details") => Some(Input::Accept),
        (Grid, "Tools") => Some(Input::Tools),
        (Grid, "Back") => Some(Input::Back),
        (Grid, "System") => Some(Input::Open),
        (Details, "Manage") => Some(Input::Manage),
        (Details, "Back") => Some(Input::Back),
        (Play, "Play") => Some(Input::Accept),
        (Menu | Confirm | System | SystemConfirm, "Select") => Some(Input::Accept),
        (Menu | Confirm | System | SystemConfirm, "Back") => Some(Input::Back),
        (Output, "Close") => Some(Input::Accept),
        (Form, "Activate") => Some(Input::Accept),
        (Form, "Toggle") => Some(Input::Right),
        (Form, "Cancel") => Some(Input::Back),
        (Picker, "Open or select") => Some(Input::Accept),
        (Picker, "Back") => Some(Input::Back),
        _ => None,
    }
}

fn key_colors(on_accent: bool) -> (Color, Color) {
    if on_accent {
        (INK, ACCENT)
    } else {
        (KEY_BG, KEY_FG)
    }
}

fn spawn_button(
    parent: &mut ChildSpawnerCommands,
    button: Button,
    mode: InputMode,
    icons: &Icons,
    on_accent: bool,
) {
    let (background, foreground) = key_colors(on_accent);
    match button {
        Button::Text(text) => spawn_keycap(parent, background, |key| {
            label(key, text, 13., foreground);
        }),
        Button::Arrows(arrows) => spawn_keycap(parent, background, |key| {
            for arrow in arrows {
                spawn_icon(key, icons.arrow(*arrow), foreground, 13.);
            }
        }),
        Button::DPad => spawn_keycap(parent, background, |key| {
            spawn_icon(key, &icons.dpad, foreground, 15.);
        }),
        Button::Pill(text) => {
            parent
                .spawn((
                    Node {
                        height: px(22),
                        padding: UiRect::axes(px(8), px(0)),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        ..default()
                    },
                    BackgroundColor(background),
                    BorderRadius::all(px(5)),
                ))
                .with_children(|pill| {
                    label(pill, text, 12., foreground);
                });
        }
        Button::Face(face) => spawn_face(parent, mode.pad, face, icons, on_accent),
    }
}

fn spawn_keycap(
    parent: &mut ChildSpawnerCommands,
    background: Color,
    build: impl FnOnce(&mut ChildSpawnerCommands),
) {
    parent
        .spawn((
            Node {
                height: px(22),
                min_width: px(24),
                padding: UiRect::axes(px(6), px(0)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                column_gap: px(3),
                ..default()
            },
            BackgroundColor(background),
            BorderRadius::all(px(5)),
        ))
        .with_children(build);
}

fn spawn_face(
    parent: &mut ChildSpawnerCommands,
    pad: PadFamily,
    face: Face,
    icons: &Icons,
    on_accent: bool,
) {
    let (background, foreground) = match pad {
        PadFamily::Xbox => (xbox_color(face), INK),
        PadFamily::PlayStation => (PS_BG, if on_accent { ACCENT } else { KEY_FG }),
    };
    parent
        .spawn((
            Node {
                width: px(22),
                height: px(22),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(background),
            BorderRadius::all(px(11)),
        ))
        .with_children(|button| match pad {
            PadFamily::Xbox => {
                label(button, xbox_letter(face), 13., foreground);
            }
            PadFamily::PlayStation => {
                spawn_icon(button, icons.ps_face(face), foreground, 14.);
            }
        });
}

fn spawn_icon(parent: &mut ChildSpawnerCommands, image: &Handle<Image>, color: Color, size: f32) {
    parent.spawn((
        ImageNode {
            image: image.clone(),
            color,
            image_mode: NodeImageMode::Stretch,
            ..default()
        },
        Node {
            width: px(size),
            height: px(size),
            ..default()
        },
    ));
}

fn xbox_color(face: Face) -> Color {
    match face {
        Face::South => FACE_A,
        Face::East => FACE_B,
        Face::West => FACE_X,
        Face::North => FACE_Y,
    }
}

fn xbox_letter(face: Face) -> &'static str {
    match face {
        Face::South => "A",
        Face::East => "B",
        Face::West => "X",
        Face::North => "Y",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_playstation_and_xbox_names() {
        assert_eq!(
            pad_family(Some(&Name::new("DualSense Wireless Controller"))),
            PadFamily::PlayStation
        );
        assert_eq!(
            pad_family(Some(&Name::new("Xbox Wireless Controller"))),
            PadFamily::Xbox
        );
        assert_eq!(pad_family(None), PadFamily::Xbox);
    }

    fn icons() -> Icons {
        Icons {
            up: default(),
            down: default(),
            left: default(),
            right: default(),
            dpad: default(),
            cross: default(),
            circle: default(),
            square: default(),
            triangle: default(),
        }
    }

    #[test]
    fn hints_repopulate_in_place_when_input_mode_changes() {
        let mut app = App::new();
        app.insert_resource(InputMode::default())
            .insert_resource(icons())
            .add_systems(Update, update);
        let entity = app
            .world_mut()
            .spawn((
                Node::default(),
                HintBar {
                    kind: HintKind::Form,
                    color: Color::WHITE,
                    size: 15.,
                    rendered: None,
                },
            ))
            .id();
        app.update();
        assert_eq!(
            app.world().entity(entity).get::<Children>().unwrap().len(),
            4
        );

        app.world_mut()
            .resource_mut::<InputMode>()
            .gamepad(PadFamily::Xbox);
        app.update();
        assert_eq!(
            app.world().entity(entity).get::<Children>().unwrap().len(),
            5
        );
        assert_eq!(
            app.world()
                .entity(entity)
                .get::<HintBar>()
                .unwrap()
                .rendered
                .unwrap()
                .0,
            InputMode {
                device: Device::Gamepad,
                pad: PadFamily::Xbox
            }
        );
    }

    #[test]
    fn generated_icons_have_drawn_and_transparent_pixels() {
        let image = draw_icon(|p| ((p.x * p.x + p.y * p.y).sqrt() - 0.54).abs() <= 0.16);
        let data = image.data.unwrap();
        assert!(data.chunks(4).any(|pixel| pixel[3] > 0));
        assert!(data.chunks(4).any(|pixel| pixel[3] == 0));
    }
}
