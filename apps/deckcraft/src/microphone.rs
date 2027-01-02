//! The microphone narration is recorded from: the `narration` crate (cpal) behind the media
//! crate's [`AudioIn`].

use std::time::{Duration, Instant};

use deckcraft_media::{AudioIn, Take};
use narration::Recorder;

/// Below this peak (about −34 dBFS) a take is the room, not a voice: a quiet room through a
/// laptop's microphone peaks near 0.01, speech well above 0.05.
const SILENCE: f32 = 0.02;
/// How long the list of devices is kept before it is asked again (menus draw every frame).
const DEVICES_FRESH: Duration = Duration::from_secs(2);

#[derive(Default)]
pub struct Microphone {
    recorder: Option<Recorder>,
    devices: Option<(Instant, Vec<(String, bool)>)>,
    reported: bool,
}

fn take(t: narration::Take) -> Take {
    let t = t.downsampled(narration::SPEECH_RATE);
    Take { silent: t.is_silent(SILENCE), seconds: t.seconds(), wav: t.to_wav() }
}

impl AudioIn for Microphone {
    fn devices(&mut self) -> Vec<(String, bool)> {
        if let Some((when, list)) = &self.devices
            && when.elapsed() < DEVICES_FRESH
        {
            return list.clone();
        }
        let list: Vec<(String, bool)> = narration::input_devices().into_iter().map(|d| (d.name, d.default)).collect();
        self.devices = Some((Instant::now(), list.clone()));
        list
    }

    fn start(&mut self, device: Option<&str>) -> Result<String, String> {
        self.stop();
        // A chosen device that is gone records from the default one.
        let known = device.filter(|d| self.devices().iter().any(|(n, _)| n == d));
        let recorder = Recorder::start(known).map_err(|e| e.to_string())?;
        let name = recorder.device().to_owned();
        self.recorder = Some(recorder);
        self.reported = false;
        Ok(name)
    }

    fn recording(&self) -> bool {
        self.recorder.is_some()
    }

    fn level(&self) -> f32 {
        self.recorder.as_ref().map_or(0.0, Recorder::level)
    }

    fn set_paused(&mut self, paused: bool) {
        if let Some(r) = &self.recorder {
            if paused { r.pause() } else { r.resume() }
        }
    }

    fn failure(&mut self) -> Option<String> {
        let error = self.recorder.as_ref().and_then(Recorder::error)?;
        if std::mem::replace(&mut self.reported, true) {
            return None;
        }
        Some(error.to_string())
    }

    fn cut(&mut self) -> Take {
        self.recorder.as_ref().map(|r| take(r.take())).unwrap_or_default()
    }

    fn stop(&mut self) -> Take {
        self.recorder.take().map(|r| take(r.stop())).unwrap_or_default()
    }
}
