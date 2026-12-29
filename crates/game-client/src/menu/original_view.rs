//! The original look of the menus (rev/menus.md "Original look (rendering, specific to the original)"), with an
//! install: each frame composed by `original_draw` from `data/fenew` as one 640x480 picture, scaled to the largest
//! 4:3 the window holds with black around it. Invisible boxes over its entries (`MenuItem`, `ui_button`) feed the
//! same menu input as our look. Ours draws instead with `--no-original`, when the files do not load, for the CJK
//! languages, and on the pages it does not draw (`original_draw::drawn_original`).

use super::bevy_view::{MenuItem, MenuRoot};
use super::nav::MenuNav;
use super::original_draw::{self, Layout, Metrics, Scene};
use super::pages::{Action, Page};
use super::pages::{Shown, label, title};
use super::{AppState, MenuSystems, view};
use crate::audio_mix::{Level, Mixer, Slot};
use crate::camera::OverlayCamera;
use crate::game_speed::GameSpeed;
use crate::language::{Language, PlayerLanguage};
use crate::world::LevelList;
use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use pop3_format::fenew::FrontEnd;
use std::sync::Arc;

/// The cursor glow's frame time, seconds.
const GLOW_FRAME_SECS: f32 = 0.1;

/// The front end's files, once loaded; None: ours draws every page.
#[derive(Resource, Default)]
pub struct OriginalLook {
    front: Option<Arc<FrontEnd>>,
    /// The language it was loaded for, or tried.
    tried: Option<Language>,
}

impl OriginalLook {
    /// Whether the original look draws `page`.
    pub fn draws(&self, page: super::pages::Page) -> bool {
        self.front.is_some() && original_draw::drawn_original(page)
    }
}

/// Our look draws the page shown.
pub fn ours_draws(look: Res<OriginalLook>, nav: Res<MenuNav>) -> bool {
    !look.draws(nav.page())
}

#[derive(Component)]
struct OriginalRoot;
#[derive(Component)]
struct OriginalPicture(Handle<Image>);
/// An invisible box over an entry, its place in the frame's list of boxes.
#[derive(Component)]
struct HitBox(usize);

/// The sliders on the page drawn last, in frame pixels: the track's top-left and the volume it sets.
#[derive(Resource, Default)]
struct SliderRects(Vec<((i32, i32), Slot)>);

pub struct OriginalMenuView;

impl Plugin for OriginalMenuView {
    fn build(&self, app: &mut App) {
        app.init_resource::<OriginalLook>()
            .init_resource::<SliderRects>()
            .init_resource::<PauseOpened>()
            .add_systems(OnEnter(AppState::Paused), pause_opened)
            .add_systems(OnExit(AppState::Menu), give_the_pointer_back)
            .add_systems(Startup, spawn_root)
            .add_systems(Update, load_front_end)
            .add_systems(
                Update,
                draw.after(super::input::menu_input)
                    .in_set(MenuSystems)
                    .run_if(in_state(AppState::Menu).or_else(in_state(AppState::Paused))),
            )
            .add_systems(
                Update,
                drag_sliders
                    .before(draw)
                    .in_set(MenuSystems)
                    .run_if(in_state(AppState::Menu).or_else(in_state(AppState::Paused))),
            )
            .add_systems(Update, show_root);
    }
}

/// Again when the language changes: each has its font and its logo; English ones when its own are not there.
fn load_front_end(
    levels: Option<Res<LevelList>>,
    language: Res<PlayerLanguage>,
    mut look: ResMut<OriginalLook>,
) {
    let Some(levels) = levels else {
        return;
    };
    if look.tried == Some(language.now) {
        return;
    }
    look.tried = Some(language.now);
    if !levels.original_art {
        return;
    }
    let load = |l: Language| FrontEnd::load(&levels.data_dir, 0, l.number().into());
    match load(language.now).or_else(|_| load(Language::English)) {
        Ok(fe) => look.front = Some(Arc::new(fe)),
        Err(why) => warn!("menus: our look, the original's files did not load: {why}"),
    }
}

fn spawn_root(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    overlay: Single<Entity, With<OverlayCamera>>,
) {
    let image = images.add(Image::new_fill(
        Extent3d {
            width: original_draw::W as u32,
            height: original_draw::H as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        &[0, 0, 0, 0],
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    ));
    commands
        .spawn((
            OriginalRoot,
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(Color::BLACK),
            GlobalZIndex(i32::MAX - 9),
            UiTargetCamera(*overlay),
            Visibility::Hidden,
        ))
        .with_child((
            OriginalPicture(image.clone()),
            Node::default(),
            ImageNode::new(image).with_mode(NodeImageMode::Stretch),
        ));
}

/// The original root over the menus while it draws the page, our root otherwise.
fn show_root(
    state: Res<State<AppState>>,
    look: Res<OriginalLook>,
    nav: Res<MenuNav>,
    mut roots: Query<
        (&mut Visibility, &mut BackgroundColor),
        (With<OriginalRoot>, Without<MenuRoot>),
    >,
    mut ours: Query<&mut Visibility, (With<MenuRoot>, Without<OriginalRoot>)>,
) {
    let menu = view(*state.get()).menu.is_some();
    let original = menu && look.draws(nav.page());
    for (mut vis, mut bg) in &mut roots {
        vis.set_if_neq(if original {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        let fill = if *state.get() == AppState::Menu {
            Color::BLACK
        } else {
            super::DIM
        };
        if bg.0 != fill {
            bg.0 = fill;
        }
    }
    if let Some(want) = ours_visibility(menu, original) {
        for mut vis in &mut ours {
            vis.set_if_neq(want);
        }
    }
}

/// Our menu's visibility while a menu is up: hidden under the original look, shown again on a page only ours draws
/// (the save name, the shortcuts); None without a menu (`show_state` hides it).
fn ours_visibility(menu: bool, original: bool) -> Option<Visibility> {
    menu.then_some(if original {
        Visibility::Hidden
    } else {
        Visibility::Inherited
    })
}

/// Where the picture stands in a screen of `screen` logical pixels: its top-left and size.
pub fn picture_rect(screen: Vec2) -> (Vec2, Vec2) {
    let size = crate::movie::fit(screen, original_draw::W as f32 / original_draw::H as f32);
    ((screen - size) / 2.0, size)
}

/// A screen point in the picture's 640x480 pixels, if on it.
pub fn to_frame(point: Vec2, screen: Vec2) -> Option<(i32, i32)> {
    let (origin, size) = picture_rect(screen);
    let p = (point - origin) / size;
    ((0.0..1.0).contains(&p.x) && (0.0..1.0).contains(&p.y)).then_some((
        (p.x * original_draw::W as f32) as i32,
        (p.y * original_draw::H as f32) as i32,
    ))
}

/// The light the shadows are cast from: the pointer in mouse mode, else the focused entry's centre.
pub fn light(layout: &Layout, focus: usize, mouse: Option<(i32, i32)>) -> (i32, i32) {
    mouse.unwrap_or_else(|| {
        layout
            .texts
            .iter()
            .find(|p| p.entry == Some(focus))
            .map_or((original_draw::W / 2, original_draw::H / 2), |p| {
                (p.x + p.w / 2, p.y + p.h / 2)
            })
    })
}

#[allow(clippy::too_many_arguments)]
fn draw(
    mut commands: Commands,
    look: Res<OriginalLook>,
    nav: Res<MenuNav>,
    state: Res<State<AppState>>,
    time: Res<Time>,
    dev: Res<crate::keymap::DevMode>,
    health_bars: Res<crate::units::HealthBars>,
    speed: Res<GameSpeed>,
    mixer: Res<Mixer>,
    window: Option<Single<&Window>>,
    cameras: Query<&Camera, With<OverlayCamera>>,
    mut pictures: Query<(Entity, &OriginalPicture, &mut Node), Without<HitBox>>,
    mut boxes: Query<(Entity, &HitBox, &mut Node), Without<OriginalPicture>>,
    mut images: ResMut<Assets<Image>>,
    mut last: Local<Vec<(usize, i32, i32, i32, i32)>>,
    mut extra: DrawExtra,
) {
    let DrawExtra {
        slider_rects,
        cursor,
        pointer_drawn,
        pause_opened,
        autosave,
        tooltips_off,
        language,
    } = &mut extra;
    pointer_drawn.0 = false;
    let Some(fe) = look.front.as_deref().filter(|_| look.draws(nav.page())) else {
        for (b, _, _) in &boxes {
            commands.entity(b).despawn();
        }
        last.clear();
        slider_rects.0.clear();
        return;
    };
    let Some(screen) = cameras.iter().find_map(Camera::logical_viewport_size) else {
        return;
    };
    let shown = Shown {
        dev: dev.0,
        health_bars: health_bars.0,
        tooltips: !tooltips_off.0,
        autosave: autosave.0,
        language: language.now,
        speed: *speed,
        mixer: *mixer,
    };
    let entries = nav.entries();
    let labels: Vec<String> = entries
        .iter()
        .map(|(t, a)| label((t, *a), &shown))
        .collect();
    let mut layout = original_draw::layout(
        nav.page(),
        &entries,
        &labels,
        nav.highlighted(),
        nav.focus(),
        title(nav.page()),
        nav.note.as_deref(),
        fe,
    );
    if let Some(briefing) = nav.briefing().filter(|_| nav.page() == Page::Levels) {
        original_draw::place_briefing(&mut layout, briefing, fe);
    }
    slider_rects.0.clear();
    for sl in &mut layout.sliders {
        if let Action::Volume(slot) = entries[sl.entry].1 {
            sl.value = mixer.level(slot).percent() as u32 * original_draw::FULL / 100;
            slider_rects.0.push(((sl.x, sl.y), slot));
        }
    }
    let mouse = window
        .as_ref()
        .and_then(|w| w.cursor_position())
        .and_then(|p| to_frame(p, screen));
    let pointer = window
        .as_ref()
        .and_then(|w| w.cursor_position())
        .and_then(|p| to_frame(p, screen))
        .filter(|_| cursor.captured && *state.get() == AppState::Menu);
    pointer_drawn.0 = pointer.is_some();
    let scene = Scene {
        mouse,
        pointer,
        fade: original_draw::fade_in(time.elapsed_secs() - pause_opened.0),
        light: light(&layout, nav.focus(), mouse),
        glow_frame: (time.elapsed_secs() / GLOW_FRAME_SECS) as usize,
        over_game: *state.get() == AppState::Paused,
        language: language.now.number().into(),
    };
    let frame = original_draw::compose(fe, &layout, &scene).rgba(&fe.backdrop.palette);
    let Ok((picture, handle, mut node)) = pictures.single_mut() else {
        return;
    };
    if let Some(mut image) = images.get_mut(&handle.0) {
        image.data = Some(frame);
    }
    let (_, size) = picture_rect(screen);
    node.width = px(size.x);
    node.height = px(size.y);
    let track_h = fe.slider.sprites.first().map_or(19, |t| t.height as i32);
    let rects: Vec<(usize, i32, i32, i32, i32)> = layout
        .texts
        .iter()
        .filter_map(|p| Some((p.entry?, p.x, p.y, p.w, p.h)))
        .chain(
            layout
                .sliders
                .iter()
                .map(|s| (s.entry, s.x, s.y, original_draw::TRACK_W, track_h + 3)),
        )
        .collect();
    if *last == rects {
        return;
    }
    let pct = |v: i32, of: i32| percent(v as f32 * 100.0 / of as f32);
    if same_entries(&last, &rects) && boxes.iter().len() == rects.len() {
        for (_, hit, mut node) in &mut boxes {
            if let Some(&(_, x, y, w, h)) = rects.get(hit.0) {
                node.left = pct(x, original_draw::W);
                node.top = pct(y, original_draw::H);
                node.width = pct(w, original_draw::W);
                node.height = pct(h, original_draw::H);
            }
        }
        *last = rects;
        return;
    }
    for (b, _, _) in &boxes {
        commands.entity(b).despawn();
    }
    for (k, &(i, x, y, w, h)) in rects.iter().enumerate() {
        commands.spawn((
            HitBox(k),
            MenuItem(i),
            crate::ui_button::button(),
            Node {
                position_type: PositionType::Absolute,
                left: pct(x, original_draw::W),
                top: pct(y, original_draw::H),
                width: pct(w, original_draw::W),
                height: pct(h, original_draw::H),
                ..default()
            },
            ChildOf(picture),
        ));
    }
    *last = rects;
}

/// The boxes cover the same entries in the same order, only their sizes moved (a lit entry's font is wider): kept
/// and resized, not spawned again, so the hovered one stays hovered.
fn same_entries(a: &[(usize, i32, i32, i32, i32)], b: &[(usize, i32, i32, i32, i32)]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.0 == b.0)
}

/// What `draw` keeps for the sliders and the pointer.
#[derive(bevy::ecs::system::SystemParam)]
struct DrawExtra<'w> {
    slider_rects: ResMut<'w, SliderRects>,
    cursor: Res<'w, crate::virtual_cursor::VirtualCursor>,
    pointer_drawn: ResMut<'w, crate::virtual_cursor::PointerDrawnByMenu>,
    /// When the pause menu opened (its text fades in from then).
    pause_opened: Res<'w, PauseOpened>,
    autosave: Res<'w, crate::savegame::Autosave>,
    tooltips_off: Res<'w, crate::tooltip::TooltipsOff>,
    language: Res<'w, PlayerLanguage>,
}

/// When the pause menu last opened, seconds of `Time`.
#[derive(Resource, Default)]
struct PauseOpened(f32);

/// `draw` stops running once the menu is left: its last "drawn by the menu" would keep the game's cursor hidden.
fn give_the_pointer_back(mut drawn: ResMut<crate::virtual_cursor::PointerDrawnByMenu>) {
    drawn.0 = false;
}

fn pause_opened(time: Res<Time>, mut opened: ResMut<PauseOpened>) {
    opened.0 = time.elapsed_secs();
}

/// The left button held over a slider's track sets its volume where the pointer is (`original_draw::percent_at`).
fn drag_sliders(
    buttons: Res<ButtonInput<MouseButton>>,
    rects: Res<SliderRects>,
    window: Option<Single<&Window>>,
    cameras: Query<&Camera, With<OverlayCamera>>,
    mut mixer: ResMut<Mixer>,
) {
    if !buttons.pressed(MouseButton::Left) {
        return;
    }
    let Some(screen) = cameras.iter().find_map(Camera::logical_viewport_size) else {
        return;
    };
    let Some((px, py)) = window
        .and_then(|w| w.cursor_position())
        .and_then(|p| to_frame(p, screen))
    else {
        return;
    };
    if let Some(&((x, _), slot)) = rects
        .0
        .iter()
        .find(|((x, y), _)| on_track((*x, *y), (px, py)))
    {
        let level = Level::new(original_draw::percent_at(x, px));
        if mixer.level(slot) != level {
            *mixer.level_mut(slot) = level;
        }
    }
}

/// Whether frame point `p` is on a track at `at`: its width, its height plus the knob's overhang.
fn on_track(at: (i32, i32), p: (i32, i32)) -> bool {
    (at.0..at.0 + original_draw::TRACK_W).contains(&p.0) && (at.1..at.1 + 22).contains(&p.1)
}

impl Metrics for Arc<FrontEnd> {
    fn width(&self, size: original_draw::Size, text: &str) -> i32 {
        self.as_ref().width(size, text)
    }

    fn height(&self, size: original_draw::Size) -> i32 {
        self.as_ref().height(size)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lit_entry_s_wider_box_is_resized_not_spawned_again() {
        let idle = [(0, 240, 139, 160, 33), (1, 280, 169, 80, 33)];
        let lit = [(0, 236, 139, 168, 33), (1, 280, 169, 80, 33)];
        assert!(same_entries(&idle, &lit));
        assert!(!same_entries(&idle, &lit[..1]), "a page with fewer entries");
        assert!(!same_entries(&idle, &[(0, 0, 0, 1, 1), (2, 0, 0, 1, 1)]));
    }

    #[test]
    fn our_menu_shows_again_on_a_page_the_original_look_does_not_draw() {
        assert_eq!(ours_visibility(true, true), Some(Visibility::Hidden));
        assert_eq!(
            ours_visibility(true, false),
            Some(Visibility::Inherited),
            "Save game, then New save...: the name field"
        );
        assert_eq!(ours_visibility(false, false), None);
    }

    #[test]
    fn the_picture_fills_the_height_of_a_wide_screen() {
        let (origin, size) = picture_rect(Vec2::new(1280.0, 720.0));
        assert_eq!(
            (origin, size),
            (Vec2::new(160.0, 0.0), Vec2::new(960.0, 720.0))
        );
        assert_eq!(
            to_frame(Vec2::new(160.0, 0.0), Vec2::new(1280.0, 720.0)),
            Some((0, 0))
        );
        assert_eq!(
            to_frame(Vec2::new(640.0, 360.0), Vec2::new(1280.0, 720.0)),
            Some((320, 240))
        );
        assert_eq!(
            to_frame(Vec2::new(100.0, 360.0), Vec2::new(1280.0, 720.0)),
            None,
            "in the black"
        );
    }

    #[test]
    fn a_track_takes_the_pointer_over_its_width_and_knob_height() {
        assert!(on_track((166, 169), (166, 169)));
        assert!(on_track((166, 169), (473, 190)));
        assert!(!on_track((166, 169), (474, 175)));
        assert!(!on_track((166, 169), (200, 191)));
    }

    #[test]
    fn the_light_is_the_pointer_else_the_focused_entry() {
        let layout = Layout {
            texts: vec![original_draw::Placed {
                text: "x".into(),
                x: 100,
                y: 200,
                w: 40,
                h: 30,
                size: original_draw::Size::Big,
                state: original_draw::State::Idle,
                entry: Some(2),
            }],
            ..Layout::default()
        };
        assert_eq!(light(&layout, 2, None), (120, 215));
        assert_eq!(light(&layout, 2, Some((5, 6))), (5, 6));
    }
}
