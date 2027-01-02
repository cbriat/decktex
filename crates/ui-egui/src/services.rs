/// The host's connections the app uses when it has them: the browser's presenter window and the
/// microphone.
#[derive(Default)]
pub struct Services {
    /// Presenter popup link; absent on native hosts.
    pub presenter: Option<Box<dyn craft::web_host::link::WindowLink>>,
    /// The microphone narration is recorded from; absent on the web and in tests.
    pub microphone: Option<Box<dyn deckcraft_media::AudioIn>>,
}
