//! The browser build has no TeX engine yet: every box says so.

use std::sync::Arc;
use std::time::Duration;

use crate::{BoxSpec, Lookup, Message};

pub(crate) fn request(_preamble: String, _boxes: Vec<BoxSpec>) {}

pub(crate) fn lookup(_shape: u32, _key: u64) -> Lookup {
    Lookup::Failed(
        None,
        Arc::from(vec![Message { error: true, line: None, text: "LaTeX boxes are not typeset in the browser version yet.".to_owned() }]),
    )
}

pub(crate) fn messages(_shape: u32) -> Option<Arc<[Message]>> {
    match lookup(0, 0) {
        Lookup::Failed(_, m) => Some(m),
        _ => None,
    }
}

pub(crate) fn busy() -> bool {
    false
}

pub(crate) fn equation(_preamble: &str, _latex: &str, _size_pt: f64, _display: bool) -> crate::EqLookup {
    match lookup(0, 0) {
        Lookup::Failed(_, m) => crate::EqLookup::Failed(m),
        _ => crate::EqLookup::Pending,
    }
}

pub(crate) fn generation() -> u64 {
    0
}

pub(crate) fn wait_idle(_timeout: Duration) -> bool {
    true
}

pub(crate) fn set_notify(_f: Arc<dyn Fn() + Send + Sync>) {}

pub(crate) fn worker_entry() -> Option<std::process::ExitCode> {
    None
}

pub(crate) fn compile_pdf(_main: &str, _files: &[(String, Vec<u8>)]) -> Result<Vec<u8>, String> {
    Err("LaTeX documents are not typeset in the browser version yet".to_owned())
}
