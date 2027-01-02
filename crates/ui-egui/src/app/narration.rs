//! Recording narration: while a show records, the microphone's takes are cut at each slide change,
//! and when it ends each slide's take becomes its narration (`slide.narration`), or clears the one
//! it had when the slide passed in silence.

use serde_json::json;

use super::SlideApp;
use crate::i18n::Message;
use crate::show::Show;

impl SlideApp {
    /// Start the microphone for a recording show, from the chosen device (else the default).
    pub(crate) fn start_narration(&mut self) -> Result<(), String> {
        let device = self.ui.narration_device.clone();
        let mic =
            self.services.microphone.as_mut().ok_or_else(|| "Recording narration needs a microphone, and none can be reached here".to_owned())?;
        if mic.recording() {
            mic.stop();
        }
        let name = mic.start(device.as_deref()).map_err(|e| format!("The microphone could not start: {e}"))?;
        self.set_status_message(Message::Fmt("Recording narration from {device}.", vec![("device", name)]));
        Ok(())
    }

    /// Each pass of a recording show: cut the takes of the slides it left, and read the level.
    pub(crate) fn narration_pass(&mut self, show: &mut Show) {
        if !show.record {
            return;
        }
        let Some(mic) = self.services.microphone.as_mut() else { return };
        for slide in std::mem::take(&mut show.narration_cuts) {
            show.takes.push((slide, mic.cut()));
        }
        show.mic_level = mic.level();
        if let Some(e) = mic.failure() {
            show.record = false;
            self.set_status_message(Message::Fmt("Recording stopped: {error}", vec![("error", e)]));
        }
    }

    /// At the end of a recording show: stop the microphone and keep each slide's last take as
    /// its narration.
    pub(crate) fn save_narration(&mut self, show: &mut Show) {
        let Some(mic) = self.services.microphone.as_mut() else { return };
        if mic.recording() {
            let last = mic.stop();
            if show.record {
                show.takes.push((show.state.slide, last));
            }
        }
        let (mut saved, mut failed) = (0, None);
        for (slide, take) in std::mem::take(&mut show.takes) {
            let outcome = if take.silent {
                self.run("slide.clearNarration", json!({"indices": [slide]}))
            } else {
                saved += 1;
                self.run("slide.narration", json!({"index": slide, "data": deckcraft_engine::cmd::base64_encode(&take.wav)}))
            };
            if let Err(e) = outcome {
                failed = Some(e);
            }
        }
        match failed {
            Some(e) => self.set_status_message(Message::Fmt("Some narration could not be saved: {error}", vec![("error", e)])),
            None if saved > 0 => self.set_status_message(Message::Count(
                saved,
                "Narration recorded on {n} slide, with its timing.",
                "Narration recorded on {n} slides, with their timings.",
            )),
            None => self.set_status_message(Message::Fmt("No narration was heard: nothing was recorded.", vec![])),
        }
    }
}
