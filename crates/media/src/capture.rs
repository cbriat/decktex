//! Recording from a microphone, for narration. The UI host owns an optional [`AudioIn`] the app
//! injects (the microphone on desktop; none on the web or in tests), as it does the output.

/// What was recorded between two cuts.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Take {
    /// The recording as a WAV file (mono, 16-bit PCM).
    pub wav: Vec<u8>,
    /// Its length in seconds.
    pub seconds: f64,
    /// Nothing but silence or the room's hum: a slide passed without a word.
    pub silent: bool,
}

/// A microphone to record narration from.
pub trait AudioIn {
    /// The input devices there are: their names, and whether each is the system's default.
    fn devices(&mut self) -> Vec<(String, bool)>;
    /// Start recording from the device named (else the default one); the name of the one that
    /// records. A refused microphone (no permission) or a missing one is an error to show.
    fn start(&mut self, device: Option<&str>) -> Result<String, String>;
    /// Whether it is recording (started and not stopped).
    fn recording(&self) -> bool;
    /// The sound's level now, 0 to 1, for a meter.
    fn level(&self) -> f32;
    /// Leave out what comes next, or take it in again.
    fn set_paused(&mut self, paused: bool);
    /// Why recording stopped by itself (the device went away), reported once.
    fn failure(&mut self) -> Option<String>;
    /// What was recorded since the start or the last cut.
    fn cut(&mut self) -> Take;
    /// Stop recording; what was recorded since the last cut.
    fn stop(&mut self) -> Take;
}
