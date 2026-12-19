//! `--control[=ip:port]` (dev mode only, off otherwise): a TCP listener on the local machine that pilots the windowed
//! game with the same input messages the window system sends, one command per line, run in order:
//! `motion dx dy` (raw mouse motion, as with a locked pointer), `pointer x y` (the system pointer moved there, logical
//! pixels), `down|up|click <button|key>` (`left`, `right`, `middle` or a key name, e.g. `Enter`, `Escape`, `KeyS`),
//! `wait n` (frames), `shot file.png`, `state` (one line back), `bye` (closes the connection once reached).
//! Each goes out both as its own message and as a `WindowEvent` (picking reads those), as the window system's do.
//! Nothing else is reachable: what it does, a player could do. `tools/pilot.py` sends a script.
//! `shot` only works with `--no-original`: a capture of a run reading the original files is refused (AGENTS.md).
//! The address is an IP and a port (`127.0.0.1:7777` by default), not a file path: TCP works the same on every
//! platform. Only a loopback address is accepted, so nothing outside the machine can connect; any local process can.

use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input::mouse::{MouseButtonInput, MouseMotion};
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use bevy::window::{CursorMoved, PrimaryWindow, WindowEvent};
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Input {
    Button(MouseButton),
    Key(KeyCode),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    Motion(Vec2),
    Pointer(Vec2),
    Press(Input, bool),
    Click(Input),
    Wait(u32),
    Shot(String),
    State,
    Bye,
}

pub fn parse(line: &str) -> Result<Cmd, String> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let num = |i: usize| -> Result<f32, String> {
        words
            .get(i)
            .and_then(|w| w.parse().ok())
            .ok_or_else(|| format!("number expected in {line:?}"))
    };
    let input = || {
        words
            .get(1)
            .copied()
            .and_then(input)
            .ok_or(format!("button or key expected in {line:?}"))
    };
    Ok(match words.first().copied() {
        Some("motion") => Cmd::Motion(Vec2::new(num(1)?, num(2)?)),
        Some("pointer") => Cmd::Pointer(Vec2::new(num(1)?, num(2)?)),
        Some("down") => Cmd::Press(input()?, true),
        Some("up") => Cmd::Press(input()?, false),
        Some("click") => Cmd::Click(input()?),
        Some("wait") => Cmd::Wait(num(1)? as u32),
        Some("shot") => Cmd::Shot(words.get(1).ok_or("file expected")?.to_string()),
        Some("state") => Cmd::State,
        Some("bye") => Cmd::Bye,
        _ => return Err(format!("unknown command {line:?}")),
    })
}

fn input(name: &str) -> Option<Input> {
    Some(match name {
        "left" => Input::Button(MouseButton::Left),
        "right" => Input::Button(MouseButton::Right),
        "middle" => Input::Button(MouseButton::Middle),
        _ => Input::Key(key_code(name)?),
    })
}

fn key_code(name: &str) -> Option<KeyCode> {
    use KeyCode::*;
    let letters = [
        KeyA, KeyB, KeyC, KeyD, KeyE, KeyF, KeyG, KeyH, KeyI, KeyJ, KeyK, KeyL, KeyM, KeyN, KeyO,
        KeyP, KeyQ, KeyR, KeyS, KeyT, KeyU, KeyV, KeyW, KeyX, KeyY, KeyZ,
    ];
    let digits = [
        Digit0, Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9,
    ];
    let fkeys = [F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12];
    if let Some(c) = name.strip_prefix("Key").filter(|c| c.len() == 1) {
        let c = c.chars().next()?;
        return c
            .is_ascii_uppercase()
            .then(|| letters[(c as u8 - b'A') as usize]);
    }
    if let Some(d) = name
        .strip_prefix("Digit")
        .and_then(|d| d.parse::<usize>().ok())
    {
        return digits.get(d).copied();
    }
    if let Some(f) = name.strip_prefix('F').and_then(|f| f.parse::<usize>().ok()) {
        return fkeys.get(f.checked_sub(1)?).copied();
    }
    Some(match name {
        "Enter" => Enter,
        "Escape" => Escape,
        "Space" => Space,
        "Tab" => Tab,
        "Backspace" => Backspace,
        "ShiftLeft" => ShiftLeft,
        "ControlLeft" => ControlLeft,
        "AltLeft" => AltLeft,
        "ArrowUp" => ArrowUp,
        "ArrowDown" => ArrowDown,
        "ArrowLeft" => ArrowLeft,
        "ArrowRight" => ArrowRight,
        _ => return None,
    })
}

/// The logical key and text a key gives on a plain layout.
fn logical(code: KeyCode) -> (Key, Option<String>) {
    let name = format!("{code:?}");
    let ch = name
        .strip_prefix("Key")
        .map(|c| c.to_lowercase())
        .or_else(|| name.strip_prefix("Digit").map(str::to_string));
    match (code, ch) {
        (KeyCode::Enter, _) => (Key::Enter, None),
        (KeyCode::Escape, _) => (Key::Escape, None),
        (KeyCode::Space, _) => (Key::Space, Some(" ".into())),
        (KeyCode::Tab, _) => (Key::Tab, None),
        (KeyCode::Backspace, _) => (Key::Backspace, None),
        (KeyCode::ArrowUp, _) => (Key::ArrowUp, None),
        (KeyCode::ArrowDown, _) => (Key::ArrowDown, None),
        (KeyCode::ArrowLeft, _) => (Key::ArrowLeft, None),
        (KeyCode::ArrowRight, _) => (Key::ArrowRight, None),
        (_, Some(c)) => (Key::Character(c.as_str().into()), Some(c)),
        _ => (
            Key::Unidentified(bevy::input::keyboard::NativeKey::Unidentified),
            None,
        ),
    }
}

/// Commands waiting, with frames left to wait before the next one.
#[derive(Default, Debug, PartialEq)]
pub struct Queue {
    pending: VecDeque<Cmd>,
    wait: u32,
    release: Option<Input>,
}

impl Queue {
    pub fn push(&mut self, cmd: Cmd) {
        self.pending.push_back(cmd);
    }

    /// This frame's commands: up to the next wait (a click's release goes out a frame after its press).
    pub fn frame(&mut self) -> Vec<Cmd> {
        if self.wait > 0 {
            self.wait -= 1;
            return vec![];
        }
        let mut out: Vec<Cmd> = self
            .release
            .take()
            .map(|i| Cmd::Press(i, false))
            .into_iter()
            .collect();
        while let Some(cmd) = self.pending.pop_front() {
            match cmd {
                Cmd::Wait(n) => {
                    self.wait = n.saturating_sub(1);
                    break;
                }
                Cmd::Click(i) => {
                    out.push(Cmd::Press(i, true));
                    self.release = Some(i);
                    break;
                }
                c => out.push(c),
            }
        }
        out
    }
}

#[derive(Resource)]
struct Control {
    /// The run reads the original files: no screenshots then.
    original: bool,
    listener: TcpListener,
    client: Option<(BufReader<TcpStream>, TcpStream)>,
    queue: Queue,
}

pub struct ControlPlugin {
    /// The run reads the original files (no `--no-original`).
    pub original: bool,
    /// `--control[=ip:port]`: the value given, `None` without the flag (no listener).
    pub addr: Option<String>,
}

/// Where `--control` listens when given without a value.
pub const DEFAULT_ADDR: &str = "127.0.0.1:7777";

/// `--control`'s value as an address: an IP and a port, loopback only.
pub fn control_addr(arg: &str) -> Result<SocketAddr, String> {
    let addr: SocketAddr = arg
        .parse()
        .map_err(|_| format!("--control={arg}: an ip:port expected, e.g. {DEFAULT_ADDR}"))?;
    if addr.ip().is_loopback() {
        Ok(addr)
    } else {
        Err(format!(
            "--control={arg}: only a loopback address (127.0.0.1, [::1])"
        ))
    }
}

/// What `shot` does: saves to that file, or refuses while the original files are read.
pub fn shot_allowed(original: bool) -> Result<(), &'static str> {
    if original {
        Err("shot refused: the game reads the original files, run it with --no-original")
    } else {
        Ok(())
    }
}

impl Plugin for ControlPlugin {
    fn build(&self, app: &mut App) {
        let dev = crate::keymap::DevMode::from_env(std::env::var("POP3_DEV").ok().as_deref()).0;
        let Some(arg) = self.addr.as_deref() else {
            return;
        };
        if !dev || crate::dev::headless() {
            warn!("control: --control ignored, it needs dev mode (POP3_DEV) and a window");
            return;
        }
        let addr = match control_addr(arg) {
            Ok(addr) => addr,
            Err(e) => {
                error!("control: {e}");
                return;
            }
        };
        let listener = TcpListener::bind(addr).expect("--control: cannot listen on that address");
        listener
            .set_nonblocking(true)
            .expect("--control: non-blocking listener");
        info!("control: listening on {addr}");
        app.insert_resource(Control {
            original: self.original,
            listener,
            client: None,
            queue: Queue::default(),
        })
        .add_systems(First, run);
    }
}

fn reply(stream: &mut TcpStream, line: &str) {
    let _ = writeln!(stream, "{line}");
}

#[allow(clippy::too_many_arguments)]
fn run(
    mut commands: Commands,
    mut control: ResMut<Control>,
    mut window: Query<(Entity, &mut Window), With<PrimaryWindow>>,
    mut motion: MessageWriter<MouseMotion>,
    mut moved: MessageWriter<CursorMoved>,
    mut buttons: MessageWriter<MouseButtonInput>,
    mut keys: MessageWriter<KeyboardInput>,
    mut events: MessageWriter<WindowEvent>,
    probe: StateProbe,
) {
    let control = &mut *control;
    if let Ok((stream, _)) = control.listener.accept() {
        let _ = stream.set_nonblocking(true);
        let _ = stream.set_nodelay(true);
        if let Ok(writer) = stream.try_clone() {
            control.client = Some((BufReader::new(stream), writer));
        }
    }
    let Some((reader, writer)) = control.client.as_mut() else {
        return;
    };
    let mut line = String::new();
    loop {
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) => break,
            Ok(_) => match parse(line.trim()) {
                Ok(cmd) => control.queue.push(cmd),
                Err(e) => reply(writer, &format!("error {e}")),
            },
            Err(_) => break,
        }
    }
    let Ok((entity, mut window)) = window.single_mut() else {
        return;
    };
    let mut close = false;
    for cmd in control.queue.frame() {
        match cmd {
            Cmd::Motion(delta) => {
                motion.write(MouseMotion { delta });
                events.write(WindowEvent::MouseMotion(MouseMotion { delta }));
            }
            Cmd::Pointer(p) => {
                let delta = window.cursor_position().map(|b| p - b);
                window.set_cursor_position(Some(p));
                let m = CursorMoved {
                    window: entity,
                    position: p,
                    delta,
                };
                moved.write(m.clone());
                events.write(WindowEvent::CursorMoved(m));
            }
            Cmd::Press(input, down) => {
                let state = if down {
                    ButtonState::Pressed
                } else {
                    ButtonState::Released
                };
                match input {
                    Input::Button(button) => {
                        let m = MouseButtonInput {
                            button,
                            state,
                            window: entity,
                        };
                        buttons.write(m);
                        events.write(WindowEvent::MouseButtonInput(m));
                    }
                    Input::Key(key_code) => {
                        let (logical_key, text) = logical(key_code);
                        let m = KeyboardInput {
                            key_code,
                            logical_key,
                            state,
                            text: text.filter(|_| down).map(|t| t.as_str().into()),
                            repeat: false,
                            window: entity,
                        };
                        keys.write(m.clone());
                        events.write(WindowEvent::KeyboardInput(m));
                    }
                }
            }
            Cmd::Shot(path) => match shot_allowed(control.original) {
                Ok(()) => {
                    let done = path.clone();
                    commands
                        .spawn(Screenshot::primary_window())
                        .observe(save_to_disk(path));
                    reply(writer, &format!("shot {done}"));
                }
                Err(e) => reply(writer, &format!("error {e}")),
            },
            Cmd::State => reply(writer, &probe.line(&window)),
            Cmd::Bye => close = true,
            Cmd::Wait(_) | Cmd::Click(_) => {}
        }
    }
    if close {
        reply(writer, "bye");
        control.client = None;
    }
}

#[derive(bevy::ecs::system::SystemParam)]
struct StateProbe<'w> {
    app: Res<'w, State<crate::menu::AppState>>,
    cursor: Res<'w, crate::virtual_cursor::VirtualCursor>,
    lock: Res<'w, crate::virtual_cursor::LockCheck>,
    look: Res<'w, crate::virtual_cursor::CursorLook>,
    by_menu: Res<'w, crate::virtual_cursor::PointerDrawnByMenu>,
    hovered: Option<Res<'w, crate::hover::Hovered>>,
    frame: Res<'w, bevy::diagnostic::FrameCount>,
}

impl StateProbe<'_> {
    fn line(&self, window: &Window) -> String {
        format!(
            "state frame {} app {:?} focused {} captured {} ours {:?} system {:?} lock_free {} look {:?} menu_pointer {} hovered {:?}",
            self.frame.0,
            self.app.get(),
            window.focused,
            self.cursor.captured,
            self.cursor.position,
            window.cursor_position(),
            self.lock.free,
            *self.look,
            self.by_menu.0,
            self.hovered.as_ref().and_then(|h| h.0),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_listens_on_loopback_only() {
        assert_eq!(control_addr(DEFAULT_ADDR).map(|a| a.port()), Ok(7777));
        assert!(control_addr("[::1]:9000").is_ok());
        assert!(control_addr("0.0.0.0:7777").is_err(), "every interface");
        assert!(control_addr("192.168.1.2:7777").is_err());
        assert!(
            control_addr("/run/user/1000/pop3-ctl.sock").is_err(),
            "not a path"
        );
        assert!(control_addr("127.0.0.1").is_err(), "a port is needed");
    }

    #[test]
    fn lines_parse_into_commands() {
        assert_eq!(parse("motion 3 -2"), Ok(Cmd::Motion(Vec2::new(3.0, -2.0))));
        assert_eq!(
            parse("pointer 640 360"),
            Ok(Cmd::Pointer(Vec2::new(640.0, 360.0)))
        );
        assert_eq!(
            parse("click left"),
            Ok(Cmd::Click(Input::Button(MouseButton::Left)))
        );
        assert_eq!(
            parse("down KeyS"),
            Ok(Cmd::Press(Input::Key(KeyCode::KeyS), true))
        );
        assert_eq!(
            parse("up F11"),
            Ok(Cmd::Press(Input::Key(KeyCode::F11), false))
        );
        assert_eq!(
            parse("click Digit3"),
            Ok(Cmd::Click(Input::Key(KeyCode::Digit3)))
        );
        assert_eq!(parse("wait 30"), Ok(Cmd::Wait(30)));
        assert!(parse("teleport 3 4").is_err(), "only inputs a player has");
        assert!(parse("click KeyLongName").is_err());
    }

    #[test]
    fn a_frame_runs_up_to_the_next_wait_and_a_click_releases_a_frame_later() {
        let mut q = Queue::default();
        let left = Input::Button(MouseButton::Left);
        for c in [
            Cmd::Motion(Vec2::X),
            Cmd::Click(left),
            Cmd::Wait(2),
            Cmd::State,
        ] {
            q.push(c);
        }
        assert_eq!(
            q.frame(),
            vec![Cmd::Motion(Vec2::X), Cmd::Press(left, true)]
        );
        assert_eq!(q.frame(), vec![Cmd::Press(left, false)]);
        assert_eq!(q.frame(), vec![]);
        assert_eq!(q.frame(), vec![Cmd::State]);
    }

    #[test]
    fn no_screenshot_of_a_run_reading_the_original_files() {
        assert!(shot_allowed(true).is_err());
        assert!(shot_allowed(false).is_ok());
    }

    #[test]
    fn letters_and_digits_type_their_text() {
        assert_eq!(logical(KeyCode::KeyS).1.as_deref(), Some("s"));
        assert_eq!(logical(KeyCode::Digit3).1.as_deref(), Some("3"));
        assert_eq!(logical(KeyCode::Enter), (Key::Enter, None));
    }
}
