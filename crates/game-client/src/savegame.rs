//! Saved games (docs/specs/savegame.md): the simulation's `Snapshot` plus what the player was looking at, one
//! `<name>.opsave` file each in our own saves directory (never the original game's saves, which ours cannot read nor
//! write). F9/F8 quick save and load; the menus save under a typed name and list the saves to load
//! (`menu/`, through `SaveGameTo`/`LoadGameFrom`). `POP3_LOAD=file` starts on a save (the main menu's loading pass, `menu::Start::Saved`);
//! `SAVE_AT=n` quick-saves `n` frames into a game (headless checks).

use crate::camera::CameraRig;
use crate::game_speed::GameSpeed;
use crate::keymap::{Shortcut, Shortcuts};
use crate::menu::AppState;
use crate::texts::{t, t_with};
use crate::world::{LevelList, MapInstall, custom_name};
use bevy::prelude::*;
use game_core::save::{self, SaveError, Snapshot};
use game_core::unit::UnitId;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const APP_DIR: &str = "open-populous";
pub const EXTENSION: &str = "opsave";
const QUICK: &str = "quick";
/// The longest typed save name.
pub const NAME_MAX: usize = 32;
/// The autosave's own slot.
const AUTO: &str = "autosave";
/// Turns between two autosaves (rev/turn.md "Order of work inside a turn" item 23).
const AUTOSAVE_EVERY: u32 = 64;
const MESSAGE_SECS: f32 = 2.5;

pub struct SaveFile {
    pub header: Header,
    pub game: Snapshot,
    pub client: ClientState,
}

/// The save's body: all but the header.
#[derive(Deserialize)]
struct Body {
    game: Snapshot,
    client: ClientState,
}

/// `Body` as written, without copying the map.
#[derive(Serialize)]
struct BodyRef<'a> {
    game: &'a Snapshot,
    client: &'a ClientState,
}

impl SaveFile {
    pub fn encode(&self) -> Vec<u8> {
        let body = BodyRef {
            game: &self.game,
            client: &self.client,
        };
        save::encode(&self.header, &body)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, SaveError> {
        let (header, Body { game, client }) = save::decode(bytes)?;
        Ok(SaveFile {
            header,
            game,
            client,
        })
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Header {
    pub level: String,
    pub level_file: Option<PathBuf>,
    pub tick: u32,
    pub saved_at_secs: u64,
    pub checksum: u64,
    /// The campaign's progress when saved, merged back on load (`levels::Progress::merge`).
    pub progress: crate::levels::Progress,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct ClientState {
    pub view: SavedView,
    pub speed: (bool, u8),
    pub selection: Vec<UnitId>,
    pub tab: usize,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq)]
pub struct SavedView {
    pub focus: (f32, f32),
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub fov: f32,
    pub aerial: bool,
}

impl SavedView {
    /// The ground view, the one kept for the way back when the planet view is open (`aerial`).
    pub fn of(rig: &CameraRig) -> Self {
        let (pitch, distance, yaw) = rig.ground_view();
        SavedView {
            focus: (rig.focus.x, rig.focus.y),
            yaw,
            pitch,
            distance,
            fov: rig.fov,
            aerial: rig.globe.is_some(),
        }
    }

    pub fn apply(self, rig: &mut CameraRig) {
        rig.close_globe(true);
        (rig.focus, rig.yaw, rig.pitch, rig.distance, rig.fov) = (
            Vec2::from(self.focus),
            self.yaw,
            self.pitch,
            self.distance,
            self.fov,
        );
        if self.aerial {
            rig.open_globe(true);
        }
    }
}

/// `override_dir` if given, else `<data>/open-populous/saves`.
pub fn saves_dir_from(override_dir: Option<PathBuf>, data_dir: Option<PathBuf>) -> Option<PathBuf> {
    override_dir.or_else(|| data_dir.map(|d| d.join(APP_DIR).join("saves")))
}

pub fn saves_dir() -> Option<PathBuf> {
    saves_dir_from(
        std::env::var_os("POP3_SAVE_DIR")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from),
        dirs::data_dir(),
    )
}

pub fn file_in(dir: &Path, name: &str) -> PathBuf {
    dir.join(format!("{name}.{EXTENSION}"))
}

pub fn quick_path() -> Option<PathBuf> {
    saves_dir().map(|d| file_in(&d, QUICK))
}

/// What a typed name may hold: it is the file's name.
pub fn allowed_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_')
}

/// A typed name as a file name: trimmed, only `allowed_char`s, at most `NAME_MAX`; None if nothing is left.
pub fn clean_name(typed: &str) -> Option<String> {
    let name: String = typed
        .chars()
        .filter(|&c| allowed_char(c))
        .take(NAME_MAX)
        .collect();
    let name = name.trim();
    (!name.is_empty()).then(|| name.to_string())
}

/// A file in the saves directory: its header if this version can load it, else why not.
#[derive(Clone, Debug, PartialEq)]
pub struct Listed {
    pub name: String,
    pub path: PathBuf,
    pub header: Result<Header, String>,
}

impl Listed {
    pub fn loadable(&self) -> bool {
        self.header.is_ok()
    }

    /// The level and when, for one that can be loaded.
    pub fn level_and_time(&self) -> Option<String> {
        let h = self.header.as_ref().ok()?;
        Some(format!("{}, {}", h.level, utc_time(h.saved_at_secs)))
    }

    /// Its line in the menus: the name, then the level and when, or why it cannot be loaded.
    pub fn line(&self) -> String {
        let name = if self.name == QUICK {
            t("quick-save")
        } else {
            &self.name
        };
        match (&self.header, self.level_and_time()) {
            (Err(why), _) => format!("{name}  ({why})"),
            (_, about) => format!("{name}  -  {}", about.unwrap_or_default()),
        }
    }
}

/// The save's header if this version can load it, else why not.
pub fn header_of(path: &Path) -> Result<Header, String> {
    std::fs::read(path)
        .map_err(|_| t("save-unreadable").to_string())
        .and_then(|b| {
            save::decode_header::<Header>(&b).map_err(|e| match e {
                SaveError::TooOld => t("save-old").to_string(),
                SaveError::Newer => t("save-newer").to_string(),
                SaveError::NotASave => t("save-not").to_string(),
                SaveError::Corrupt(_) => t("save-damaged").to_string(),
            })
        })
}

/// Our saves in `dir` (`*.opsave` only), the loadable ones newest first, then the others by name.
pub fn list(dir: &Path) -> Vec<Listed> {
    let mut saves: Vec<Listed> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == EXTENSION) && p.is_file())
        .map(|path| {
            let name = path
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            let header = header_of(&path);
            Listed { name, path, header }
        })
        .collect();
    saves.sort_by(|a, b| match (&a.header, &b.header) {
        (Ok(x), Ok(y)) => y
            .saved_at_secs
            .cmp(&x.saved_at_secs)
            .then_with(|| a.name.cmp(&b.name)),
        (Ok(_), Err(_)) => std::cmp::Ordering::Less,
        (Err(_), Ok(_)) => std::cmp::Ordering::Greater,
        (Err(_), Err(_)) => a.name.cmp(&b.name),
    });
    saves
}

/// `secs` since 1970 as `YYYY-MM-DD HH:MM` (UTC).
pub fn utc_time(secs: u64) -> String {
    let (days, rest) = ((secs / 86_400) as i64, secs % 86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}",
        rest / 3600,
        rest % 3600 / 60
    )
}

pub fn read(path: &Path) -> Result<SaveFile, String> {
    let bytes = std::fs::read(path).map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            t("no-save").to_string()
        } else {
            t_with("cannot-read-save", [("why", e.to_string().into())])
        }
    })?;
    SaveFile::decode(&bytes).map_err(|e| t_with("cannot-load", [("why", e.to_string().into())]))
}

/// The saved level's place in the level list, if it is one of them: an original level by its path, one of ours by its
/// folder's name and its file's, the game being perhaps installed elsewhere since.
pub fn level_index(levels: &LevelList, saved: Option<&Path>) -> Option<usize> {
    let saved = saved?;
    let known = |f: &Path| Some((custom_name(f)?, f.file_name()?.to_owned()));
    levels.files.iter().enumerate().position(|(i, f)| {
        f == saved
            || levels.custom_at(i).is_some() && in_a_levels_dir(saved) && known(f) == known(saved)
    })
}

/// What a save made before the no-access squares were in it lacks: read from its level's `file`, if it is still there. A
/// save that has them never looks at the file, which may have changed since.
fn complete(map: &mut game_core::map::GameMap, file: Option<&Path>) {
    if map.no_access.is_none()
        && let Some(level) = file.and_then(|f| pop3_format::Level::load(f).ok())
    {
        map.set_no_access(&level.no_access);
    }
}

/// `.../levels/<name>/levlNNNN.dat`, as our levels are kept.
fn in_a_levels_dir(file: &Path) -> bool {
    file.ancestors()
        .nth(2)
        .and_then(Path::file_name)
        .is_some_and(|n| n == "levels")
}

/// Save the game in progress to this file (the menus).
#[derive(Message)]
pub struct SaveGameTo(pub PathBuf);

/// A quick save, as F9 (a message dialog's Save button).
#[derive(Message)]
pub struct QuickSave;

/// Load this save into the game in progress, and play (the pause menu).
#[derive(Message)]
pub struct LoadGameFrom(pub PathBuf);

/// The save the main menu's loading pass reads (`menu::Start::Saved`).
#[derive(Resource, Default)]
pub struct SaveToLoad(pub Option<PathBuf>);

/// That save, read, waiting to be put in play.
#[derive(Resource, Default)]
pub struct PendingSave(pub Option<Box<SaveFile>>);

/// The text field of the save name page.
#[derive(Component)]
pub struct SaveNameField;

/// The options' Autosave: the game in progress saved to its own slot every `AUTOSAVE_EVERY` turns.
#[derive(Resource, Default)]
pub struct Autosave(pub bool);

#[derive(Component)]
struct SaveMessage;

#[derive(Resource, Default)]
struct Message {
    text: String,
    since: Option<f32>,
}

pub struct SaveGamePlugin;

impl Plugin for SaveGamePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Message>()
            .init_resource::<SaveToLoad>()
            .init_resource::<Autosave>()
            .init_resource::<PendingSave>()
            .add_message::<SaveGameTo>()
            .add_message::<QuickSave>()
            .add_message::<LoadGameFrom>()
            .add_systems(Startup, spawn_message)
            .add_systems(
                Update,
                (
                    (save_at_frame, quick_keys, autosave)
                        .chain()
                        .in_set(crate::menu::Gameplay),
                    show_message,
                ),
            )
            .add_systems(
                Update,
                (
                    put_pending_in_play
                        .after(crate::menu::GameBuilt)
                        .before(crate::boot::LoadingSystems),
                    menu_requests.after(crate::menu::MenuSystems),
                ),
            );
    }
}

#[derive(bevy::ecs::system::SystemParam)]
struct Game<'w> {
    install: MapInstall<'w>,
    levels: ResMut<'w, LevelList>,
    rig: ResMut<'w, CameraRig>,
    speed: ResMut<'w, GameSpeed>,
    tab: ResMut<'w, crate::hud::ActiveTab>,
    state: Res<'w, State<AppState>>,
    next: ResMut<'w, NextState<AppState>>,
    message: ResMut<'w, Message>,
    time: Res<'w, Time>,
    progress: ResMut<'w, crate::levels::Progress>,
    book: Res<'w, crate::messages::MessageBook>,
}

impl Game<'_> {
    fn save_file(&self) -> SaveFile {
        let map = &self.install.map.0;
        let level_file = self
            .levels
            .files
            .get(self.levels.index)
            .filter(|_| !map.name.starts_with(game_core::map::SANDBOX_PREFIX))
            .cloned();
        let saved_at_secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        SaveFile {
            header: Header {
                level: crate::levels::game_name(&self.levels, &map.name, |t| {
                    self.book.label(t, "")
                }),
                level_file,
                tick: map.now.to_wire(),
                saved_at_secs,
                checksum: map.checksum(),
                progress: *self.progress,
            },
            game: Snapshot {
                map: map.clone(),
                schedule: self.install.schedule.0.clone(),
            },
            client: ClientState {
                view: SavedView::of(&self.rig),
                speed: (self.speed.paused, self.speed.times),
                selection: self.install.selection.units.clone(),
                tab: self.tab.0,
            },
        }
    }

    fn quick_save(&mut self) {
        let text = match quick_path() {
            None => t("no-place-to-save").to_string(),
            Some(path) => self.save_to(&path).unwrap_or_else(|e| e),
        };
        self.say(text);
    }

    fn save_to(&self, path: &Path) -> Result<String, String> {
        crate::user_settings::write_atomic(path, &self.save_file().encode())
            .map_err(|e| t_with("cannot-save", [("why", e.to_string().into())]))?;
        info!("saved: {}", path.display());
        Ok(t("game-saved").to_string())
    }

    fn load(&mut self, path: &Path) -> Result<(), String> {
        let result = read(path).map(|file| {
            info!(
                "loaded: {} ({}, tick {})",
                path.display(),
                file.header.level,
                file.header.tick
            );
            self.apply(file);
        });
        self.say(
            result
                .as_ref()
                .map_or_else(|e| e.clone(), |()| t("game-loaded").to_string()),
        );
        result
    }

    fn apply(&mut self, file: SaveFile) {
        let Snapshot { mut map, schedule } = file.game.loaded();
        let saved = file.header.level_file.as_deref();
        let index = level_index(&self.levels, saved);
        let level = index.map(|i| self.levels.files[i].as_path()).or(saved);
        complete(&mut map, level);
        self.install.install(map);
        self.install.schedule.0 = schedule;
        self.install.selection.units = file.client.selection;
        // Not in the list: on none of its levels, so that winning it counts for none.
        let none = self.levels.files.len();
        self.levels.bypass_change_detection().index = index.unwrap_or(none);
        let merged = self.progress.merge(file.header.progress);
        if merged != *self.progress {
            *self.progress = merged;
        }
        file.client.view.apply(&mut self.rig);
        (self.speed.paused, self.speed.times) = file.client.speed;
        self.tab.0 = file.client.tab;
        if *self.state.get() == AppState::Ended {
            self.next.set(AppState::Playing);
        }
    }

    fn say(&mut self, text: String) {
        *self.message = Message {
            text,
            since: Some(self.time.elapsed_secs()),
        };
    }
}

/// F9 saves at once; F8 asks first while playing (the game paused under the question), loads at once once the match ended;
/// a quick save this version cannot load is ignored. Neither works in the tutorial (ui-and-editor.md "Tutorial").
fn quick_keys(
    keys: Shortcuts,
    mut asked: MessageReader<QuickSave>,
    mut game: Game,
    mut nav: ResMut<crate::menu::MenuNav>,
    mut cursor: ResMut<crate::virtual_cursor::VirtualCursor>,
) {
    if game.install.map.0.tutorial {
        asked.clear();
        return;
    }
    if keys.just_pressed(Shortcut::QuickSave) || asked.read().count() > 0 {
        game.quick_save();
    } else if keys.just_pressed(Shortcut::QuickLoad) {
        match quick_path().filter(|p| p.is_file()) {
            Some(path) if header_of(&path).is_err() => {}
            Some(path) if *game.state.get() == AppState::Ended => {
                let _ = game.load(&path);
            }
            Some(_) => {
                *nav = crate::menu::MenuNav::at(crate::menu::Page::ConfirmQuickLoad);
                cursor.request = Some(false);
                game.next.set(AppState::Paused);
            }
            None => game.say(t("no-save").to_string()),
        }
    }
}

/// The main menu's loading pass read a save: in play now, under the loading screen.
fn put_pending_in_play(mut pending: ResMut<PendingSave>, mut game: Game) {
    if let Some(file) = pending.0.take() {
        game.apply(*file);
    }
}

/// The pause menu's Save game and Load game. A load resumes play; how either went shows on the menu.
fn menu_requests(
    mut saves: MessageReader<SaveGameTo>,
    mut loads: MessageReader<LoadGameFrom>,
    mut game: Game,
    mut nav: ResMut<crate::menu::MenuNav>,
    mut cursor: ResMut<crate::virtual_cursor::VirtualCursor>,
) {
    for SaveGameTo(path) in saves.read() {
        nav.note = Some(game.save_to(path).unwrap_or_else(|e| e));
    }
    for LoadGameFrom(path) in loads.read() {
        match game.load(path) {
            Ok(()) => {
                *nav = crate::menu::MenuNav::default();
                cursor.request = Some(true);
                game.next.set(AppState::Playing);
            }
            Err(why) => nav.note = Some(why),
        }
    }
}

fn save_at_frame(mut frames: Local<u32>, mut game: Game) {
    let Some(at) = std::env::var("SAVE_AT")
        .ok()
        .and_then(|v| v.parse::<u32>().ok())
    else {
        return;
    };
    *frames += 1;
    if *frames == at {
        game.quick_save();
    }
}

/// Whether an autosave is due: `AUTOSAVE_EVERY` turns since the last one, or since the game (re)started.
fn autosave_due(last: &mut u32, now: u32) -> bool {
    if now < *last || now - *last >= 2 * AUTOSAVE_EVERY {
        *last = now; // another game, or the option just turned on
        return false;
    }
    let due = now - *last >= AUTOSAVE_EVERY;
    if due {
        *last = now;
    }
    due
}

/// The game copied, then encoded and written on a worker thread, so play does not stop for it. Never in the tutorial,
/// which has no saves, nor once the match ended.
fn autosave(
    on: Res<Autosave>,
    game: Game,
    mut last: Local<u32>,
    mut writing: Local<Option<bevy::tasks::Task<()>>>,
) {
    let now = game.install.map.0.now.to_wire();
    let playing = *game.state.get() == AppState::Playing && !game.install.map.0.tutorial;
    if !on.0 || !playing || writing.as_ref().is_some_and(|t| !t.is_finished()) {
        return;
    }
    if !autosave_due(&mut last, now) {
        return;
    }
    let Some(path) = saves_dir().map(|d| file_in(&d, AUTO)) else {
        return;
    };
    let file = game.save_file();
    *writing = Some(bevy::tasks::AsyncComputeTaskPool::get().spawn(async move {
        if let Err(e) = crate::user_settings::write_atomic(&path, &file.encode()) {
            warn!("autosave: {e}");
        }
    }));
}

fn spawn_message(mut commands: Commands) {
    commands
        .spawn((
            crate::hud::RightOfPanel(0.0),
            Node {
                position_type: PositionType::Absolute,
                top: px(72),
                left: px(0),
                right: px(0),
                justify_content: JustifyContent::Center,
                ..default()
            },
        ))
        .with_child((
            SaveMessage,
            Text::new(""),
            TextFont {
                font_size: FontSize::Px(20.0),
                ..default()
            },
            TextShadow::default(),
            Visibility::Hidden,
        ));
}

fn show_message(
    time: Res<Time>,
    message: Res<Message>,
    mut q: Query<(&mut Text, &mut Visibility), With<SaveMessage>>,
) {
    let shown = message
        .since
        .is_some_and(|t| time.elapsed_secs() - t < MESSAGE_SECS);
    for (mut text, mut vis) in &mut q {
        vis.set_if_neq(if shown {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
        if text.0 != message.text {
            text.0.clone_from(&message.text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use game_core::map::GameMap;

    #[test]
    fn an_autosave_comes_every_64_turns_of_a_game() {
        let mut last = 0;
        let due: Vec<u32> = (1..=200).filter(|&t| autosave_due(&mut last, t)).collect();
        assert_eq!(due, [64, 128, 192]);
        assert!(!autosave_due(&mut last, 5), "a new game counts afresh");
        assert!(!autosave_due(&mut last, 68) && autosave_due(&mut last, 69));
        assert!(!autosave_due(&mut last, 5000), "a loaded one too");
        assert!(autosave_due(&mut last, 5064));
    }

    #[test]
    fn saves_go_to_the_override_else_the_data_dir() {
        assert_eq!(
            saves_dir_from(Some("/tmp/s".into()), Some("/home/u/.local/share".into())),
            Some(PathBuf::from("/tmp/s"))
        );
        assert_eq!(
            saves_dir_from(None, Some("/d".into())),
            Some(PathBuf::from("/d/open-populous/saves"))
        );
        assert_eq!(saves_dir_from(None, None), None);
    }

    #[test]
    fn the_saved_level_is_found_again_in_the_list() {
        let levels = LevelList {
            files: [
                "/i/levels/levl2001.dat",
                "/i/levels/levl2002.dat",
                "/game/assets/levels/valley/levl2001.dat",
            ]
            .map(PathBuf::from)
            .to_vec(),
            custom: vec![crate::world::CustomLevel::default()],
            ..LevelList::default()
        };
        let at = |p: &str| level_index(&levels, Some(Path::new(p)));
        assert_eq!(at("/i/levels/levl2002.dat"), Some(1));
        assert_eq!(at("/j/levels/levl2002.dat"), None, "another install's");
        assert_eq!(
            at("/moved/assets/levels/valley/levl2001.dat"),
            Some(2),
            "ours, by its folder"
        );
        assert_eq!(at("/moved/assets/levels/bay/levl2001.dat"), None);
        assert_eq!(
            at("/valley/levl2001.dat"),
            None,
            "not in a levels directory"
        );
        assert_eq!(level_index(&levels, None), None);
    }

    #[test]
    fn a_view_round_trips_through_the_rig() {
        let view = SavedView {
            focus: (12.5, 90.0),
            yaw: 1.2,
            pitch: 0.4,
            distance: 30.0,
            fov: 0.6,
            aerial: false,
        };
        let mut rig = CameraRig::default();
        view.apply(&mut rig);
        assert_eq!(SavedView::of(&rig), view);
    }

    #[test]
    fn a_save_file_round_trips() {
        let map = GameMap::generate(4);
        let file = SaveFile {
            header: Header {
                level: map.name.clone(),
                level_file: None,
                tick: map.now.to_wire(),
                saved_at_secs: 1,
                checksum: map.checksum(),
                progress: crate::levels::Progress::default(),
            },
            game: Snapshot {
                schedule: game_core::schedule::Schedule::single(crate::units::PLAYER, map.now),
                map,
            },
            client: ClientState {
                view: SavedView {
                    focus: (1.0, 2.0),
                    yaw: 0.0,
                    pitch: 0.3,
                    distance: 25.0,
                    fov: 0.6,
                    aerial: true,
                },
                speed: (true, 2),
                selection: Vec::new(),
                tab: 1,
            },
        };
        let back = SaveFile::decode(&file.encode()).unwrap();
        assert_eq!(back.header, file.header);
        assert_eq!(back.client, file.client);
        assert_eq!(back.game.loaded().map.checksum(), file.header.checksum);
    }

    #[test]
    fn a_save_keeps_its_no_access_squares_whatever_becomes_of_the_level_s_file() {
        let dir = std::env::temp_dir().join(format!("pop3-no-access-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("levl3001.dat");
        let mut level = pop3_format::Level::empty();
        level.no_access[128 * 7 + 5] = 1;
        std::fs::write(&path, level.to_bytes()).unwrap();
        let reload = |map: &GameMap, file: Option<&Path>| {
            let ((), mut back): ((), GameMap) = save::decode(&save::encode(&(), map)).unwrap();
            back.after_load();
            complete(&mut back, file);
            use game_core::path::Ground;
            let blocked = |c| back.ground().blocked(c) == Some(game_core::path::Blocker::NoAccess);
            (blocked((3, 4)), blocked((5, 7)))
        };
        let mut layer = vec![0; 128 * 128];
        let mut map = GameMap::generate(2);
        assert_eq!(reload(&map, Some(&path)), (false, false), "saved with none");
        layer[128 * 4 + 3] = 1;
        map.set_no_access(&layer);
        assert_eq!(reload(&map, Some(&path)), (true, false), "the file changed");
        assert_eq!(reload(&map, None), (true, false), "the file gone");
        map.no_access = None;
        assert_eq!(reload(&map, Some(&path)), (false, true), "an older save");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_typed_name_becomes_a_file_name() {
        assert_eq!(clean_name("  My game 2 "), Some("My game 2".into()));
        assert_eq!(clean_name("../../etc/passwd"), Some("etcpasswd".into()));
        assert_eq!(clean_name("é?*"), None);
        assert_eq!(clean_name(&"a".repeat(50)).map(|n| n.len()), Some(NAME_MAX));
        assert_eq!(file_in(Path::new("/s"), "x"), PathBuf::from("/s/x.opsave"));
    }

    #[test]
    fn times_read_as_dates() {
        assert_eq!(utc_time(0), "1970-01-01 00:00");
        assert_eq!(utc_time(1_796_394_811), "2026-12-04 14:33");
        assert_eq!(utc_time(951_782_400), "2000-02-29 00:00");
    }

    #[test]
    fn the_listing_keeps_only_our_saves_newest_first() {
        let dir = std::env::temp_dir().join(format!("pop3-list-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = |secs| {
            let map = GameMap::generate(2);
            SaveFile {
                header: Header {
                    level: "Generated".into(),
                    level_file: None,
                    tick: 0,
                    saved_at_secs: secs,
                    checksum: 0,
                    progress: crate::levels::Progress::default(),
                },
                game: Snapshot {
                    schedule: game_core::schedule::Schedule::single(crate::units::PLAYER, map.now),
                    map,
                },
                client: ClientState {
                    view: SavedView {
                        focus: (0.0, 0.0),
                        yaw: 0.0,
                        pitch: 0.0,
                        distance: 1.0,
                        fov: 0.5,
                        aerial: false,
                    },
                    speed: (false, 1),
                    selection: Vec::new(),
                    tab: 0,
                },
            }
        };
        std::fs::write(file_in(&dir, "old"), file(100).encode()).unwrap();
        std::fs::write(file_in(&dir, "new"), file(200).encode()).unwrap();
        let mut other = file(300).encode();
        other[4..8].copy_from_slice(&(save::SAVE_FORMAT + 1).to_le_bytes());
        std::fs::write(file_in(&dir, "future"), other).unwrap();
        std::fs::write(dir.join("SAVGAM00.DAT"), b"not ours").unwrap();
        std::fs::write(file_in(&dir, "junk"), b"not ours either").unwrap();
        let listed = list(&dir);
        let names: Vec<&str> = listed.iter().map(|l| l.name.as_str()).collect();
        assert_eq!(names, ["new", "old", "future", "junk"]);
        assert!(listed[0].loadable() && !listed[2].loadable());
        assert_eq!(listed[2].line(), "future  (newer version)");
        assert_eq!(listed[3].line(), "junk  (not a save)");
        assert_eq!(listed[0].line(), "new  -  Generated, 1970-01-01 00:03");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_save_of_another_version_has_no_header() {
        let dir = std::env::temp_dir().join(format!("pop3-header-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let header = Header {
            level: "x".into(),
            level_file: None,
            tick: 0,
            saved_at_secs: 0,
            checksum: 0,
            progress: crate::levels::Progress::default(),
        };
        let mut old = save::encode(&header, &());
        let path = file_in(&dir, QUICK);
        std::fs::write(&path, &old).unwrap();
        assert_eq!(header_of(&path), Ok(header));
        old[4..8].copy_from_slice(&23u32.to_le_bytes());
        std::fs::write(&path, old).unwrap();
        assert_eq!(header_of(&path).err().as_deref(), Some("old version"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_missing_save_says_so() {
        assert_eq!(
            read(Path::new("/nonexistent/quick.opsave"))
                .err()
                .as_deref(),
            Some("No saved game")
        );
    }

    #[test]
    fn the_atomic_write_leaves_no_temporary_file() {
        let dir = std::env::temp_dir().join(format!("pop3-save-test-{}", std::process::id()));
        let path = dir.join("quick.opsave");
        crate::user_settings::write_atomic(&path, b"abc").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"abc");
        assert!(!dir.join("quick.opsave.tmp").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Saves kept from each release (docs/specs/savegame.md "Kept saves"), one folder each.
    const KEPT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/saves");
    /// Long enough for fights, fires and buildings under way.
    const KEPT_TICKS: u32 = 700;

    fn kept_game(map: GameMap) -> SaveFile {
        let mut play = game_core::random_play::RandomPlay::new(map, 1);
        for _ in 0..KEPT_TICKS {
            play.step();
        }
        let map = play.map;
        SaveFile {
            header: Header {
                level: map.name.clone(),
                level_file: Some("levels/two-shores/levl3001.dat".into()),
                tick: map.now.to_wire(),
                saved_at_secs: 1_796_394_811,
                checksum: map.checksum(),
                progress: crate::levels::Progress::default(),
            },
            client: ClientState {
                view: SavedView {
                    focus: (43.0, 21.5),
                    yaw: 0.5,
                    pitch: 0.3,
                    distance: 25.0,
                    fov: 0.6,
                    aerial: false,
                },
                speed: (false, 2),
                selection: map.units.iter().take(3).map(|u| u.id).collect(),
                tab: 1,
            },
            game: Snapshot {
                schedule: game_core::schedule::Schedule::single(crate::units::PLAYER, map.now),
                map,
            },
        }
    }

    /// `just keep-saves <release>`: our own maps only, nothing of the original's.
    #[test]
    #[ignore = "writes a release's kept saves"]
    fn keep_saves() {
        let release = std::env::var("KEEP_SAVES").expect("KEEP_SAVES: the release's name");
        assert!(!release.is_empty() && !release.contains(['/', '\\']));
        let dir = Path::new(KEPT).join(release);
        std::fs::create_dir_all(&dir).unwrap();
        let level = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/levels/two-shores/levl3001.dat");
        let maps = game_core::random_play::MAPS
            .map(|(name, make)| (name, make()))
            .into_iter()
            .chain([("two-shores", GameMap::load_custom(&level).unwrap())]);
        for (name, map) in maps {
            std::fs::write(file_in(&dir, name), kept_game(map).encode()).unwrap();
        }
    }

    /// One that fails here would fail the players' saves too: give the new field a default, or add a migration step
    /// (`game_core::save::migrate`). Never write a kept save again to make it pass.
    #[test]
    fn every_kept_save_loads_and_plays_on() {
        let mut played = 0;
        for release in std::fs::read_dir(KEPT).unwrap().flatten() {
            for listed in list(&release.path()) {
                let at = listed.path.display();
                let header = listed
                    .header
                    .as_ref()
                    .unwrap_or_else(|e| panic!("{at}: {e}"));
                let file = read(&listed.path).unwrap_or_else(|e| panic!("{at}: {e}"));
                assert_eq!(&file.header, header, "{at}");
                assert_eq!(file.client.selection.len(), 3, "{at}");
                let mut map = file.game.loaded().map;
                assert_eq!(map.now.to_wire(), header.tick, "{at}");
                for _ in 0..300 {
                    map.tick();
                }
                played += 1;
            }
        }
        assert!(played > 0, "no kept save in {KEPT}");
    }
}
