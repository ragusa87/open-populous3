//! The original's movies (docs/specs/ui-and-editor.md "Movies"), with an install only: New Game plays the intro over the menu,
//! then the level page shows. Drawn 640x352 in the original's 640x480 screen, scaled to the window, black around it;
//! any key or click skips it. The menu music stops while it plays. `MOVIE=intro` plays it over the main menu at
//! start (dev, for shots).

mod decode;

use crate::audio::{MusicTrack, PlayMusic};
use crate::audio_mix::{Channel, Mixer};
use crate::camera::OverlayCamera;
use crate::language::{Language, PlayerLanguage};
use crate::menu::AppState;
use bevy::asset::RenderAssetUsages;
use bevy::audio::Volume;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use decode::{CHANNELS, Decoder, SAMPLE_RATE, Soundtrack};
use std::path::{Path, PathBuf};
use std::sync::mpsc::TryRecvError;

/// How long the picture waits for the sound to be decoded before starting without it, seconds.
const SOUND_WAIT_SECS: f32 = 2.0;

/// The movies the game plays.
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayMovie {
    Intro,
}

/// A movie file and which of its soundtracks plays.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MovieFile {
    pub name: String,
    pub sound: Soundtrack,
}

/// The intro for a language (`langNN.dat`'s number), by the original's table (rev/menus.md "Intro movie"):
/// `p3intro1` and `p3intro2` carry four soundtracks each, the other files one.
pub fn intro_file(language: u32) -> MovieFile {
    let (file, track) = match language {
        2 => ("1", 1),
        1 => ("1", 2),
        6 => ("1", 3),
        8 => ("2", 0),
        7 => ("2", 1),
        5 => ("2", 2),
        4 => ("2", 3),
        3 => ("3", 0),
        9 => ("c", 0),
        11 => ("j", 0),
        _ => ("1", 0),
    };
    let of = if matches!(file, "1" | "2") { 4 } else { 1 };
    MovieFile {
        name: format!("p3intro{file}.tgq"),
        sound: Soundtrack { track, of },
    }
}

/// The original's movie screen, width over height: 640x480 (rev/menus.md "Intro movie", picture placement).
pub const SCREEN_ASPECT: f32 = 4.0 / 3.0;
/// A movie's shape on that screen: each 320x352 frame pixel two screen pixels wide, 640x352 (same section).
pub const DISPLAY_ASPECT: f32 = 20.0 / 11.0;

/// The movie's size in a `window`: the original's 640x480 screen as large as fits, the picture as large as fits in
/// it, black around both.
pub fn movie_size(window: Vec2) -> Vec2 {
    fit(fit(window, SCREEN_ASPECT), DISPLAY_ASPECT)
}

/// The size a picture of shape `aspect` is drawn at in a `window`: as large as fits, its shape kept.
pub fn fit(window: Vec2, aspect: f32) -> Vec2 {
    if aspect <= 0.0 || window.x <= 0.0 || window.y <= 0.0 {
        return Vec2::ZERO;
    }
    let width = window.x.min(window.y * aspect);
    Vec2::new(width, width / aspect)
}

/// How many frames are due `secs` into a movie: the first shows at once.
pub fn frames_due(secs: f32, fps: f32) -> usize {
    (secs.max(0.0) * fps) as usize + 1
}

/// The install's movie folder; None with `--no-original` or no install.
#[derive(Resource, Default)]
struct FmvDir(Option<PathBuf>);

/// The movie playing, if any.
#[derive(Resource, Default)]
pub struct MoviePlaying(Option<Playback>);

struct Playback {
    decoder: Decoder,
    image: Handle<Image>,
    root: Entity,
    picture: Entity,
    sound: Option<Entity>,
    opened: f32,
    started: Option<f32>,
    shown: usize,
}

/// True while no movie plays (the menu's input and drawing wait).
pub fn no_movie(playing: Option<Res<MoviePlaying>>) -> bool {
    playing.is_none_or(|p| p.0.is_none())
}

pub struct MoviePlugin {
    pub fmv_dir: Option<PathBuf>,
}

impl Plugin for MoviePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(FmvDir(self.fmv_dir.clone()))
            .init_resource::<MoviePlaying>()
            .add_message::<PlayMovie>()
            .add_systems(
                Update,
                (movie_from_env.run_if(in_state(AppState::Menu)), run_movie)
                    .chain()
                    .after(crate::menu::MenuSystems),
            );
    }
}

fn movie_from_env(mut done: Local<bool>, mut play: MessageWriter<PlayMovie>) {
    if !std::mem::replace(&mut *done, true) && std::env::var("MOVIE").as_deref() == Ok("intro") {
        play.write(PlayMovie::Intro);
    }
}

fn open(dir: &Path, movie: PlayMovie, language: Language) -> Result<(Decoder, MovieFile), String> {
    let wanted = match movie {
        PlayMovie::Intro => intro_file(language.number().into()),
    };
    let english = intro_file(0);
    let (path, file) = [wanted, english]
        .into_iter()
        .find_map(|f| pop3_format::find_file(dir, &f.name).map(|p| (p, f)))
        .ok_or_else(|| format!("no intro in {}", dir.display()))?;
    Ok((Decoder::open(&path, file.sound)?, file))
}

#[allow(clippy::too_many_arguments)]
fn run_movie(
    mut commands: Commands,
    mut requests: MessageReader<PlayMovie>,
    mut playing: ResMut<MoviePlaying>,
    (dir, language): (Res<FmvDir>, Res<PlayerLanguage>),
    time: Res<Time>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut buttons: ResMut<ButtonInput<MouseButton>>,
    mut images: ResMut<Assets<Image>>,
    sounds: Option<ResMut<Assets<AudioSource>>>,
    mixer: Res<Mixer>,
    cameras: Query<&Camera, With<OverlayCamera>>,
    mut nodes: Query<&mut Node>,
    overlay: Option<Single<Entity, With<OverlayCamera>>>,
    mut music: MessageWriter<PlayMusic>,
) {
    let now = time.elapsed_secs();
    let mut ended = false;
    if let Some(p) = playing.0.as_mut() {
        let skipped =
            keys.get_just_pressed().next().is_some() || buttons.get_just_pressed().next().is_some();
        if p.started.is_none() {
            match p.decoder.sound() {
                Ok(Some(pcm)) => {
                    if let Some(mut sounds) = sounds {
                        let wav = decode::wav(&pcm, SAMPLE_RATE, CHANNELS);
                        let handle = sounds.add(AudioSource { bytes: wav.into() });
                        let volume = Volume::Linear(mixer.gain(Channel::Music));
                        p.sound = Some(
                            commands
                                .spawn((
                                    AudioPlayer(handle),
                                    PlaybackSettings::DESPAWN.with_volume(volume),
                                ))
                                .id(),
                        );
                    }
                    p.started = Some(now);
                }
                Ok(None) | Err(TryRecvError::Disconnected) => p.started = Some(now),
                Err(TryRecvError::Empty) if now - p.opened > SOUND_WAIT_SECS => {
                    p.started = Some(now)
                }
                Err(TryRecvError::Empty) => {}
            }
        }
        if let Some(started) = p.started {
            let due = frames_due(now - started, p.decoder.fps);
            let mut latest = None;
            while p.shown < due {
                match p.decoder.next_frame() {
                    Ok(frame) => {
                        latest = Some(frame);
                        p.shown += 1;
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        ended = true;
                        break;
                    }
                }
            }
            if let (Some(frame), Some(mut image)) = (latest, images.get_mut(&p.image)) {
                image.data = Some(frame);
            }
        }
        let screen = cameras.iter().find_map(Camera::logical_viewport_size);
        if let (Some(screen), Ok(mut node)) = (screen, nodes.get_mut(p.picture)) {
            let size = movie_size(screen);
            node.width = px(size.x);
            node.height = px(size.y);
        }
        if skipped || ended {
            commands.entity(p.root).despawn();
            if let Some(sound) = p.sound {
                commands.entity(sound).try_despawn();
            }
            playing.0 = None;
            keys.reset_all();
            buttons.reset_all();
            music.write(PlayMusic(Some(MusicTrack::Menu)));
        }
    }
    for &movie in requests.read() {
        if playing.0.is_some() {
            continue;
        }
        let Some(dir) = dir.0.as_deref() else {
            continue;
        };
        let decoder = match open(dir, movie, language.now) {
            Ok((decoder, _)) => decoder,
            Err(why) => {
                warn!("movie {movie:?}: {why}");
                continue;
            }
        };
        let image = images.add(Image::new_fill(
            Extent3d {
                width: decoder.size.x,
                height: decoder.size.y,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            &[0, 0, 0, 255],
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::default(),
        ));
        let mut root = commands.spawn((
            Node {
                position_type: PositionType::Absolute,
                width: percent(100),
                height: percent(100),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(Color::BLACK),
            GlobalZIndex(i32::MAX - 3),
        ));
        if let Some(overlay) = overlay.as_deref() {
            root.insert(UiTargetCamera(*overlay));
        }
        let root = root.id();
        let picture = commands
            .spawn((
                Node::default(),
                ImageNode::new(image.clone()).with_mode(NodeImageMode::Stretch),
                ChildOf(root),
            ))
            .id();
        music.write(PlayMusic(None));
        playing.0 = Some(Playback {
            decoder,
            image,
            root,
            picture,
            sound: None,
            opened: now,
            started: None,
            shown: 0,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn intro_by_language_from_the_original_table() {
        let intro = |language| {
            let f = intro_file(language);
            (f.name, f.sound.track, f.sound.of)
        };
        assert_eq!(intro(0), ("p3intro1.tgq".into(), 0, 4));
        assert_eq!(intro(1), ("p3intro1.tgq".into(), 2, 4), "French");
        assert_eq!(intro(4), ("p3intro2.tgq".into(), 3, 4), "Spanish");
        assert_eq!(intro(3), ("p3intro3.tgq".into(), 0, 1));
        assert_eq!(intro(11), ("p3introj.tgq".into(), 0, 1));
        assert_eq!(intro(10), intro(0));
        assert_eq!(intro(42), intro(0));
    }

    #[test]
    fn fit_keeps_the_shape_with_black_around() {
        assert_eq!(
            fit(Vec2::new(1280.0, 720.0), 4.0 / 3.0),
            Vec2::new(960.0, 720.0)
        );
        assert_eq!(
            fit(Vec2::new(800.0, 1000.0), 4.0 / 3.0),
            Vec2::new(800.0, 600.0)
        );
        assert_eq!(fit(Vec2::new(1280.0, 720.0), 0.0), Vec2::ZERO);
        assert_eq!(fit(Vec2::ZERO, 4.0 / 3.0), Vec2::ZERO);
    }

    #[test]
    fn the_movie_is_640x352_in_a_640x480_screen_scaled_up() {
        assert_eq!(movie_size(Vec2::new(640.0, 480.0)), Vec2::new(640.0, 352.0));
        assert_eq!(
            movie_size(Vec2::new(1280.0, 720.0)),
            Vec2::new(960.0, 528.0)
        );
    }

    #[test]
    fn first_frame_due_at_once_then_by_rate() {
        assert_eq!(frames_due(0.0, 25.0), 1);
        assert_eq!(frames_due(0.039, 25.0), 1);
        assert_eq!(frames_due(0.04, 25.0), 2);
        assert_eq!(frames_due(-1.0, 25.0), 1);
    }
}
