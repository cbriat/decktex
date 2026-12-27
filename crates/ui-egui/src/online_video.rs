//! Online videos: a link to YouTube (or another site yt-dlp reads) becomes an embedded video.
//!
//! DeckCraft does not ship a downloader: it runs the user's own `yt-dlp` (and `ffmpeg`, which
//! yt-dlp needs to join video and sound and to cut a part out) in the background, then inserts the
//! file it wrote as any video file is inserted. When asked to, or when the file came out larger than
//! the chosen height or not in H.264, ffmpeg re-encodes it (H.264 and AAC, scaled down to that
//! height) so it is small and plays everywhere. The link, the author and the licence go into the
//! video's alternative text, so the source stays credited. The browser version cannot run
//! programs and says so.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};

/// What the user asks for.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Request {
    pub url: String,
    /// The part to keep, in seconds from the start (`None`: from the start / to the end).
    pub from: Option<f64>,
    pub to: Option<f64>,
    /// The highest picture height (360, 480, 720, 1080; 0: the best there is).
    pub height: u32,
    /// How hard ffmpeg compresses it (none: as downloaded, unless it must be re-encoded).
    pub compress: Compress,
}

/// How strongly a downloaded video is re-encoded.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Compress {
    /// As downloaded (re-encoded only when larger than asked or not H.264).
    #[default]
    None,
    /// H.264 at a quality hard to tell from the original (CRF 23).
    Standard,
    /// A much smaller file, softer picture (CRF 28).
    Strong,
}

impl Compress {
    pub(crate) fn parse(s: &str) -> Result<Compress, String> {
        match s {
            "" | "none" => Ok(Compress::None),
            "standard" => Ok(Compress::Standard),
            "strong" => Ok(Compress::Strong),
            other => Err(format!("compress “{other}” isn't none, standard or strong")),
        }
    }

    /// x264's constant rate factor: lower is better and larger.
    #[cfg(any(test, not(target_arch = "wasm32")))]
    fn crf(self) -> u8 {
        match self {
            Compress::Strong => 28,
            Compress::None | Compress::Standard => 23,
        }
    }
}

/// What the site says about a video.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Info {
    pub title: String,
    pub uploader: String,
    pub duration: Option<f64>,
    pub license: Option<String>,
    pub url: String,
    /// The downloaded version's picture height and video codec (after a download).
    pub height: Option<u32>,
    pub vcodec: String,
}

impl Info {
    fn from_json(v: &Value) -> Info {
        let s = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default().to_owned();
        Info {
            title: s("title"),
            uploader: s("uploader"),
            duration: v.get("duration").and_then(Value::as_f64),
            license: v.get("license").and_then(Value::as_str).filter(|l| !l.trim().is_empty()).map(str::to_owned),
            url: Some(s("webpage_url")).filter(|u| !u.is_empty()).unwrap_or_else(|| s("original_url")),
            height: v.get("height").and_then(Value::as_u64).and_then(|h| u32::try_from(h).ok()),
            vcodec: s("vcodec"),
        }
    }

    /// One line for the dialog: title, author, length.
    pub(crate) fn summary(&self) -> String {
        let mut out = self.title.clone();
        if !self.uploader.is_empty() {
            out.push_str(" — ");
            out.push_str(&self.uploader);
        }
        if let Some(d) = self.duration {
            out.push_str(" — ");
            out.push_str(&clock(d));
        }
        out
    }

    /// What reuse its licence allows, in our words.
    pub(crate) fn licence_note(&self) -> String {
        match &self.license {
            Some(l) if l.to_ascii_lowercase().contains("creative commons") => {
                format!("{l}: reuse allowed with credit; the link and the author go into the video's alternative text.")
            }
            Some(l) => format!("Licence: {l}. Check that it allows reuse."),
            None => "Standard licence: download only your own videos, or with the owner's permission (see the site's terms).".to_owned(),
        }
    }

    /// The video's alternative text: what it is and where it comes from.
    pub(crate) fn credit(&self) -> String {
        let mut out = self.title.clone();
        if !self.uploader.is_empty() {
            out.push_str(", by ");
            out.push_str(&self.uploader);
        }
        if !self.url.is_empty() {
            out.push_str(" — ");
            out.push_str(&self.url);
        }
        if let Some(l) = &self.license {
            out.push_str(" — ");
            out.push_str(l);
        }
        out
    }
}

/// `m:ss` or `h:mm:ss`.
fn clock(seconds: f64) -> String {
    let s = seconds.max(0.0).round() as u64;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

/// Reads `90`, `1:30`, `1:02:03`, `1:30.5` as seconds; empty is `None`.
pub(crate) fn parse_time(text: &str) -> Result<Option<f64>, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    let mut total = 0.0;
    let parts: Vec<&str> = text.split(':').collect();
    if parts.len() > 3 {
        return Err(format!("“{text}” is not a time: write seconds, m:ss or h:mm:ss"));
    }
    for part in parts {
        let n: f64 = part.trim().parse().map_err(|_| format!("“{text}” is not a time: write seconds, m:ss or h:mm:ss"))?;
        if !n.is_finite() || n < 0.0 {
            return Err(format!("“{text}” is not a time"));
        }
        total = total * 60.0 + n;
    }
    Ok(Some(total))
}

/// Does `url` look like a web link? (yt-dlp decides whether it reads it.)
pub(crate) fn is_link(url: &str) -> bool {
    let u = url.trim();
    (u.starts_with("https://") || u.starts_with("http://")) && u.len() > 10 && !u.contains(char::is_whitespace)
}

/// The installed programs.
#[derive(Clone, Debug)]
pub(crate) struct Tools {
    pub yt_dlp: PathBuf,
    pub ffmpeg: Option<PathBuf>,
}

#[cfg(any(test, not(target_arch = "wasm32")))]
/// Where a Mac or Linux user's command-line programs live, beyond the `PATH` an app started from
/// the Finder gets (which leaves Homebrew out).
fn search_dirs() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    for d in ["/opt/homebrew/bin", "/usr/local/bin", "/opt/local/bin", "/usr/bin"] {
        dirs.push(PathBuf::from(d));
    }
    if let Some(home) = std::env::var_os("HOME") {
        dirs.push(PathBuf::from(&home).join(".local/bin"));
    }
    dirs
}

#[cfg(not(target_arch = "wasm32"))]
fn find(program: &str) -> Option<PathBuf> {
    let names: Vec<String> = if cfg!(windows) { vec![format!("{program}.exe")] } else { vec![program.to_owned()] };
    search_dirs().into_iter().flat_map(|d| names.iter().map(move |n| d.join(n))).find(|p| p.is_file())
}

/// yt-dlp (required) and ffmpeg (for joining and cutting), or why not.
pub(crate) fn tools() -> Result<Tools, String> {
    #[cfg(target_arch = "wasm32")]
    {
        Err("online videos need the desktop app: the browser can't run yt-dlp".to_owned())
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let yt_dlp = find("yt-dlp")
            .ok_or_else(|| "yt-dlp is not installed: install it (with Homebrew: brew install yt-dlp ffmpeg), then try again".to_owned())?;
        Ok(Tools { yt_dlp, ffmpeg: find("ffmpeg") })
    }
}

#[cfg(any(test, not(target_arch = "wasm32")))]
/// yt-dlp's format choice: H.264 video with AAC sound (what every player and PowerPoint plays) up
/// to `height`, else the best single file in MP4. Without ffmpeg only single files can be used.
fn formats(height: u32, ffmpeg: bool) -> String {
    let cap = if height > 0 { format!("[height<={height}]") } else { String::new() };
    if ffmpeg { format!("bv*[vcodec^=avc1]{cap}+ba[ext=m4a]/b[ext=mp4]{cap}/bv*{cap}+ba/b{cap}/b") } else { format!("b[ext=mp4]{cap}/b{cap}/b") }
}

#[cfg(any(test, not(target_arch = "wasm32")))]
/// yt-dlp's arguments to download `req` into `dir` as `name.mp4`, printing the video's details.
pub(crate) fn download_args(req: &Request, tools: &Tools, dir: &std::path::Path, name: &str) -> Result<Vec<String>, String> {
    let mut args: Vec<String> = ["--no-playlist", "--no-warnings", "--dump-json", "--no-simulate", "--progress", "--newline", "--progress-template"]
        .map(String::from)
        .to_vec();
    args.push(format!("download:{PROGRESS} %(progress.downloaded_bytes)s %(progress.total_bytes)s %(progress.total_bytes_estimate)s"));
    args.push("-f".into());
    args.push(formats(req.height, tools.ffmpeg.is_some()));
    if let Some(ffmpeg) = &tools.ffmpeg {
        args.push("--ffmpeg-location".into());
        args.push(ffmpeg.to_string_lossy().into_owned());
        args.push("--merge-output-format".into());
        args.push("mp4".into());
    }
    if req.from.is_some() || req.to.is_some() {
        if tools.ffmpeg.is_none() {
            return Err("cutting out a part needs ffmpeg: install it (brew install ffmpeg), or download the whole video".to_owned());
        }
        let from = req.from.unwrap_or(0.0);
        let to = req.to.map_or_else(|| "inf".to_owned(), |t| format!("{t}"));
        if req.to.is_some_and(|t| t <= from) {
            return Err("the part must end after it starts".to_owned());
        }
        args.push("--download-sections".into());
        args.push(format!("*{from}-{to}"));
        args.push("--force-keyframes-at-cuts".into());
    }
    args.push("-o".into());
    args.push(dir.join(format!("{name}.%(ext)s")).to_string_lossy().into_owned());
    args.push("--".into());
    args.push(req.url.trim().to_owned());
    Ok(args)
}

#[cfg(any(test, not(target_arch = "wasm32")))]
/// The mark of yt-dlp's progress lines, as `download_args` asks for them.
const PROGRESS: &str = "DCPROGRESS";

/// The fraction a progress line of yt-dlp (`DCPROGRESS done total estimate`) or ffmpeg
/// (`out_time_us=…`, against `seconds` of output) gives.
pub(crate) fn progress_of(line: &str, seconds: Option<f64>) -> Option<f32> {
    if let Some(rest) = line.strip_prefix(PROGRESS) {
        let n: Vec<Option<f64>> = rest.split_whitespace().map(|w| w.parse::<f64>().ok()).collect();
        let done = n.first().copied().flatten()?;
        let total = n.get(1).copied().flatten().or_else(|| n.get(2).copied().flatten()).filter(|t| *t > 0.0)?;
        return Some((done / total).clamp(0.0, 1.0) as f32);
    }
    let us = line.strip_prefix("out_time_us=").or_else(|| line.strip_prefix("out_time_ms="))?.trim().parse::<f64>().ok()?;
    let seconds = seconds.filter(|s| *s > 0.0)?;
    Some((us / 1_000_000.0 / seconds).clamp(0.0, 1.0) as f32)
}

/// A file name from a title: no path separators or control characters, not too long.
pub(crate) fn file_name(title: &str) -> String {
    let clean: String = title.chars().map(|c| if c.is_control() || "/\\:*?\"<>|".contains(c) { ' ' } else { c }).collect();
    let clean = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    let clean: String = clean.chars().take(80).collect();
    if clean.is_empty() { "Online video".to_owned() } else { clean }
}

/// Does the downloaded video (`info`) need ffmpeg: asked to compress, larger than the chosen
/// height, or not H.264?
pub(crate) fn needs_encoding(req: &Request, info: &Info) -> bool {
    let codec = info.vcodec.to_ascii_lowercase();
    let h264 = codec.starts_with("avc") || codec.starts_with("h264");
    req.compress != Compress::None || (req.height > 0 && info.height.is_some_and(|h| h > req.height)) || (!codec.is_empty() && !h264)
}

/// ffmpeg's arguments to re-encode `input` into `output`: H.264 and AAC, no taller than `height`
/// (0: as tall as it is), at `compress`'s quality, ready to play before it is all read.
#[cfg(any(test, not(target_arch = "wasm32")))]
pub(crate) fn encode_args(input: &std::path::Path, output: &std::path::Path, height: u32, compress: Compress) -> Vec<String> {
    let mut args: Vec<String> = ["-y", "-loglevel", "error", "-i"].map(String::from).to_vec();
    args.push(input.to_string_lossy().into_owned());
    if height > 0 {
        // Never up: a smaller original keeps its size. An even width keeps x264 happy.
        args.push("-vf".into());
        args.push(format!("scale=-2:min(ih\\,{height})"));
    }
    for a in ["-c:v", "libx264", "-preset", "medium", "-crf"] {
        args.push(a.into());
    }
    args.push(compress.crf().to_string());
    for a in ["-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "128k", "-movflags", "+faststart", "-progress", "pipe:1", "-nostats"] {
        args.push(a.into());
    }
    args.push(output.to_string_lossy().into_owned());
    args
}

/// Where a background job is.
#[derive(Clone, Debug, Default)]
pub(crate) enum Stage {
    #[default]
    Idle,
    Checking(String),
    Checked(String, Result<Info, String>),
    Downloading(String),
    /// ffmpeg re-encoding the download.
    Converting(String),
    /// Ready to insert; `note` says what did not go as asked.
    Downloaded {
        path: PathBuf,
        dir: PathBuf,
        info: Info,
        note: Option<String>,
    },
    /// The reason, and whether the status bar has shown it.
    Failed {
        error: String,
        reported: bool,
    },
    /// Inserted as shape `id`.
    Done {
        id: u64,
        title: String,
    },
}

impl Stage {
    fn json(&self) -> Value {
        match self {
            Stage::Idle => json!({"state": "idle"}),
            Stage::Checking(url) => json!({"state": "checking", "url": url}),
            Stage::Checked(url, Ok(info)) => {
                json!({"state": "checked", "url": url, "title": info.title, "licence": info.license, "duration": info.duration})
            }
            Stage::Checked(url, Err(e)) => json!({"state": "checked", "url": url, "error": e}),
            Stage::Downloading(url) => json!({"state": "downloading", "url": url}),
            Stage::Converting(url) => json!({"state": "converting", "url": url}),
            Stage::Downloaded { info, .. } => json!({"state": "inserting", "title": info.title}),
            Stage::Failed { error, .. } => json!({"state": "failed", "error": error}),
            Stage::Done { id, title } => json!({"state": "done", "id": id, "title": title}),
        }
    }
}

/// The online-video jobs of the window: a check of the link the dialog shows, and a download.
#[derive(Clone, Default)]
pub(crate) struct Jobs {
    pub check: Arc<Mutex<Stage>>,
    pub download: Arc<Mutex<Stage>>,
    /// How far the current download or conversion is (0–1), when the program says.
    pub progress: Arc<Mutex<Option<f32>>>,
    /// Set to stop the download (the running program is killed).
    pub cancel: Arc<std::sync::atomic::AtomicBool>,
    /// The percentage the status bar shows last.
    pub shown: Arc<Mutex<Option<u32>>>,
    /// The window to wake when a job ends.
    pub ctx: Option<egui::Context>,
}

fn set(slot: &Arc<Mutex<Stage>>, stage: Stage) {
    if let Ok(mut s) = slot.lock() {
        *s = stage;
    }
}

pub(crate) fn get(slot: &Arc<Mutex<Stage>>) -> Stage {
    slot.lock().map(|s| s.clone()).unwrap_or_default()
}

#[cfg(not(target_arch = "wasm32"))]
fn run(tools: &Tools, args: &[String]) -> Result<String, String> {
    run_program(&tools.yt_dlp, args)
}

/// Runs `program`, handing each line it prints to `line` as it comes, and kills it when `cancel`
/// is set. Its other output lines, or the last error line it printed.
#[cfg(not(target_arch = "wasm32"))]
fn run_watched(
    program: &std::path::Path,
    args: &[String],
    cancel: &std::sync::atomic::AtomicBool,
    mut line: impl FnMut(&str),
) -> Result<String, String> {
    use std::io::{BufRead as _, Read as _};
    use std::process::Stdio;
    use std::sync::atomic::Ordering;
    let name = program.file_name().map_or_else(|| "the program".to_owned(), |n| n.to_string_lossy().into_owned());
    let mut child = std::process::Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("{name} could not start: {e}"))?;
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    let out = child.stdout.take().map(|stdout| {
        std::thread::spawn(move || {
            for l in std::io::BufReader::new(stdout).lines().map_while(Result::ok) {
                if tx.send(l).is_err() {
                    break;
                }
            }
        })
    });
    let err = child.stderr.take().map(|mut stderr| {
        std::thread::spawn(move || {
            let mut text = String::new();
            let _ = stderr.read_to_string(&mut text);
            text
        })
    });
    let mut kept = String::new();
    let mut take = |l: String, kept: &mut String| {
        line(&l);
        if !l.starts_with(PROGRESS) && !l.contains('=') || l.starts_with('{') {
            kept.push_str(&l);
            kept.push('\n');
        }
    };
    let status = loop {
        while let Ok(l) = rx.try_recv() {
            take(l, &mut kept);
        }
        if cancel.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            return Err("cancelled".to_owned());
        }
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(100)),
            Err(e) => return Err(format!("{name}: {e}")),
        }
    };
    if let Some(t) = out {
        let _ = t.join();
    }
    while let Ok(l) = rx.try_recv() {
        take(l, &mut kept);
    }
    if !status.success() {
        let err = err.and_then(|t| t.join().ok()).unwrap_or_default();
        let last = err.lines().rev().find(|l| l.contains("ERROR")).or_else(|| err.lines().rev().find(|l| !l.trim().is_empty())).unwrap_or("failed");
        return Err(last.trim().trim_start_matches("ERROR:").trim().to_owned());
    }
    Ok(kept)
}

/// Runs `program` with `args`: its output, or the last error line it printed.
#[cfg(not(target_arch = "wasm32"))]
fn run_program(program: &std::path::Path, args: &[String]) -> Result<String, String> {
    let name = program.file_name().map_or_else(|| "the program".to_owned(), |n| n.to_string_lossy().into_owned());
    let out = std::process::Command::new(program)
        .args(args)
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|e| format!("{name} could not start: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let line = err.lines().rev().find(|l| l.contains("ERROR")).or_else(|| err.lines().rev().find(|l| !l.trim().is_empty())).unwrap_or("failed");
        return Err(line.trim().trim_start_matches("ERROR:").trim().to_owned());
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

impl Jobs {
    /// Starts checking `url` in the background (title, length, licence).
    pub(crate) fn check(&self, url: &str) {
        let ctx = self.ctx.clone();
        let url = url.trim().to_owned();
        set(&self.check, Stage::Checking(url.clone()));
        #[cfg(not(target_arch = "wasm32"))]
        {
            let slot = self.check.clone();
            std::thread::spawn(move || {
                let result = tools().and_then(|t| {
                    let args: Vec<String> = ["--no-playlist", "--no-warnings", "-J", "--", url.as_str()].map(String::from).to_vec();
                    run(&t, &args)
                });
                let result =
                    result.and_then(|out| serde_json::from_str::<Value>(&out).map_err(|e| format!("yt-dlp's answer could not be read: {e}")));
                // Only the latest check counts.
                if let Ok(mut s) = slot.lock()
                    && matches!(&*s, Stage::Checking(u) if *u == url)
                {
                    *s = Stage::Checked(url, result.map(|v| Info::from_json(&v)));
                }
                if let Some(ctx) = ctx {
                    ctx.request_repaint();
                }
            });
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = ctx;
            set(&self.check, Stage::Checked(url, tools().map(|_| Info::default())));
        }
    }

    /// Starts downloading `req`; the window's pass inserts the file when it is there.
    pub(crate) fn download(&self, req: Request) -> Result<(), String> {
        let ctx = self.ctx.clone();
        if matches!(get(&self.download), Stage::Downloading(_) | Stage::Converting(_) | Stage::Downloaded { .. }) {
            return Err("a video is already being downloaded".to_owned());
        }
        if !is_link(&req.url) {
            return Err("paste a web link (https://…) to the video".to_owned());
        }
        let tools = tools()?;
        #[cfg(target_arch = "wasm32")]
        {
            let _ = (ctx, tools);
            Err("online videos need the desktop app".to_owned())
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            static COUNT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
            let n = COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!("deckcraft-online-video-{}-{n}", std::process::id()));
            std::fs::create_dir_all(&dir).map_err(|e| format!("no room for the download: {e}"))?;
            // The file is named after the video; the title is known once yt-dlp answers, so it
            // downloads under a fixed name and is renamed after.
            let args = download_args(&req, &tools, &dir, "video")?;
            set(&self.download, Stage::Downloading(req.url.clone()));
            let slot = self.download.clone();
            let progress = self.progress.clone();
            let cancel = self.cancel.clone();
            cancel.store(false, std::sync::atomic::Ordering::Relaxed);
            if let Ok(mut p) = progress.lock() {
                *p = None;
            }
            std::thread::spawn(move || {
                // The site sometimes refuses a stream half-way (ffmpeg then fails): one more try
                // from a clean folder before giving up.
                let report = |fraction: Option<f32>| {
                    if let (Some(f), Ok(mut p)) = (fraction, progress.lock()) {
                        *p = Some(f);
                    }
                };
                let watch = |l: &str| report(progress_of(l, None));
                let mut result = run_watched(&tools.yt_dlp, &args, &cancel, watch);
                if result.as_ref().is_err_and(|e| e != "cancelled") {
                    if let Ok(rd) = std::fs::read_dir(&dir) {
                        for e in rd.flatten() {
                            let _ = std::fs::remove_file(e.path());
                        }
                    }
                    result = run_watched(&tools.yt_dlp, &args, &cancel, watch);
                }
                let stage = match result {
                    Err(e) => {
                        let _ = std::fs::remove_dir_all(&dir);
                        Stage::Failed { error: e, reported: false }
                    }
                    Ok(out) => {
                        let info = out.lines().find_map(|l| serde_json::from_str::<Value>(l).ok()).map(|v| Info::from_json(&v)).unwrap_or_default();
                        let file = std::fs::read_dir(&dir).ok().and_then(|rd| {
                            rd.flatten()
                                .map(|e| e.path())
                                .find(|p| p.file_stem().is_some_and(|s| s == "video") && p.extension().is_some_and(|e| e != "part"))
                        });
                        match file {
                            Some(file) => {
                                let mut note = None;
                                let mut file = file;
                                match (&tools.ffmpeg, needs_encoding(&req, &info)) {
                                    (Some(ffmpeg), true) => {
                                        set(&slot, Stage::Converting(req.url.clone()));
                                        if let Some(ctx) = &ctx {
                                            ctx.request_repaint();
                                        }
                                        let out = dir.join("encoded.mp4");
                                        if let Ok(mut p) = progress.lock() {
                                            *p = None;
                                        }
                                        // The length of what was downloaded: the part, else the video.
                                        let seconds = match (req.from, req.to) {
                                            (Some(a), Some(b)) => Some(b - a),
                                            (None, Some(b)) => Some(b),
                                            (Some(a), None) => info.duration.map(|d| d - a),
                                            (None, None) => info.duration,
                                        };
                                        let watch = |l: &str| report(progress_of(l, seconds));
                                        match run_watched(ffmpeg, &encode_args(&file, &out, req.height, req.compress), &cancel, watch) {
                                            Ok(_) => {
                                                let _ = std::fs::remove_file(&file);
                                                file = out;
                                            }
                                            Err(e) if e == "cancelled" => note = Some("cancelled".to_owned()),
                                            Err(e) => note = Some(format!("re-encoding failed ({e}); the video is as downloaded")),
                                        }
                                    }
                                    (None, true) => note = Some("not re-encoded: ffmpeg is not installed".to_owned()),
                                    _ => {}
                                }
                                if note.as_deref() == Some("cancelled") {
                                    let _ = std::fs::remove_dir_all(&dir);
                                    set(&slot, Stage::Failed { error: "cancelled".to_owned(), reported: false });
                                    if let Some(ctx) = ctx {
                                        ctx.request_repaint();
                                    }
                                    return;
                                }
                                let ext = file.extension().map(|e| e.to_string_lossy().into_owned()).unwrap_or_else(|| "mp4".into());
                                let named = dir.join(format!("{}.{ext}", file_name(&info.title)));
                                let path = if std::fs::rename(&file, &named).is_ok() { named } else { file };
                                Stage::Downloaded { path, dir, info, note }
                            }
                            None => {
                                let _ = std::fs::remove_dir_all(&dir);
                                Stage::Failed { error: "yt-dlp finished but wrote no video".to_owned(), reported: false }
                            }
                        }
                    }
                };
                set(&slot, stage);
                if let Some(ctx) = ctx {
                    ctx.request_repaint();
                }
            });
            Ok(())
        }
    }
}

impl Jobs {
    /// Stops the download or conversion under way; `false` when there is none.
    pub(crate) fn cancel_download(&self) -> bool {
        let busy = matches!(get(&self.download), Stage::Downloading(_) | Stage::Converting(_));
        if busy {
            self.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        busy
    }

    /// The current fraction done, if known.
    pub(crate) fn fraction(&self) -> Option<f32> {
        self.progress.lock().ok().and_then(|p| *p)
    }
}

/// Inserts a finished download into the active presentation; reports progress and failures in
/// the status bar.
pub(crate) fn pump(app: &mut crate::SlideApp) {
    let stage = get(&app.online_video.download);
    if let Stage::Downloading(_) | Stage::Converting(_) = &stage {
        // Progress comes from another thread: look again shortly.
        if let Some(ctx) = &app.online_video.ctx {
            ctx.request_repaint_after(std::time::Duration::from_millis(300));
        }
        let percent = app.online_video.fraction().map(|f| (f * 100.0).round() as u32);
        let changed = app.online_video.shown.lock().map(|mut s| std::mem::replace(&mut *s, percent) != percent).unwrap_or(false);
        if changed {
            let what = if matches!(stage, Stage::Converting(_)) { "Converting the video" } else { "Downloading the video" };
            app.set_status(match percent {
                Some(p) => format!("{what}… {p}%"),
                None => format!("{what}…"),
            });
        }
    }
    match stage {
        Stage::Downloaded { path, dir, info, note } => {
            #[cfg(not(target_arch = "wasm32"))]
            let bytes = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
            #[cfg(target_arch = "wasm32")]
            let bytes = 0u64;
            let result = app.run("insert.video", json!({"path": path.to_string_lossy()}));
            #[cfg(not(target_arch = "wasm32"))]
            let _ = std::fs::remove_dir_all(&dir);
            #[cfg(target_arch = "wasm32")]
            let _ = dir;
            let next = match result {
                Ok(r) => {
                    let id = r.get("id").and_then(Value::as_u64).unwrap_or(0);
                    let _ = app.run("shape.altText", json!({"text": info.credit(), "ids": [id]}));
                    let (w, h) = (r.get("width").and_then(Value::as_u64).unwrap_or(0), r.get("height").and_then(Value::as_u64).unwrap_or(0));
                    let mut status = format!("Inserted “{}” ({w}×{h}, {:.1} MB)", info.title, bytes as f64 / 1_000_000.0);
                    if let Some(note) = &note {
                        status.push_str(": ");
                        status.push_str(note);
                    }
                    app.set_status(status);
                    Stage::Done { id, title: info.title }
                }
                Err(e) => Stage::Failed { error: e, reported: false },
            };
            set(&app.online_video.download, next);
        }
        Stage::Failed { error, reported: false } => {
            app.set_status(format!("Online video: {error}"));
            // Shown once; the state keeps the reason for automation.
            set(&app.online_video.download, Stage::Failed { error, reported: true });
        }
        _ => {}
    }
}

/// `app.insertOnlineVideo`: with a link, downloads it at once; without, opens the dialog.
pub(crate) fn command(app: &mut crate::SlideApp, p: &Value) -> Result<Value, String> {
    if app.session.active().is_none() {
        return Err("open a presentation first".into());
    }
    let Some(url) = p.get("url").and_then(Value::as_str) else {
        app.open_dialog("onlineVideo", json!({}));
        return Ok(json!({"dialog": true}));
    };
    let time = |k: &str| match p.get(k) {
        Some(Value::Number(n)) => Ok(n.as_f64()),
        Some(Value::String(s)) => parse_time(s),
        _ => Ok(None),
    };
    let req = Request {
        url: url.to_owned(),
        from: time("from")?,
        to: time("to")?,
        height: p.get("height").and_then(Value::as_u64).map_or(720, |h| h as u32),
        compress: Compress::parse(p.get("compress").and_then(Value::as_str).unwrap_or(""))?,
    };
    app.online_video.download(req)?;
    Ok(json!({"started": true}))
}

/// `app.onlineVideoCancel`: stops the download under way.
pub(crate) fn cancel(app: &crate::SlideApp) -> Result<Value, String> {
    if app.online_video.cancel_download() { Ok(json!({"cancelled": true})) } else { Err("no video is being downloaded".into()) }
}

/// `app.onlineVideoStatus`: where the check and the download are.
pub(crate) fn status(app: &crate::SlideApp) -> Value {
    let mut download = get(&app.online_video.download).json();
    if let (Some(f), Some("downloading" | "converting")) = (app.online_video.fraction(), download.get("state").and_then(Value::as_str)) {
        download["progress"] = json!(f);
    }
    json!({"check": get(&app.online_video.check).json(), "download": download})
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tools(ffmpeg: bool) -> Tools {
        Tools { yt_dlp: "yt-dlp".into(), ffmpeg: ffmpeg.then(|| "ffmpeg".into()) }
    }

    fn req(from: Option<f64>, to: Option<f64>) -> Request {
        Request { url: "https://example.org/v".into(), from, to, height: 720, compress: Compress::None }
    }

    #[test]
    fn a_download_is_re_encoded_only_when_it_has_to_be() {
        let info = |height, vcodec: &str| Info { height: Some(height), vcodec: vcodec.into(), ..Default::default() };
        let r = req(None, None);
        assert!(!needs_encoding(&r, &info(720, "avc1.64001F")), "the asked-for size in H.264 stays as it is");
        assert!(needs_encoding(&r, &info(1080, "avc1.64002A")), "larger than asked");
        assert!(needs_encoding(&r, &info(720, "vp9")), "not H.264");
        assert!(needs_encoding(&Request { compress: Compress::Strong, ..r.clone() }, &info(480, "avc1")), "asked to compress");
    }

    #[test]
    fn encoding_scales_down_never_up_and_compresses_as_asked() {
        let (i, o) = (std::path::Path::new("/t/in.mp4"), std::path::Path::new("/t/out.mp4"));
        let args = encode_args(i, o, 480, Compress::Strong);
        assert!(args.iter().any(|a| a.contains("min(ih") && a.contains("480")));
        let crf = |a: &[String]| a.windows(2).find(|w| w[0] == "-crf").map(|w| w[1].parse::<u8>().unwrap()).unwrap();
        assert!(crf(&args) > crf(&encode_args(i, o, 480, Compress::Standard)), "strong compresses more");
        assert!(!encode_args(i, o, 0, Compress::Standard).iter().any(|a| a == "-vf"), "best quality keeps the size");
        assert_eq!(args.last().map(String::as_str), Some("/t/out.mp4"));
    }

    #[test]
    fn progress_reads_both_programs() {
        assert_eq!(progress_of("DCPROGRESS 50 200 NA", None), Some(0.25));
        assert_eq!(progress_of("DCPROGRESS 50 NA 100", None), Some(0.5), "the estimate stands in for an unknown total");
        assert_eq!(progress_of("out_time_us=5000000", Some(10.0)), Some(0.5));
        assert_eq!(progress_of("out_time_us=5000000", None), None);
        assert_eq!(progress_of("frame=12", Some(10.0)), None);
    }

    #[test]
    fn times_read_as_people_write_them() {
        assert_eq!(parse_time("90"), Ok(Some(90.0)));
        assert_eq!(parse_time("1:30"), Ok(Some(90.0)));
        assert_eq!(parse_time("1:02:03"), Ok(Some(3723.0)));
        assert_eq!(parse_time(" "), Ok(None));
        assert!(parse_time("1:x").is_err() && parse_time("-3").is_err() && parse_time("1:2:3:4").is_err());
    }

    #[test]
    fn a_part_is_cut_only_with_ffmpeg_and_only_forwards() {
        let dir = std::path::Path::new("/tmp/x");
        let args = download_args(&req(Some(10.0), Some(20.0)), &tools(true), dir, "video").unwrap();
        assert!(args.windows(2).any(|w| w[0] == "--download-sections" && w[1] == "*10-20"));
        assert!(download_args(&req(Some(10.0), None), &tools(false), dir, "video").is_err());
        assert!(download_args(&req(Some(20.0), Some(10.0)), &tools(true), dir, "video").is_err());
        let whole = download_args(&req(None, None), &tools(false), dir, "video").unwrap();
        assert!(!whole.iter().any(|a| a == "--download-sections"));
    }

    #[test]
    fn the_link_comes_last_after_a_separator() {
        // A link that starts with a dash must not be read as an option.
        let args =
            download_args(&Request { url: "https://x.org/--exec".into(), ..req(None, None) }, &tools(true), std::path::Path::new("/t"), "v").unwrap();
        let n = args.len();
        assert_eq!(args[n - 2], "--");
        assert_eq!(args[n - 1], "https://x.org/--exec");
    }

    #[test]
    fn titles_become_safe_file_names() {
        assert_eq!(file_name("A/B: C?"), "A B C");
        assert_eq!(file_name("  "), "Online video");
        assert!(file_name(&"x".repeat(300)).chars().count() <= 80);
    }

    #[test]
    fn the_credit_names_the_source() {
        let info = Info {
            title: "Big Buck Bunny".into(),
            uploader: "Blender".into(),
            url: "https://www.youtube.com/watch?v=aqz-KE-bpKQ".into(),
            license: Some("Creative Commons Attribution license (reuse allowed)".into()),
            duration: Some(635.0),
            ..Default::default()
        };
        let credit = info.credit();
        assert!(credit.contains("Blender") && credit.contains("watch?v=") && credit.contains("Creative Commons"));
        assert!(info.licence_note().contains("credit"));
        assert!(Info { license: None, ..info.clone() }.licence_note().contains("permission"));
        assert!(info.summary().contains("10:35"));
    }
}
