//! Sends the game's sounds to the audio device.
use bw_formats::game_data::DataFiles;
use bw_sim::state::SoundEvent;
use bw_sound::Mixer;
use std::sync::{Arc, Mutex};
use web_time::Instant;

pub struct Sound {
    pub game: bw_sound::Sound,
    mixer: Arc<Mutex<Mixer>>,
    stream: Option<cpal::Stream>,
    started: Instant,
}

impl Sound {
    pub fn new(files: &DataFiles) -> Option<Sound> {
        Some(Sound {
            game: bw_sound::Sound::new(files)?,
            mixer: Arc::new(Mutex::new(Mixer::default())),
            stream: None,
            started: Instant::now(),
        })
    }

    /// Opens the audio output. Browsers only allow this after the user clicked something.
    pub fn start_output(&mut self) {
        if self.stream.is_some() || self.game.volume == 0 {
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
        let output_rate = config.sample_rate as f64;
        let mixer = self.mixer.clone();
        let stream = device.build_output_stream(
            config,
            move |out: &mut [f32], _: &cpal::OutputCallbackInfo| {
                let mut m = mixer.lock().unwrap();
                for frame in out.chunks_mut(output_channels) {
                    let mut v = [0.0];
                    m.mix(&mut v, output_rate);
                    frame.fill(v[0]);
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

    /// `screen` is the map area shown: x, y, width, height.
    pub fn play(&mut self, files: &DataFiles, event: SoundEvent, screen: (i32, i32, i32, i32)) {
        if self.stream.is_none() {
            return;
        }
        // Decide outside the lock: loading a wave for the first time must not stall the device.
        if let Some(start) = self.game.play(files, event, screen, self.started.elapsed()) {
            self.mixer.lock().unwrap().start(start);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A replay's first two minutes must ask for sounds, all of them in the table. Needs the
    /// archives and the replay in ~/Downloads; skipped without.
    #[test]
    fn a_replay_asks_for_known_sounds() {
        let dir = std::env::var("HOME").unwrap() + "/Downloads";
        let (Ok(files), Ok(replay)) = (
            DataFiles::open(&dir),
            std::fs::read(dir.clone() + "/Styx_vs_Bana.rep"),
        ) else {
            eprintln!("skipped: no game archives or replay in {dir}");
            return;
        };
        let mut viewer = crate::viewer::Viewer::new(files, &replay, 0).unwrap();
        let events = viewer.play_frames_for_test(3000);
        eprintln!("{} sound events in 3000 frames", events.len());
        assert!(!events.is_empty());
        assert!(events.iter().all(|e| (0..1144).contains(&e.id)));
    }
}
