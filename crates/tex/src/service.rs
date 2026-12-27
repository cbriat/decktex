//! The background service on the desktop: one thread that owns a retex worker process and
//! typesets the latest requested deck document, dropping requests that a newer one replaced.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use crate::document::{self, BoxMode, BoxSpec, DeckDocument, TEX_PT_PER_BP};
use crate::vector::{self, TexBox};
use crate::{Lookup, Message, box_key};

struct Job {
    preamble: String,
    boxes: Vec<BoxSpec>,
    doc: DeckDocument,
    /// For a batch of equations: each box's equation key.
    equations: Option<Vec<u64>>,
}

/// A typeset equation (or why it is not).
struct EqEntry {
    tex: Option<Arc<TexBox>>,
    messages: Arc<[Message]>,
}

struct Entry {
    key: u64,
    preamble: u64,
    tex: Option<Arc<TexBox>>,
    /// The last typesetting of this box failed; `tex` is an earlier result.
    failed: bool,
    messages: Arc<[Message]>,
}

#[derive(Default)]
struct State {
    pending: Option<Job>,
    busy: bool,
    started: bool,
    /// The hash of the last requested document.
    last_doc: u64,
    /// The hash of the last requested preamble.
    preamble: u64,
    results: HashMap<u32, Entry>,
    notify: Option<Arc<dyn Fn() + Send + Sync>>,
    /// Equations asked for and not typeset yet, by key: (preamble, spec).
    eq_queue: HashMap<u64, (String, BoxSpec)>,
    /// Equations being typeset.
    eq_inflight: std::collections::HashSet<u64>,
    equations: HashMap<u64, EqEntry>,
}

struct Service {
    state: Mutex<State>,
    changed: Condvar,
    generation: AtomicU64,
}

fn service() -> &'static Service {
    static S: OnceLock<Service> = OnceLock::new();
    S.get_or_init(|| Service { state: Mutex::new(State::default()), changed: Condvar::new(), generation: AtomicU64::new(1) })
}

fn lock(s: &Service) -> MutexGuard<'_, State> {
    s.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn hash(x: &str) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    x.hash(&mut h);
    h.finish()
}

pub(crate) fn request(preamble: String, boxes: Vec<BoxSpec>) {
    let doc = document::deck_document(&preamble, &boxes);
    let s = service();
    let mut st = lock(s);
    let h = hash(&doc.text);
    if h == st.last_doc {
        return;
    }
    st.last_doc = h;
    st.preamble = hash(&preamble);
    st.pending = Some(Job { preamble, boxes, doc, equations: None });
    start(&mut st);
    s.changed.notify_all();
}

fn start(st: &mut State) {
    if !st.started {
        st.started = true;
        if let Err(e) = std::thread::Builder::new().name("deckcraft-tex".into()).spawn(run) {
            log::error!("LaTeX: cannot start the typesetting thread: {e}");
            st.started = false;
            st.pending = None;
        }
    }
}

/// The key of an equation: its preamble, source, size and style.
pub(crate) fn equation_key(preamble: &str, latex: &str, size_pt: f64, display: bool) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    preamble.hash(&mut h);
    latex.hash(&mut h);
    ((size_pt * 100.0).round() as i64).hash(&mut h);
    display.hash(&mut h);
    h.finish()
}

pub(crate) fn equation(preamble: &str, latex: &str, size_pt: f64, display: bool) -> crate::EqLookup {
    let key = equation_key(preamble, latex, size_pt, display);
    let s = service();
    let mut st = lock(s);
    if let Some(e) = st.equations.get(&key) {
        return match &e.tex {
            Some(t) => crate::EqLookup::Typeset(Arc::clone(t), Arc::clone(&e.messages)),
            None => crate::EqLookup::Failed(Arc::clone(&e.messages)),
        };
    }
    if !st.eq_inflight.contains(&key) && !st.eq_queue.contains_key(&key) {
        let mode = if display { BoxMode::Display } else { BoxMode::Inline };
        st.eq_queue.insert(key, (preamble.to_owned(), BoxSpec { mode, shape: 0, source: latex.to_owned(), width_bp: 1.0, size_pt }));
        start(&mut st);
        s.changed.notify_all();
    }
    crate::EqLookup::Pending
}

pub(crate) fn lookup(shape: u32, key: u64) -> Lookup {
    let st = lock(service());
    let Some(e) = st.results.get(&shape) else { return Lookup::Pending };
    let current = e.key == key && e.preamble == st.preamble;
    match (&e.tex, current, e.failed) {
        (tex, true, true) => Lookup::Failed(tex.clone(), Arc::clone(&e.messages)),
        (Some(t), true, false) => Lookup::Current(Arc::clone(t), Arc::clone(&e.messages)),
        (Some(t), false, _) => Lookup::Previous(Arc::clone(t), Arc::clone(&e.messages)),
        (None, _, _) => Lookup::Pending,
    }
}

pub(crate) fn messages(shape: u32) -> Option<Arc<[Message]>> {
    lock(service()).results.get(&shape).map(|e| Arc::clone(&e.messages))
}

pub(crate) fn busy() -> bool {
    let st = lock(service());
    st.busy || st.pending.is_some() || !st.eq_queue.is_empty()
}

pub(crate) fn generation() -> u64 {
    service().generation.load(Ordering::Acquire)
}

pub(crate) fn wait_idle(timeout: Duration) -> bool {
    let s = service();
    let end = Instant::now() + timeout;
    let mut st = lock(s);
    while st.busy || st.pending.is_some() || !st.eq_queue.is_empty() {
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return false;
        }
        st = s.changed.wait_timeout(st, left).map(|(g, _)| g).unwrap_or_else(|e| e.into_inner().0);
    }
    true
}

pub(crate) fn set_notify(f: Arc<dyn Fn() + Send + Sync>) {
    lock(service()).notify = Some(f);
}

pub(crate) fn worker_entry() -> Option<std::process::ExitCode> {
    retex::worker_entry()
}

fn work_dir() -> PathBuf {
    std::env::temp_dir().join(format!("deckcraft-tex-{}", std::process::id()))
}

fn run() {
    let s = service();
    let mut worker: Option<retex::Worker> = None;
    loop {
        let job = {
            let mut st = lock(s);
            loop {
                if let Some(job) = st.pending.take() {
                    st.busy = true;
                    break job;
                }
                if let Some(job) = take_equations(&mut st) {
                    st.busy = true;
                    break job;
                }
                st = s.changed.wait(st).unwrap_or_else(std::sync::PoisonError::into_inner);
            }
        };
        if let Some(keys) = &job.equations {
            let results = typeset(&mut worker, &job);
            let notify = {
                let mut st = lock(s);
                for (key, (tex, messages)) in keys.iter().zip(results) {
                    st.eq_inflight.remove(key);
                    st.equations.insert(*key, EqEntry { tex, messages: Arc::from(messages) });
                }
                st.busy = false;
                s.generation.fetch_add(1, Ordering::AcqRel);
                s.changed.notify_all();
                st.notify.clone()
            };
            if let Some(f) = notify {
                f();
            }
            continue;
        }
        let preamble = hash(&job.preamble);
        let results = typeset(&mut worker, &job);
        let notify = {
            let mut st = lock(s);
            for (b, (tex, messages)) in job.boxes.iter().zip(results) {
                let key = box_key(&deckcraft_model::LatexText { source: b.source.clone(), size_pt: b.size_pt }, b.width_bp);
                let messages: Arc<[Message]> = Arc::from(messages);
                // A failed box keeps its last good result, shown until it typesets again.
                let failed = tex.is_none();
                let tex = tex.or_else(|| st.results.get(&b.shape).and_then(|e| e.tex.clone()));
                st.results.insert(b.shape, Entry { key, preamble, tex, failed, messages });
            }
            st.busy = false;
            s.generation.fetch_add(1, Ordering::AcqRel);
            s.changed.notify_all();
            st.notify.clone()
        };
        if let Some(f) = notify {
            f();
        }
    }
}

/// The queued equations that share the first one's preamble, as one batch.
fn take_equations(st: &mut State) -> Option<Job> {
    let preamble = st.eq_queue.values().next()?.0.clone();
    let keys: Vec<u64> = st.eq_queue.iter().filter(|(_, (p, _))| *p == preamble).map(|(k, _)| *k).collect();
    let mut boxes = Vec::with_capacity(keys.len());
    for k in &keys {
        if let Some((_, spec)) = st.eq_queue.remove(k) {
            boxes.push(spec);
        }
        st.eq_inflight.insert(*k);
    }
    let doc = document::deck_document(&preamble, &boxes);
    Some(Job { preamble, boxes, doc, equations: Some(keys) })
}

type BoxResult = (Option<Arc<TexBox>>, Vec<Message>);

fn fail_all(job: &Job, text: String) -> Vec<BoxResult> {
    job.boxes.iter().map(|_| (None, vec![Message { error: true, line: None, text: text.clone() }])).collect()
}

fn typeset(worker: &mut Option<retex::Worker>, job: &Job) -> Vec<BoxResult> {
    let w = match worker {
        Some(w) => w,
        None => {
            let mut config = retex::WorkerConfig::new();
            match std::env::current_exe() {
                Ok(exe) => config.program = Some(exe),
                Err(e) => return fail_all(job, format!("The TeX engine cannot start: {e}")),
            }
            config.downloads = retex::Downloads::Never;
            match retex::Worker::spawn(config) {
                Ok(w) => worker.insert(w),
                Err(e) => return fail_all(job, format!("The TeX engine cannot start: {e}")),
            }
        }
    };
    let dir = work_dir();
    if let Err(e) = std::fs::create_dir_all(&dir).and_then(|()| std::fs::write(dir.join("deck.tex"), &job.doc.text)) {
        return fail_all(job, format!("The LaTeX document cannot be written in {}: {e}", dir.display()));
    }
    let request =
        retex::BuildRequest { options: retex::Retex::new().timeout(Duration::from_secs(120)), ..retex::BuildRequest::new(&dir, "deck.tex") };
    let outcome = match w.build(request) {
        Ok(handle) => handle.wait(),
        Err(e) => {
            *worker = None;
            return fail_all(job, format!("The TeX engine failed: {e}"));
        }
    };
    let doc = match outcome.result {
        Ok(doc) => doc,
        Err(e) => return fail_all(job, format!("{e}")),
    };
    let n = job.boxes.len();
    let metrics = document::metrics(doc.log(), n);
    let pages = doc.pages() as usize;
    let mut out: Vec<BoxResult> = (0..n).map(|_| (None, Vec::new())).collect();
    // Messages: each placed in its box by line; those outside every box (the preamble's) go to all.
    for d in doc.diagnostics() {
        let error = d.severity == retex::Severity::Error;
        let warning = d.severity == retex::Severity::Warning;
        if !error && !warning {
            continue;
        }
        let in_deck = d.file.as_deref().is_none_or(|f| f.ends_with("deck.tex"));
        let placed = d.line.filter(|_| in_deck).and_then(|l| document::box_of_line(&job.doc, l));
        let text = d.message.clone();
        match placed {
            Some((i, line)) => out[i].1.push(Message { error, line: Some(line), text }),
            None if error => out.iter_mut().for_each(|o| o.1.push(Message { error, line: None, text: text.clone() })),
            None => {}
        }
    }
    for (i, b) in job.boxes.iter().enumerate() {
        if let Some(why) = document::refusal(&b.source) {
            out[i].1.push(Message { error: true, line: None, text: why.to_owned() });
            continue;
        }
        let Some(m) = metrics[i] else {
            out[i].1.push(Message { error: true, line: None, text: "TeX did not typeset this box.".to_owned() });
            continue;
        };
        if pages != n {
            out[i].1.push(Message {
                error: true,
                line: None,
                text: format!("TeX made {pages} pages for {n} boxes: the boxes cannot be told apart."),
            });
            continue;
        }
        let bp = |pt: f64| pt / TEX_PT_PER_BP;
        let svg = match doc.page_to_svg(i as u32) {
            Ok(svg) => svg,
            Err(e) => {
                out[i].1.push(Message { error: true, line: None, text: format!("{e}") });
                continue;
            }
        };
        match vector::from_svg(&svg, bp(m.width_pt), bp(m.height_pt), bp(m.depth_pt)) {
            Some(t) => {
                if t.unsupported > 0 {
                    out[i].1.push(Message {
                        error: false,
                        line: None,
                        text: format!("{} element(s) of this box are not drawn yet (pictures, gradients or masks).", t.unsupported),
                    });
                }
                out[i].0 = Some(Arc::new(t));
            }
            None => out[i].1.push(Message { error: true, line: None, text: "The typeset box cannot be read.".to_owned() }),
        }
    }
    out
}

/// Typesets a whole LaTeX document `main` (with `files` written beside it) to PDF, in a TeX
/// engine of its own: the PDF, or TeX's first errors.
pub(crate) fn compile_pdf(main: &str, files: &[(String, Vec<u8>)]) -> Result<Vec<u8>, String> {
    static COUNT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("deckcraft-tex-pdf-{}-{n}", std::process::id()));
    let write = || -> std::io::Result<()> {
        std::fs::create_dir_all(&dir)?;
        std::fs::write(dir.join("main.tex"), main)?;
        for (name, bytes) in files {
            // Only plain names beside the document.
            if name.contains(['/', '\\']) || name.starts_with('.') {
                continue;
            }
            std::fs::write(dir.join(name), bytes)?;
        }
        Ok(())
    };
    let result = (|| {
        write().map_err(|e| format!("The LaTeX document cannot be written in {}: {e}", dir.display()))?;
        let mut config = retex::WorkerConfig::new();
        config.program = Some(std::env::current_exe().map_err(|e| format!("The TeX engine cannot start: {e}"))?);
        config.downloads = retex::Downloads::Never;
        let worker = retex::Worker::spawn(config).map_err(|e| format!("The TeX engine cannot start: {e}"))?;
        let request =
            retex::BuildRequest { options: retex::Retex::new().timeout(Duration::from_secs(600)), ..retex::BuildRequest::new(&dir, "main.tex") };
        let doc = worker.build(request).map_err(|e| format!("The TeX engine failed: {e}"))?.wait().result.map_err(|e| format!("{e}"))?;
        let errors: Vec<String> =
            doc.diagnostics().iter().filter(|d| d.severity == retex::Severity::Error).take(3).map(|d| d.message.clone()).collect();
        if doc.pdf().is_empty() {
            return Err(if errors.is_empty() { "TeX made no PDF".to_owned() } else { errors.join("; ") });
        }
        Ok(doc.pdf().to_vec())
    })();
    let _ = std::fs::remove_dir_all(&dir);
    result
}
