//! Online videos: a link to YouTube (or another site yt-dlp reads) becomes an embedded video.
//!
//! DeckCraft does not ship a downloader: it runs the user's own `yt-dlp` (and `ffmpeg`, which
//! yt-dlp needs to join video and sound and to cut a part out) in the background, then inserts the
//! file it wrote as any video file is inserted. The link, the author and the licence go into the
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
    /// The highest picture height to download (480, 720, 1080; 0: the best there is).
    pub height: u32,
}

/// What the site says about a video.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Info {
    pub title: String,
    pub uploader: String,
    pub duration: Option<f64>,
    pub license: Option<String>,
    pub url: String,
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
    let mut args: Vec<String> = ["--no-playlist", "--no-warnings", "--no-progress", "--dump-json", "--no-simulate"].map(String::from).to_vec();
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
/// A file name from a title: no path separators or control characters, not too long.
pub(crate) fn file_name(title: &str) -> String {
    let clean: String = title.chars().map(|c| if c.is_control() || "/\\:*?\"<>|".contains(c) { ' ' } else { c }).collect();
    let clean = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    let clean: String = clean.chars().take(80).collect();
    if clean.is_empty() { "Online video".to_owned() } else { clean }
}

/// Where a background job is.
#[derive(Clone, Debug, Default)]
pub(crate) enum Stage {
    #[default]
    Idle,
    Checking(String),
    Checked(String, Result<Info, String>),
    Downloading(String),
    Downloaded {
        path: PathBuf,
        dir: PathBuf,
        info: Info,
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
    let out = std::process::Command::new(&tools.yt_dlp)
        .args(args)
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|e| format!("yt-dlp could not start: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let line = err.lines().rev().find(|l| l.contains("ERROR")).or_else(|| err.lines().last()).unwrap_or("yt-dlp failed");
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
        if matches!(get(&self.download), Stage::Downloading(_) | Stage::Downloaded { .. }) {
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
            std::thread::spawn(move || {
                // The site sometimes refuses a stream half-way (ffmpeg then fails): one more try
                // from a clean folder before giving up.
                let mut result = run(&tools, &args);
                if result.is_err() {
                    if let Ok(rd) = std::fs::read_dir(&dir) {
                        for e in rd.flatten() {
                            let _ = std::fs::remove_file(e.path());
                        }
                    }
                    result = run(&tools, &args);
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
                                let ext = file.extension().map(|e| e.to_string_lossy().into_owned()).unwrap_or_else(|| "mp4".into());
                                let named = dir.join(format!("{}.{ext}", file_name(&info.title)));
                                let path = if std::fs::rename(&file, &named).is_ok() { named } else { file };
                                Stage::Downloaded { path, dir, info }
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

/// Inserts a finished download into the active presentation; reports failures in the status bar.
pub(crate) fn pump(app: &mut crate::SlideApp) {
    let stage = get(&app.online_video.download);
    match stage {
        Stage::Downloaded { path, dir, info } => {
            let result = app.run("insert.video", json!({"path": path.to_string_lossy()}));
            #[cfg(not(target_arch = "wasm32"))]
            let _ = std::fs::remove_dir_all(&dir);
            #[cfg(target_arch = "wasm32")]
            let _ = dir;
            let next = match result {
                Ok(r) => {
                    let id = r.get("id").and_then(Value::as_u64).unwrap_or(0);
                    let _ = app.run("shape.altText", json!({"text": info.credit(), "ids": [id]}));
                    app.set_status(format!("Inserted “{}”", info.title));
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
    };
    app.online_video.download(req)?;
    Ok(json!({"started": true}))
}

/// `app.onlineVideoStatus`: where the check and the download are.
pub(crate) fn status(app: &crate::SlideApp) -> Value {
    json!({"check": get(&app.online_video.check).json(), "download": get(&app.online_video.download).json()})
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tools(ffmpeg: bool) -> Tools {
        Tools { yt_dlp: "yt-dlp".into(), ffmpeg: ffmpeg.then(|| "ffmpeg".into()) }
    }

    fn req(from: Option<f64>, to: Option<f64>) -> Request {
        Request { url: "https://example.org/v".into(), from, to, height: 720 }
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
        };
        let credit = info.credit();
        assert!(credit.contains("Blender") && credit.contains("watch?v=") && credit.contains("Creative Commons"));
        assert!(info.licence_note().contains("credit"));
        assert!(Info { license: None, ..info.clone() }.licence_note().contains("permission"));
        assert!(info.summary().contains("10:35"));
    }
}
