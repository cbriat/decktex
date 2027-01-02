//! Recorded narration: a slide's spoken commentary, kept as an audio clip on the slide that starts
//! with it and hides while it is not playing, which the slide's tag names ([`deckcraft_model::NARRATION_TAG`]). The app records
//! a take per slide during a rehearsal and hands each one here; the show plays them unless the
//! presentation is set to show without narration.

use std::sync::Arc;

use deckcraft_geom::Xfrm;
use deckcraft_model::{MediaClip, Shape, ShapeId, ShapeKind, Slide};
use serde_json::{Value, json};

use super::{CommandSpec, NO_ID_SPACE, bad, base64_decode, cmd, has_doc, has_slide, opt_usize_param, str_param};
use crate::{Result, Session};

/// The side of the narration's sound icon, in points (it shows in editing, hidden in the show).
const ICON: f64 = 32.0;
/// Its distance from the slide's bottom right corner.
const MARGIN: f64 = 8.0;

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "slide.narration",
            "Slide Narration",
            ["Slide Show", "Rehearse"],
            None,
            "{data: base64 audio (WAV, as the recorder writes it), index?: slide (default the current one)} → {id, durationMs}: make the audio slide `index`'s narration, in place of the one it had: a clip that starts with the slide and hides while it is not playing",
            has_slide,
            set
        ),
        cmd!(
            "slide.clearNarration",
            "Clear Narration",
            ["Slide Show", "Rehearse"],
            None,
            "{indices?: [slide index] (default every slide)} → {removed}: remove the recorded narration of these slides",
            has_doc,
            clear
        ),
    ]
}

fn set(s: &mut Session, p: &Value) -> Result<Value> {
    let cmd = "slide.narration";
    let data = str_param(p, "data").ok_or_else(|| bad(cmd, "`data` (base64 audio) is required"))?;
    let bytes = base64_decode(data).ok_or_else(|| bad(cmd, "invalid base64 `data`"))?;
    let bytes = Arc::new(bytes);
    let info = deckcraft_media::probe(&bytes).map_err(|e| bad(cmd, format!("the narration is not audio DeckTeX can read ({e})")))?;
    if info.audio.is_none() || info.video.is_some() {
        return Err(bad(cmd, "the narration must be audio alone"));
    }
    let duration_ms = info.duration_ms.min(u64::from(u32::MAX)) as u32;
    let index = match opt_usize_param(p, "index", cmd)? {
        Some(i) => i,
        None => s.doc()?.selection.slide,
    };
    let ct = match deckcraft_media::Container::sniff(&bytes) {
        deckcraft_media::Container::Wav => "audio/wav",
        _ => return Err(bad(cmd, "the narration must be a WAV file")),
    };
    let bytes = Arc::try_unwrap(bytes).unwrap_or_else(|a| (*a).clone());
    s.edit(|doc, _| {
        if index >= doc.slides.len() {
            return Err(bad(cmd, format!("no slide {index}")));
        }
        let size = doc.slide_size;
        let number = index + 1;
        let media = doc.add_media(&format!("narration-{number}.wav"), ct, bytes).ok_or_else(|| bad(cmd, NO_ID_SPACE))?;
        let id = ShapeId(doc.alloc_id().ok_or_else(|| bad(cmd, NO_ID_SPACE))?);
        let clip = MediaClip { media, volume: 1.0, autoplay: true, hide_while_not_playing: true, duration_ms, ..Default::default() };
        let shape = Shape {
            id,
            name: format!("Narration {number}"),
            descr: format!("Narration of slide {number}"),
            xfrm: Some(Xfrm::new(size.width - ICON - MARGIN, size.height - ICON - MARGIN, ICON, ICON)),
            kind: ShapeKind::Media(clip),
            ..Default::default()
        };
        let slide = doc.slides.get_mut(index).ok_or_else(|| bad(cmd, format!("no slide {index}")))?;
        let slide = Arc::make_mut(slide);
        remove_narration(slide);
        // The name is the mark: keep it the slide's only shape of that name.
        let name = free_name(slide, &shape.name);
        slide.set_narration(Some(&name));
        slide.shapes.push(Shape { name, ..shape });
        Ok(json!({"id": id.0, "durationMs": duration_ms}))
    })
}

fn clear(s: &mut Session, p: &Value) -> Result<Value> {
    let count = s.doc()?.doc.slides.len();
    let indices: Vec<usize> = match p.get("indices").and_then(Value::as_array) {
        Some(list) => list.iter().filter_map(Value::as_u64).filter_map(|i| usize::try_from(i).ok()).filter(|i| *i < count).collect(),
        None => (0..count).collect(),
    };
    let has = |doc: &deckcraft_model::Presentation, i: usize| doc.slides.get(i).is_some_and(|sl| sl.narration().is_some());
    let doc = &s.doc()?.doc;
    if !indices.iter().any(|i| has(doc, *i)) {
        return Ok(json!({"removed": 0}));
    }
    s.edit(|doc, sel| {
        let mut removed = 0;
        for i in indices {
            if !has(doc, i) {
                continue;
            }
            if let Some(slide) = doc.slides.get_mut(i) {
                removed += usize::from(remove_narration(Arc::make_mut(slide)));
            }
        }
        // A removed clip can no longer be selected.
        let ids: Vec<ShapeId> = doc.slides.iter().flat_map(|sl| sl.shapes.iter().map(|sh| sh.id)).collect();
        sel.shapes.retain(|id| ids.contains(id));
        Ok(json!({"removed": removed}))
    })
}

/// Take the slide's narration clip and its mark away; whether it had one.
fn remove_narration(slide: &mut Slide) -> bool {
    let id = slide.narration();
    slide.set_narration(None);
    let Some(id) = id else { return false };
    slide.shapes.retain(|sh| sh.id != id);
    true
}

/// `base`, or `base (2)`, `base (3)`… when a shape of the slide already has that name.
fn free_name(slide: &Slide, base: &str) -> String {
    let taken = |n: &str| slide.shapes.iter().any(|sh| sh.name == n);
    if !taken(base) {
        return base.to_owned();
    }
    (2..).map(|k| format!("{base} ({k})")).find(|n| !taken(n)).unwrap_or_else(|| base.to_owned())
}

#[cfg(test)]
mod tests {
    use crate::Session;
    use serde_json::json;

    /// Half a second of a quiet tone as 16-bit PCM WAV, mono.
    fn wav(rate: u32) -> Vec<u8> {
        let samples: Vec<i16> = (0..rate / 2).map(|i| ((i as f32 * 0.05).sin() * 3000.0) as i16).collect();
        let data_len = (samples.len() * 2) as u32;
        let mut v = Vec::new();
        v.extend_from_slice(b"RIFF");
        v.extend_from_slice(&(36 + data_len).to_le_bytes());
        v.extend_from_slice(b"WAVEfmt ");
        v.extend_from_slice(&16u32.to_le_bytes());
        v.extend_from_slice(&1u16.to_le_bytes());
        v.extend_from_slice(&1u16.to_le_bytes());
        v.extend_from_slice(&rate.to_le_bytes());
        v.extend_from_slice(&(rate * 2).to_le_bytes());
        v.extend_from_slice(&2u16.to_le_bytes());
        v.extend_from_slice(&16u16.to_le_bytes());
        v.extend_from_slice(b"data");
        v.extend_from_slice(&data_len.to_le_bytes());
        for x in samples {
            v.extend_from_slice(&x.to_le_bytes());
        }
        v
    }

    fn narrations(s: &Session, slide: usize) -> usize {
        let sl = &s.doc().unwrap().doc.slides[slide];
        let clips = sl.shapes.iter().filter(|sh| matches!(&sh.kind, deckcraft_model::ShapeKind::Media(_))).count();
        assert!(clips >= usize::from(sl.narration().is_some()), "the mark names a clip on the slide");
        clips
    }

    #[test]
    fn a_slide_keeps_one_narration_that_survives_powerpoint_and_can_be_cleared() {
        let mut s = Session::with_new();
        s.execute("slide.new", &json!({"layout": "blank"})).unwrap();
        let data = crate::cmd::base64_encode(&wav(24_000));
        let r = s.execute("slide.narration", &json!({"index": 1, "data": data})).unwrap();
        assert!(r["durationMs"].as_u64().unwrap() > 0, "the take's length is known: {r}");
        s.execute("slide.narration", &json!({"index": 1, "data": data})).unwrap();
        assert_eq!(narrations(&s, 1), 1, "a new take replaces the slide's narration");
        assert_eq!(narrations(&s, 0), 0, "other slides keep theirs");
        {
            let doc = &s.doc().unwrap().doc;
            let id = doc.slides[1].narration().unwrap();
            let sh = doc.slides[1].shape(id).unwrap();
            let deckcraft_model::ShapeKind::Media(clip) = &sh.kind else { panic!("{:?}", sh.kind) };
            assert!(clip.autoplay && clip.hide_while_not_playing && !clip.video, "starts with the slide, hidden: {clip:?}");
            let x = sh.xfrm.unwrap();
            assert!(x.x + x.w <= doc.slide_size.width && x.y + x.h <= doc.slide_size.height, "its icon is on the slide: {x:?}");
        }
        let pptx = crate::cmd::file::save_bytes(&s.doc().unwrap().doc, "pptx").unwrap();
        let back = deckcraft_pptx::import(&pptx).unwrap();
        let id = back.slides[1].narration().expect("the mark survives a PowerPoint file");
        assert!(matches!(&back.slides[1].shape(id).unwrap().kind, deckcraft_model::ShapeKind::Media(m) if m.autoplay && m.hide_while_not_playing));

        assert!(s.execute("slide.narration", &json!({"index": 0, "data": "AAAA"})).is_err(), "what is not audio is refused");
        let r = s.execute("slide.clearNarration", &json!({"indices": [0]})).unwrap();
        assert_eq!(r["removed"], 0);
        let r = s.execute("slide.clearNarration", &json!({})).unwrap();
        assert_eq!(r["removed"], 1);
        assert_eq!(narrations(&s, 1), 0);
        s.execute("edit.undo", &json!({})).unwrap();
        assert_eq!(narrations(&s, 1), 1, "clearing is undone");
    }
}
