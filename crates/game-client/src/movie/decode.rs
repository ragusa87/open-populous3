//! The original's `Fmv/*.tgq` movies decoded by an `ffmpeg` child process (docs/specs/ui-and-editor.md "Movies"): RGBA frames
//! streamed through a small channel, the sound (one of the file's soundtracks) decoded whole up front. Without
//! `ffmpeg`/`ffprobe` on `PATH` nothing plays.

use bevy::math::UVec2;
use std::io::Read;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, SyncSender, TryRecvError, sync_channel};

/// Every movie's sound, as `ffprobe` reports it.
pub const SAMPLE_RATE: u32 = 22050;
pub const CHANNELS: u16 = 2;
/// Frames decoded ahead of the one shown.
const FRAMES_AHEAD: usize = 8;

/// One of a file's soundtracks: `track` of `of`, their packets interleaved in turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Soundtrack {
    pub track: u32,
    pub of: u32,
}

/// `ffprobe`'s `width,height,rate` line: the frame size and frames per second.
pub fn parse_probe(line: &str) -> Option<(UVec2, f32)> {
    let mut parts = line.trim().split(',');
    let w = parts.next()?.parse().ok()?;
    let h = parts.next()?.parse().ok()?;
    let (num, den) = parts.next()?.split_once('/')?;
    let (num, den): (f32, f32) = (num.parse().ok()?, den.parse().ok()?);
    (w > 0 && h > 0 && num > 0.0 && den > 0.0).then_some((UVec2::new(w, h), num / den))
}

/// The bitstream filter keeping only `sound`'s packets, None when the file has one soundtrack.
pub fn soundtrack_filter(sound: Soundtrack) -> Option<String> {
    (sound.of > 1).then(|| {
        let skew = sound.of - sound.track % sound.of;
        format!("noise=drop=mod(n+{skew}\\,{})", sound.of)
    })
}

/// 16-bit PCM as a WAV file's bytes, for Bevy's own decoder.
pub fn wav(pcm: &[i16], rate: u32, channels: u16) -> Vec<u8> {
    let data = (pcm.len() * 2) as u32;
    let block = channels * 2;
    let mut out = Vec::with_capacity(44 + data as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * block as u32).to_le_bytes());
    out.extend_from_slice(&block.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data.to_le_bytes());
    for s in pcm {
        out.extend_from_slice(&s.to_le_bytes());
    }
    out
}

/// A movie being decoded; dropping it stops the decoders.
pub struct Decoder {
    pub size: UVec2,
    pub fps: f32,
    frames: Mutex<Receiver<Vec<u8>>>,
    /// The sound's PCM once decoded, None if it failed.
    sound: Mutex<Receiver<Option<Vec<i16>>>>,
    children: Vec<Child>,
}

impl Drop for Decoder {
    fn drop(&mut self) {
        for child in &mut self.children {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl Decoder {
    pub fn next_frame(&self) -> Result<Vec<u8>, TryRecvError> {
        self.frames
            .lock()
            .map_err(|_| TryRecvError::Disconnected)?
            .try_recv()
    }

    /// The sound's PCM once decoded (None: it failed).
    pub fn sound(&self) -> Result<Option<Vec<i16>>, TryRecvError> {
        self.sound
            .lock()
            .map_err(|_| TryRecvError::Disconnected)?
            .try_recv()
    }

    pub fn open(path: &Path, sound: Soundtrack) -> Result<Self, String> {
        let probe = Command::new("ffprobe")
            .args(["-v", "error", "-select_streams", "v:0", "-show_entries"])
            .args(["stream=width,height,r_frame_rate", "-of", "csv=p=0"])
            .arg(path)
            .output()
            .map_err(|e| format!("ffprobe: {e}"))?;
        let (size, fps) = parse_probe(&String::from_utf8_lossy(&probe.stdout))
            .ok_or_else(|| format!("ffprobe: no video in {}", path.display()))?;
        let mut video = Command::new("ffmpeg")
            .args(["-v", "quiet", "-i"])
            .arg(path)
            .args(["-an", "-f", "rawvideo", "-pix_fmt", "rgba", "-"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("ffmpeg: {e}"))?;
        let mut audio = Command::new("ffmpeg");
        audio.args(["-v", "quiet", "-i"]).arg(path).arg("-vn");
        if let Some(filter) = soundtrack_filter(sound) {
            audio.args(["-bsf:a", &filter]);
        }
        let rate = SAMPLE_RATE.to_string();
        let channels = CHANNELS.to_string();
        let mut audio = audio
            .args(["-f", "s16le", "-ac", &channels, "-ar", &rate, "-"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("ffmpeg: {e}"))?;
        let (frame_tx, frames) = sync_channel(FRAMES_AHEAD);
        let video_out = video.stdout.take();
        let frame_bytes = (size.x * size.y * 4) as usize;
        std::thread::spawn(move || {
            if let Some(out) = video_out {
                read_frames(out, frame_bytes, frame_tx);
            }
        });
        let (sound_tx, sound_rx) = sync_channel(1);
        let audio_out = audio.stdout.take();
        std::thread::spawn(move || {
            let pcm = audio_out.and_then(|mut out| {
                let mut bytes = Vec::new();
                out.read_to_end(&mut bytes).ok()?;
                let pcm: Vec<i16> = bytes
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|&b| i16::from_le_bytes(b))
                    .collect();
                (!pcm.is_empty()).then_some(pcm)
            });
            let _ = sound_tx.send(pcm);
        });
        Ok(Decoder {
            size,
            fps,
            frames: Mutex::new(frames),
            sound: Mutex::new(sound_rx),
            children: vec![video, audio],
        })
    }
}

fn read_frames(mut out: impl Read, frame_bytes: usize, tx: SyncSender<Vec<u8>>) {
    loop {
        let mut frame = vec![0; frame_bytes];
        if out.read_exact(&mut frame).is_err() || tx.send(frame).is_err() {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_line_gives_size_and_rate() {
        assert_eq!(
            parse_probe("320,352,25/1\n"),
            Some((UVec2::new(320, 352), 25.0))
        );
        assert_eq!(
            parse_probe("640,480,30000/1001"),
            Some((UVec2::new(640, 480), 30000.0 / 1001.0))
        );
        assert_eq!(parse_probe(""), None);
        assert_eq!(parse_probe("0,352,25/1"), None);
        assert_eq!(parse_probe("320,352,25/0"), None);
    }

    #[test]
    fn soundtrack_filter_keeps_every_nth_packet_from_the_track() {
        assert_eq!(soundtrack_filter(Soundtrack { track: 0, of: 1 }), None);
        assert_eq!(
            soundtrack_filter(Soundtrack { track: 0, of: 4 }).as_deref(),
            Some("noise=drop=mod(n+4\\,4)")
        );
        assert_eq!(
            soundtrack_filter(Soundtrack { track: 1, of: 4 }).as_deref(),
            Some("noise=drop=mod(n+3\\,4)")
        );
    }

    #[test]
    fn wav_header_describes_the_samples() {
        let bytes = wav(&[1, -1, 2, -2], 22050, 2);
        assert_eq!(bytes.len(), 44 + 8);
        assert_eq!(&bytes[0..4], b"RIFF");
        assert_eq!(u32::from_le_bytes(bytes[4..8].try_into().unwrap()), 36 + 8);
        assert_eq!(u16::from_le_bytes(bytes[22..24].try_into().unwrap()), 2);
        assert_eq!(u32::from_le_bytes(bytes[24..28].try_into().unwrap()), 22050);
        assert_eq!(
            u32::from_le_bytes(bytes[28..32].try_into().unwrap()),
            22050 * 4
        );
        assert_eq!(u32::from_le_bytes(bytes[40..44].try_into().unwrap()), 8);
        assert_eq!(&bytes[44..46], &1i16.to_le_bytes());
    }
}
