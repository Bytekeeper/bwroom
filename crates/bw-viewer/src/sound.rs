//! Plays the game's sounds as openbw's `ui.h` does: 8 channels, priorities, volume by distance
//! from the screen, and the same sound at most once every 80 ms.
use bw_formats::game_data::{DataFiles, tbl_string};
use bw_sim::state::SoundEvent;
use bw_types::ids::UnitTypeId;
use std::sync::{Arc, Mutex};
use web_time::{Duration, Instant};

const SOUND_COUNT: usize = 1144;
/// Up to 8 sounds add up; this leaves room before the limiter has to act.
const MIX_GAIN: f32 = 0.5;
const CHANNELS: usize = 8;

struct SoundType {
    file: String,
    priority: i32,
    flags: i32,
    min_volume: i32,
}

#[derive(Default)]
struct Channel {
    samples: Option<Arc<Wave>>,
    /// Position in the wave's samples.
    position: f64,
    volume: f32,
    sound: usize,
    priority: i32,
    flags: i32,
    unit_type: Option<UnitTypeId>,
}

impl Channel {
    fn playing(&self) -> bool {
        self.samples
            .as_ref()
            .is_some_and(|w| (self.position as usize) < w.samples.len())
    }
}

struct Wave {
    rate: f64,
    samples: Vec<f32>,
}

/// What the audio callback reads; the game side starts sounds in it.
#[derive(Default)]
struct Mixer {
    channels: [Channel; CHANNELS],
}

pub struct Sound {
    types: Vec<SoundType>,
    waves: Vec<Option<Option<Arc<Wave>>>>,
    last_played: Vec<Option<Instant>>,
    mixer: Arc<Mutex<Mixer>>,
    /// 0 to 100.
    pub volume: i32,
    stream: Option<cpal::Stream>,
    output_rate: f64,
}

/// Passes quiet signals through unchanged and bends loud ones smoothly towards full scale, which
/// avoids the crackle of cutting peaks off.
fn limit(v: f32) -> f32 {
    const KNEE: f32 = 0.6;
    let a = v.abs();
    if a <= KNEE {
        return v;
    }
    let over = (a - KNEE) / (1.0 - KNEE);
    v.signum() * (KNEE + (1.0 - KNEE) * over / (1.0 + over))
}

/// A RIFF WAVE file with 8- or 16-bit PCM samples, mixed down to one channel.
fn parse_wav(data: &[u8]) -> Option<Wave> {
    if data.get(0..4)? != b"RIFF" || data.get(8..12)? != b"WAVE" {
        return None;
    }
    let (mut channels, mut rate, mut bits) = (1usize, 22050u32, 16u16);
    let mut p = 12;
    while p + 8 <= data.len() {
        let id = &data[p..p + 4];
        let size = u32::from_le_bytes(data[p + 4..p + 8].try_into().ok()?) as usize;
        let body = data.get(p + 8..(p + 8 + size).min(data.len()))?;
        if id == b"fmt " && body.len() >= 16 {
            if u16::from_le_bytes([body[0], body[1]]) != 1 {
                return None;
            }
            channels = u16::from_le_bytes([body[2], body[3]]).max(1) as usize;
            rate = u32::from_le_bytes(body[4..8].try_into().ok()?);
            bits = u16::from_le_bytes([body[14], body[15]]);
        } else if id == b"data" {
            let samples: Vec<f32> = match bits {
                8 => body.iter().map(|&b| (b as f32 - 128.0) / 128.0).collect(),
                16 => body
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|c| i16::from_le_bytes(*c) as f32 / 32768.0)
                    .collect(),
                _ => return None,
            };
            let samples = samples
                .chunks(channels)
                .map(|c| c.iter().sum::<f32>() / c.len() as f32)
                .collect();
            return Some(Wave {
                rate: rate as f64,
                samples,
            });
        }
        p += 8 + size + (size & 1);
    }
    None
}

impl Sound {
    pub fn new(files: &DataFiles) -> Option<Sound> {
        let dat = files.read("arr/sfxdata.dat").ok()?;
        let names = files.read("arr/sfxdata.tbl").ok()?;
        let n = SOUND_COUNT;
        let byte = |offset: usize, i: usize| dat.get(offset + i).copied().unwrap_or(0) as i32;
        let types = (0..n)
            .map(|i| {
                let index = u32::from_le_bytes(dat[4 * i..4 * i + 4].try_into().unwrap()) as usize;
                SoundType {
                    file: if index == 0 {
                        String::new()
                    } else {
                        tbl_string(&names, index).unwrap_or_default()
                    },
                    priority: byte(4 * n, i),
                    flags: byte(5 * n, i),
                    min_volume: byte(8 * n, i),
                }
            })
            .collect();
        Some(Sound {
            types,
            waves: vec![None; n],
            last_played: vec![None; n],
            mixer: Arc::new(Mutex::new(Mixer::default())),
            volume: 50,
            stream: None,
            output_rate: 44100.0,
        })
    }

    /// Opens the audio output. Browsers only allow this after the user clicked something.
    pub fn start_output(&mut self) {
        if self.stream.is_some() || self.volume == 0 {
            return;
        }
        use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
        let Some(device) = cpal::default_host().default_output_device() else {
            return;
        };
        let Ok(supported) = device.default_output_config() else {
            return;
        };
        let config: cpal::StreamConfig = supported.config();
        let output_channels = config.channels as usize;
        self.output_rate = config.sample_rate as f64;
        let output_rate = self.output_rate;
        let mixer = self.mixer.clone();
        let stream = device.build_output_stream(
            config,
            move |out: &mut [f32], _: &cpal::OutputCallbackInfo| {
                let mut m = mixer.lock().unwrap();
                for frame in out.chunks_mut(output_channels) {
                    let mut v = 0.0;
                    for c in m.channels.iter_mut() {
                        let Some(wave) = c.samples.as_ref() else {
                            continue;
                        };
                        // The game's sounds have a lower rate than the output: interpolate
                        // between neighbouring samples instead of repeating one, which sounds gritty.
                        let i = c.position as usize;
                        if let Some(&a) = wave.samples.get(i) {
                            let b = wave.samples.get(i + 1).copied().unwrap_or(a);
                            let t = (c.position - i as f64) as f32;
                            v += (a + (b - a) * t) * c.volume;
                            c.position += wave.rate / output_rate;
                        }
                    }
                    frame.fill(limit(v * MIX_GAIN));
                }
            },
            |e| eprintln!("bw-viewer: audio error: {e}"),
            None,
        );
        if let Ok(stream) = stream
            && stream.play().is_ok()
        {
            self.stream = Some(stream);
        }
    }

    fn wave(&mut self, files: &DataFiles, id: usize) -> Option<Arc<Wave>> {
        if self.waves[id].is_none() {
            let file = &self.types[id].file;
            let wave = if file.is_empty() {
                None
            } else {
                files
                    .read(&format!("sound/{file}"))
                    .ok()
                    .and_then(|d| parse_wav(&d))
                    .map(Arc::new)
            };
            self.waves[id] = Some(wave);
        }
        self.waves[id].clone().flatten()
    }

    /// `screen` is the map area shown: x, y, width, height.
    pub fn play(&mut self, files: &DataFiles, event: SoundEvent, screen: (i32, i32, i32, i32)) {
        let id = event.id as usize;
        if self.volume == 0 || self.stream.is_none() || id >= SOUND_COUNT {
            return;
        }
        let Some(wave) = self.wave(files, id) else {
            return;
        };
        let now = Instant::now();
        if self.last_played[id].is_some_and(|t| now.duration_since(t) <= Duration::from_millis(80))
        {
            return;
        }
        self.last_played[id] = Some(now);
        let t = &self.types[id];
        let mut volume = t.min_volume;
        if let Some(p) = event.position {
            let (sx, sy, sw, sh) = screen;
            let mut distance = 0;
            if p.x < sx {
                distance += sx - p.x
            } else if p.x > sx + sw {
                distance += p.x - (sx + sw)
            }
            if p.y < sy {
                distance += sy - p.y
            } else if p.y > sy + sh {
                distance += p.y - (sy + sh)
            }
            volume = volume.max(99 - 99 * distance / 512);
        }
        if volume <= 10 {
            return;
        }
        let mut m = self.mixer.lock().unwrap();
        // Some sounds must not overlap themselves, or another of the same unit type.
        for c in m.channels.iter_mut() {
            let same_sound = t.flags & 0x10 != 0 && c.samples.is_some() && c.sound == id;
            let same_unit = t.flags & 0x10 == 0
                && t.flags & 2 != 0
                && event.unit_type.is_some()
                && c.unit_type == event.unit_type
                && c.flags & 2 != 0;
            if same_sound || same_unit {
                if c.playing() {
                    return;
                }
                c.samples = None;
            }
        }
        let free = m.channels.iter().position(|c| !c.playing());
        let channel = free.or_else(|| {
            let mut best = None;
            let mut best_priority = t.priority;
            for (i, c) in m.channels.iter().enumerate() {
                if c.flags & 0x20 == 0 && c.priority < best_priority {
                    best_priority = c.priority;
                    best = Some(i);
                }
            }
            best
        });
        if let Some(i) = channel {
            m.channels[i] = Channel {
                samples: Some(wave),
                position: 0.0,
                volume: volume as f32 / 100.0 * self.volume as f32 / 100.0,
                sound: id,
                priority: t.priority,
                flags: t.flags,
                unit_type: event.unit_type,
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_limiter_keeps_quiet_signals_and_never_exceeds_full_scale() {
        assert_eq!(limit(0.3), 0.3);
        assert_eq!(limit(-0.5), -0.5);
        for v in [0.7f32, 1.0, 2.0, 8.0, 100.0] {
            assert!(limit(v) < 1.0 && limit(v) > 0.6);
            assert_eq!(limit(-v), -limit(v));
        }
        assert!(limit(2.0) > limit(1.0));
    }

    /// Every sound file the archives hold must decode; a few named files are missing from them
    /// in the original too. Needs the archives in ~/Downloads; skipped without.
    #[test]
    fn all_game_sounds_decode() {
        let dir = std::env::var("HOME").unwrap() + "/Downloads";
        let Ok(files) = DataFiles::open(&dir) else {
            eprintln!("skipped: no game archives in {dir}");
            return;
        };
        let mut sound = Sound::new(&files).unwrap();
        let named: Vec<usize> = (0..SOUND_COUNT)
            .filter(|&i| !sound.types[i].file.is_empty())
            .collect();
        let mut failed = Vec::new();
        for &i in &named {
            let exists = files
                .read(&format!("sound/{}", sound.types[i].file))
                .is_ok();
            if exists && sound.wave(&files, i).is_none() {
                failed.push(sound.types[i].file.clone());
            }
        }
        eprintln!("{} sounds named, {} failed", named.len(), failed.len());
        assert!(failed.is_empty(), "cannot decode: {failed:?}");

        // A replay's first two minutes must ask for sounds, all of them in the table.
        let Ok(replay) = std::fs::read(dir.clone() + "/Styx_vs_Bana.rep") else {
            return;
        };
        let mut viewer = crate::viewer::Viewer::new(files, &replay, 0).unwrap();
        let events = viewer.play_frames_for_test(3000);
        eprintln!("{} sound events in 3000 frames", events.len());
        assert!(!events.is_empty());
        assert!(
            events
                .iter()
                .all(|e| (0..SOUND_COUNT as i32).contains(&e.id))
        );
    }
}
