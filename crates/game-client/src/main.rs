//! Populous-like sandbox. Usage:
//! `game-client [--no-original] [--open-graphics] [--skip-notice] [--mute[=on|off]] [--debug-audio] [--control[=ip:port]] [levlXXXX.dat | levels_dir | custom level]`.
//! A custom level is one of `assets/levels`, by its folder's name or its file: the only ones `--no-original` plays.
//! `--no-original` (or `POP3_NO_ORIGINAL=1`) never reads the original game files; the main menu then opens on a notice to
//! own the game, not with `--skip-notice` nor headless.
//! `--open-graphics` plays the original levels, texts and sounds with our own graphics (nothing without an install).
//! `--mute` (`=on`) does not open the audio device for this run (not saved, unlike the Audio page's "Mute all");
//! `--debug-audio` logs every sound and music request: channel, position, clip, or why it was skipped.
//! `--control` (dev mode only) listens for a pilot script on a local TCP address, `127.0.0.1:7777` by default
//! (`control.rs`, `tools/pilot.py`).

mod angel_kit;
mod angel_meteor;
mod angel_of_death;
mod armageddon;
mod audio;
mod audio_ambience;
mod audio_cues;
mod audio_drums;
mod audio_ids;
mod audio_load;
mod audio_mix;
mod audio_moments;
mod audio_ours;
mod audio_source;
mod audio_space;
mod audio_world;
mod blast_fireball;
mod blast_impact;
mod blueprint;
mod boot;
mod building_sink;
mod buildings;
mod burning_buildings;
mod burning_trees;
mod camera;
mod camera_debug;
mod campfire;
mod cell_debug;
mod chimney;
mod construction;
mod control;
mod convert_flash;
mod convert_ring;
mod credits_roll;
mod cursor_debug;
mod debug_overlay;
mod dev;
mod discovery;
mod discovery_building;
mod discovery_sparkles;
mod doorway;
mod edge_push;
mod editor;
mod editor_save;
mod effects;
mod encyclopaedia;
mod explosion;
mod fire_flame;
mod fireball_shot;
mod firebolts;
mod firebrands;
mod flame;
mod flyby;
mod fog;
mod fonts;
mod footprints;
mod game_end;
mod game_frame;
mod game_speed;
mod generated_buildings;
mod ground_dust;
mod ground_fire;
mod ground_material;
mod ground_shake;
mod ground_smoke;
mod grounded;
mod hover;
mod hover_brackets;
mod hover_cursor;
mod hud;
mod input_lock;
mod keymap;
mod language;
mod lava;
#[cfg(test)]
mod level_check;
mod level_texts;
mod levelling_ring;
mod levels;
mod lightning;
mod menu;
mod messages;
mod movie;
mod nature;
mod object_light;
mod object_scale;
mod open_url;
mod original_models;
mod planet_view;
mod plant_kit;
mod plants;
mod prayer_bar;
mod procedural_theme;
mod progress_bar;
mod range_ring;
mod savegame;
mod script_timer;
mod script_ui;
mod sim_time;
mod site_shot;
mod sites;
mod sky;
mod smoke;
mod solids;
mod sparkles;
mod splash;
mod status_screen;
mod stored;
mod swamp;
mod swarm;
mod terrain_mesh;
mod terrain_texture;
mod texts;
mod tooltip;
mod totem_kit;
mod totems;
mod tutorial_skip;
mod ui_button;
mod units;
mod user_settings;
mod vault;
mod vault_icon;
mod vehicle_kit;
mod vehicles;
mod video;
mod views;
mod virtual_cursor;
mod volcano_fireball;
mod volcano_rocks;
mod whirlwind;
mod wood;
mod world;

use bevy::prelude::*;
use bevy::window::{MonitorSelection, WindowMode};

fn main() {
    let opts = Options::parse(
        std::env::args().skip(1),
        std::env::var("POP3_NO_ORIGINAL").is_ok_and(|v| v == "1"),
    );
    for flag in &opts.unknown {
        eprintln!("unknown option {flag}, ignored");
    }
    let fullscreen = std::env::var("FULLSCREEN").is_ok_and(|v| v == "1");
    let mut app = App::new();
    if dev::headless() {
        app.add_plugins(dev::headless_plugins());
    } else {
        let plugins = DefaultPlugins.set(dev::asset_plugin()).set(WindowPlugin {
            primary_window: Some(Window {
                title: "POP: Priestess Of Plenty".into(),
                resolution: (1280, 720).into(),
                mode: if fullscreen {
                    WindowMode::BorderlessFullscreen(MonitorSelection::Current)
                } else {
                    WindowMode::Windowed
                },
                ..default()
            }),
            primary_cursor_options: Some(bevy::window::CursorOptions {
                grab_mode: bevy::window::CursorGrabMode::Locked,
                visible: false,
                ..default()
            }),
            ..default()
        });
        if opts.mute {
            app.add_plugins(plugins.disable::<bevy::audio::AudioPlugin>());
        } else {
            app.add_plugins(plugins);
        }
    }
    app.add_plugins((fonts::FontsPlugin, script_timer::ScriptTimerPlugin))
        .add_plugins(control::ControlPlugin {
            original: opts.use_original,
            addr: opts.control.clone(),
        })
        .add_plugins((
            ui_button::UiButtonPlugin,
            savegame::SaveGamePlugin,
            user_settings::UserSettingsPlugin,
            audio_cues::AudioCuesPlugin,
            audio_world::AudioWorldPlugin,
            audio_moments::AudioMomentsPlugin,
            audio_ambience::AudioAmbiencePlugin,
            credits_roll::CreditsRollPlugin,
            movie::MoviePlugin {
                fmv_dir: opts
                    .use_original
                    .then(pop3_format::install::find_install)
                    .flatten()
                    .map(|i| pop3_format::install::subdir(&i, "Fmv")),
            },
            audio::SoundPlugin {
                debug: opts.debug_audio,
                our_dir: dev::sounds_dir(),
                device_muted: opts.mute,
                original_dir: opts
                    .use_original
                    .then(pop3_format::install::find_install)
                    .flatten()
                    .map(|i| pop3_format::install::subdir(&i, "Sound")),
            },
        ))
        .add_plugins((
            (
                (
                    world::WorldPlugin {
                        level_arg: opts.level_arg.clone(),
                        use_original: opts.use_original,
                        open_graphics: opts.open_graphics,
                    },
                    ground_material::GroundMaterialPlugin,
                    language::LanguagePlugin {
                        flag: opts.language,
                    },
                ),
                camera::CameraPlugin,
                virtual_cursor::VirtualCursorPlugin,
                grounded::GroundedPlugin,
                sites::SitesPlugin,
                (
                    sky::SkyPlugin,
                    fog::FogPlugin,
                    planet_view::PlanetViewPlugin,
                ),
                nature::NaturePlugin,
                buildings::BuildingsPlugin,
                campfire::CampfirePlugin,
                flame::FlamePlugin,
                vault::VaultPlugin,
                totems::TotemsPlugin,
                tooltip::TooltipPlugin,
                effects::EffectsPlugin,
                blueprint::BlueprintPlugin,
            ),
            units::UnitsPlugin,
            (wood::WoodPlugin, plants::PlantsPlugin),
            (hover::HoverPlugin, hover_cursor::HoverCursorPlugin),
            editor::EditorPlugin,
            hud::HudPlugin,
            (
                menu::MenuPlugin {
                    notice: opts.shows_notice(dev::headless()),
                },
                boot::BootPlugin,
                game_end::GameEndPlugin,
                levels::CampaignPlugin,
            ),
            keymap::KeymapPlugin,
            (
                game_speed::GameSpeedPlugin,
                status_screen::StatusScreenPlugin,
            ),
            dev::DevPlugin,
            cursor_debug::CursorDebugPlugin,
            (
                camera_debug::CameraDebugPlugin,
                cell_debug::CellDebugPlugin,
                debug_overlay::DebugOverlayPlugin,
                fire_flame::FireFlamePlugin,
                burning_buildings::BurningBuildingsPlugin,
            ),
            (
                object_scale::ObjectScalePlugin,
                object_light::ObjectLightPlugin,
                angel_of_death::AngelOfDeathPlugin,
                angel_meteor::AngelMeteorPlugin,
            ),
            (
                chimney::ChimneyPlugin,
                fireball_shot::FireballShotPlugin,
                blast_fireball::BlastFireballPlugin,
                volcano_fireball::VolcanoFireballPlugin,
                blast_impact::BlastImpactPlugin,
                splash::SplashPlugin,
                ground_dust::GroundDustPlugin,
                flyby::FlybyPlugin,
                site_shot::SiteShotPlugin,
                (messages::MessagesPlugin, encyclopaedia::EncyclopaediaPlugin),
                stored::StoredPlugin,
                script_ui::ScriptUiPlugin,
                tutorial_skip::TutorialSkipPlugin,
            ),
            (
                range_ring::RangeRingPlugin,
                (
                    sparkles::SparklesPlugin,
                    convert_ring::ConvertRingPlugin,
                    convert_flash::ConvertFlashPlugin,
                    levelling_ring::LevellingRingPlugin,
                    vault_icon::VaultIconPlugin,
                    prayer_bar::PrayerBarPlugin,
                    discovery::DiscoveryPlugin,
                    discovery_building::DiscoveryBuildingPlugin,
                    discovery_sparkles::DiscoverySparklesPlugin,
                ),
                lightning::LightningPlugin,
                (smoke::SmokePlugin, ground_smoke::GroundSmokePlugin),
                ground_fire::GroundFirePlugin,
                burning_trees::BurningTreesPlugin,
                (firebolts::FireboltsPlugin, firebrands::FirebrandsPlugin),
                (explosion::ExplosionPlugin, footprints::FootprintsPlugin),
                vehicles::VehiclesPlugin,
                progress_bar::ProgressBarPlugin,
                armageddon::ArmageddonPlugin,
                swamp::SwampPlugin,
                swarm::SwarmPlugin,
                volcano_rocks::VolcanoRocksPlugin,
                (lava::LavaPlugin, whirlwind::WhirlwindPlugin),
            ),
        ))
        .add_systems(Update, toggle_fullscreen)
        .run();
}

fn toggle_fullscreen(keys: Res<ButtonInput<KeyCode>>, mut windows: Query<&mut Window>) {
    if !keys.just_pressed(KeyCode::F11) {
        return;
    }
    for mut w in &mut windows {
        w.mode = match w.mode {
            WindowMode::Windowed => WindowMode::BorderlessFullscreen(MonitorSelection::Current),
            _ => WindowMode::Windowed,
        };
    }
}

#[derive(Debug, PartialEq, Default)]
struct Options {
    level_arg: Option<String>,
    use_original: bool,
    /// `--open-graphics`: our own art on the original's levels.
    open_graphics: bool,
    /// `--skip-notice`: the main menu without its notice (tests, piloted runs).
    skip_notice: bool,
    /// `--mute[=on]`: no audio device this run.
    mute: bool,
    debug_audio: bool,
    /// `--control[=ip:port]`: the pilot listener's address, the default one for a bare `--control`.
    control: Option<String>,
    /// `--language=<code>`: this run's language, over the setting.
    language: Option<language::Language>,
    unknown: Vec<String>,
}

impl Options {
    fn parse(args: impl IntoIterator<Item = String>, env_no_original: bool) -> Self {
        let (flags, rest): (Vec<String>, Vec<String>) =
            args.into_iter().partition(|a| a.starts_with("--"));
        let mut o = Options {
            level_arg: rest.into_iter().next(),
            use_original: !env_no_original,
            ..Options::default()
        };
        for flag in flags {
            match flag.as_str() {
                "--no-original" => o.use_original = false,
                "--open-graphics" => o.open_graphics = true,
                "--skip-notice" => o.skip_notice = true,
                "--mute" | "--mute=on" => o.mute = true,
                "--mute=off" => o.mute = false,
                "--debug-audio" => o.debug_audio = true,
                "--control" => o.control = Some(control::DEFAULT_ADDR.to_string()),
                f if f.starts_with("--control=") => {
                    o.control = Some(f["--control=".len()..].to_string())
                }
                f if f.starts_with("--language=") => {
                    match language::from_flag(&f["--language=".len()..]) {
                        Ok(l) => o.language = Some(l),
                        Err(why) => o.unknown.push(why),
                    }
                }
                _ => o.unknown.push(flag),
            }
        }
        o
    }

    fn shows_notice(&self, headless: bool) -> bool {
        !self.use_original && !self.skip_notice && !headless
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn parses_flag_anywhere() {
        let o = Options::parse(args(&["x.dat", "--no-original"]), false);
        assert_eq!(
            o,
            Options {
                level_arg: Some("x.dat".into()),
                use_original: false,
                ..Options::default()
            }
        );
        assert!(Options::parse(args(&[]), false).use_original);
        assert!(
            !Options::parse(args(&[]), true).use_original,
            "env var disables too"
        );
    }

    #[test]
    fn a_language_for_this_run_or_why_not() {
        let o = Options::parse(args(&["--language=fr", "x.dat"]), false);
        assert_eq!(o.language, Some(language::Language::French));
        let o = Options::parse(args(&["--language=xx"]), false);
        assert_eq!((o.language, o.unknown.len()), (None, 1));
    }

    #[test]
    fn open_graphics_still_reads_the_original_files() {
        let o = Options::parse(args(&["--open-graphics", "x.dat"]), false);
        assert!(o.open_graphics && o.use_original && o.unknown.is_empty());
        assert_eq!(o.level_arg.as_deref(), Some("x.dat"));
        assert!(!o.shows_notice(false), "the player's install is read");
        let none = Options::parse(args(&["--open-graphics", "--no-original"]), false);
        assert!(!none.use_original, "--no-original wins");
    }

    #[test]
    fn the_notice_shows_without_the_original_unless_skipped_or_headless() {
        let shows = |a: &[&str], env, headless| Options::parse(args(a), env).shows_notice(headless);
        assert!(shows(&["--no-original"], false, false));
        assert!(shows(&[], true, false), "the env var too");
        assert!(!shows(&[], false, false), "reading the player's install");
        assert!(!shows(&["--no-original", "--skip-notice"], false, false));
        assert!(!shows(&["--no-original"], false, true), "captures");
    }

    #[test]
    fn audio_flags() {
        assert!(
            !Options::parse(args(&[]), false).mute,
            "the device opens by default"
        );
        assert!(Options::parse(args(&["--mute"]), false).mute);
        assert!(Options::parse(args(&["--mute=on"]), false).mute);
        assert!(
            !Options::parse(args(&["--mute", "--mute=off"]), false).mute,
            "the last one wins"
        );
        let o = Options::parse(args(&["--debug-audio", "--mute=maybe", "l.dat"]), false);
        assert!(o.debug_audio && !o.mute);
        assert_eq!(
            (o.unknown, o.level_arg),
            (vec!["--mute=maybe".to_string()], Some("l.dat".into()))
        );
    }

    #[test]
    fn control_flag() {
        assert_eq!(
            Options::parse(args(&[]), false).control,
            None,
            "off by default"
        );
        assert_eq!(
            Options::parse(args(&["--control"]), false)
                .control
                .as_deref(),
            Some(control::DEFAULT_ADDR)
        );
        assert_eq!(
            Options::parse(args(&["--control=127.0.0.1:9000"]), false)
                .control
                .as_deref(),
            Some("127.0.0.1:9000")
        );
    }
}
