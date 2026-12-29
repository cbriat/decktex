//! Overlays as beamer has them: a `\pause` before a shape or paragraph, and overlay
//! specifications (`<2->`, `<1-3>`, `<+->`) saying on which steps of the slide it shows.
//!
//! A slide's steps are worked out from its marks in reading order (shapes in z-order, then their
//! paragraphs) with beamer's counter: it starts at 1; a pause adds one and what follows shows from
//! that step on; `+` in a specification stands for the counter, which then goes up by one; `.`
//! stands for the value `+` gave last. The slide show plays each step after the first as a click:
//! [`show_animations`] gives the instant appear and disappear effects that do it, ahead of the
//! slide's own animations. Covered content keeps its room, as beamer's `\uncover` does.

use std::borrow::Cow;

use serde::{Deserialize, Serialize};

use crate::anim::{AnimClass, AnimStart, Animation, BuildRole, paragraph_build_roles};
use crate::{ShapeId, Slide};

/// The overlay marks of a shape or a paragraph.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Overlay {
    /// `\pause` before it: it, and what follows on the slide, shows one step later.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub pause: bool,
    /// Its overlay specification, without the angle brackets: `2-`, `1-3`, `3`, `1,3-`, `+-`.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub spec: String,
    /// On a text shape: the specification of each of its list items that has none of its own, as
    /// `\begin{itemize}[<+->]` gives (`+-`: one item a step).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub items: String,
    /// The steps it is shown in the alert colour on, as beamer's `\alert<2>{…}` (`2`, `2-`…).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub alert: String,
    /// While hidden it takes no room, as beamer's `\only` (paragraphs; on a shape, all its
    /// paragraphs): what follows moves up. Otherwise hidden text keeps its room, as `\uncover`.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub only: bool,
}

impl Overlay {
    /// No mark at all.
    pub fn is_empty(&self) -> bool {
        !self.pause && self.spec.trim().is_empty() && self.items.trim().is_empty() && self.alert.trim().is_empty() && !self.only
    }
}

/// Steps `from..=to` (1-based); `to` is `None` for "and every step after".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Range {
    pub from: u32,
    pub to: Option<u32>,
}

impl Range {
    fn contains(&self, step: u32) -> bool {
        step >= self.from && self.to.is_none_or(|to| step <= to)
    }
}

/// Is `step` among `ranges`? No ranges: every step.
pub fn shown_on(ranges: &[Range], step: u32) -> bool {
    ranges.is_empty() || ranges.iter().any(|r| r.contains(step))
}

/// One number of a specification before the counter is applied.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Value {
    Number(u32),
    /// `+` or `+(n)`.
    Plus(i64),
    /// `.` or `.(n)`.
    Dot(i64),
}

/// Reads a specification (angle brackets allowed): comma-separated `a`, `a-`, `-b`, `a-b`, each
/// number a count, `+`, `.`, `+(n)` or `.(n)`.
fn parse(spec: &str) -> Result<Vec<(Option<Value>, Option<Option<Value>>)>, String> {
    let spec = spec.trim().trim_start_matches('<').trim_end_matches('>');
    // Beamer's mode prefix (`uncover@`, `only@`…) changes nothing here: covered content keeps its room.
    let spec = spec.rsplit_once('@').map_or(spec, |(_, s)| s).replace(char::is_whitespace, "");
    if spec.is_empty() {
        return Ok(Vec::new());
    }
    let value = |s: &str| -> Result<Option<Value>, String> {
        if s.is_empty() {
            return Ok(None);
        }
        let offset = |rest: &str| -> Result<i64, String> {
            if rest.is_empty() {
                return Ok(0);
            }
            rest.strip_prefix('(')
                .and_then(|r| r.strip_suffix(')'))
                .and_then(|n| n.parse::<i64>().ok())
                .ok_or_else(|| format!("`{s}` is not a step: write a number, +, ., +(1) or .(1)"))
        };
        if let Some(rest) = s.strip_prefix('+') {
            return Ok(Some(Value::Plus(offset(rest)?)));
        }
        if let Some(rest) = s.strip_prefix('.') {
            return Ok(Some(Value::Dot(offset(rest)?)));
        }
        s.parse::<u32>().ok().filter(|n| *n >= 1).map(|n| Some(Value::Number(n))).ok_or_else(|| format!("`{s}` is not a step: steps count from 1"))
    };
    spec.split(',')
        .map(|item| {
            // The dash between two numbers, not one inside `+(-1)`.
            let mut depth = 0;
            let dash = item.char_indices().find(|&(_, c)| {
                match c {
                    '(' => depth += 1,
                    ')' => depth -= 1,
                    _ => {}
                }
                c == '-' && depth == 0
            });
            match dash {
                Some((at, _)) => {
                    let (a, b) = (&item[..at], &item[at + 1..]);
                    Ok((value(a)?, Some(value(b)?)))
                }
                None if item.is_empty() => Err("an empty item in the overlay specification".to_owned()),
                None => Ok((value(item)?, None)),
            }
        })
        .collect()
}

/// Is `spec` a specification [`resolve`] reads? The reason when it is not.
pub fn check(spec: &str) -> Result<(), String> {
    parse(spec).map(|_| ())
}

/// The steps of `spec` with the counter at `counter`, which a `+` in it moves on by one.
fn resolve(spec: &str, counter: &mut u32) -> Vec<Range> {
    let Ok(items) = parse(spec) else { return Vec::new() };
    let mut plus = false;
    let at = |v: Value, plus: &mut bool| -> u32 {
        let n = match v {
            Value::Number(n) => i64::from(n),
            Value::Plus(k) => {
                *plus = true;
                i64::from(*counter) + k
            }
            Value::Dot(k) => i64::from(*counter) - 1 + k,
        };
        u32::try_from(n.max(1)).unwrap_or(u32::MAX)
    };
    let ranges = items
        .into_iter()
        .map(|(a, b)| {
            let from = a.map_or(1, |v| at(v, &mut plus));
            let to = match b {
                None => Some(from),
                Some(None) => None,
                Some(Some(v)) => Some(at(v, &mut plus)),
            };
            Range { from, to }
        })
        .collect();
    if plus {
        *counter += 1;
    }
    ranges
}

/// Where one shape or paragraph shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Planned {
    pub shape: ShapeId,
    /// `None`: the whole shape. A paragraph's steps are within its shape's.
    pub paragraph: Option<usize>,
    pub ranges: Vec<Range>,
}

/// A slide's overlay steps.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OverlayPlan {
    /// How many steps the slide has (1 when nothing is covered).
    pub steps: u32,
    /// What does not show on every step.
    pub items: Vec<Planned>,
    /// What shows in the alert colour, and on which steps.
    pub alerts: Vec<Planned>,
    /// Paragraphs that take no room while hidden (`\only`).
    pub collapsing: Vec<(ShapeId, usize)>,
    /// Code lines dimmed, and on which steps ([`CODE_STEPS_TAG`]).
    pub dims: Vec<Planned>,
}

/// The tag of a code box's line highlights, written as reveal.js writes them: `1|3-5|8` highlights
/// line 1 when the slide appears, lines 3 to 5 at the next step and line 8 at the one after; the
/// other lines are dimmed meanwhile, and the last highlight stays. An entry `*` (or empty)
/// highlights the whole box.
pub const CODE_STEPS_TAG: &str = "DECKTEX_CODE_STEPS";

/// How opaque a dimmed code line is.
pub const DIM_OPACITY: f64 = 0.3;

/// The entries of a code-steps specification ([`CODE_STEPS_TAG`]): each the line ranges it
/// highlights (1-based, inclusive), `None` for one that highlights every line.
pub fn code_steps(spec: &str) -> Vec<Option<Vec<(u32, u32)>>> {
    if spec.trim().is_empty() {
        return Vec::new();
    }
    spec.split('|')
        .map(|entry| {
            let entry = entry.trim();
            if entry.is_empty() || entry == "*" {
                return None;
            }
            let lines: Vec<(u32, u32)> = entry
                .split(',')
                .filter_map(|part| {
                    let part = part.trim();
                    match part.split_once('-') {
                        Some((a, b)) => Some((a.trim().parse().ok()?, b.trim().parse().ok()?)),
                        None => part.parse().ok().map(|n| (n, n)),
                    }
                })
                .collect();
            (!lines.is_empty()).then_some(lines)
        })
        .take(500)
        .collect()
}

/// The steps on which line `line` (1-based) of a code box with highlights `entries` is dimmed.
fn dimmed_steps(entries: &[Option<Vec<(u32, u32)>>], line: u32) -> Vec<Range> {
    let last = entries.len();
    let mut out: Vec<Range> = Vec::new();
    for (j, entry) in entries.iter().enumerate() {
        let dim = entry.as_ref().is_some_and(|lines| !lines.iter().any(|(a, b)| (*a..=*b).contains(&line)));
        if !dim {
            continue;
        }
        let step = j as u32 + 1;
        let to = if j + 1 == last { None } else { Some(step) };
        match out.last_mut() {
            Some(r) if r.to == Some(step - 1) => r.to = to,
            _ => out.push(Range { from: step, to }),
        }
    }
    out
}

/// The overlay steps of `slide`.
pub fn plan(slide: &Slide) -> OverlayPlan {
    let mut counter = 1u32;
    // Where the last pause left uncovering: what follows without a specification shows from here.
    let mut from = 1u32;
    let mut most = 1u32;
    let mut items = Vec::new();
    let mut alerts = Vec::new();
    let mut collapsing = Vec::new();
    let mut dims = Vec::new();
    let push = |items: &mut Vec<Planned>, most: &mut u32, shape: ShapeId, paragraph: Option<usize>, ranges: Vec<Range>| {
        for r in &ranges {
            *most = (*most).max(r.from).max(r.to.unwrap_or(0));
        }
        if !ranges.is_empty() {
            items.push(Planned { shape, paragraph, ranges });
        }
    };
    let empty = Overlay::default();
    for shape in &slide.shapes {
        let mark = shape.overlay.as_ref().unwrap_or(&empty);
        if mark.pause {
            counter += 1;
            from = counter;
            most = most.max(from);
        }
        let ranges = if !mark.spec.trim().is_empty() {
            resolve(&mark.spec, &mut counter)
        } else if from > 1 {
            vec![Range { from, to: None }]
        } else {
            Vec::new()
        };
        push(&mut items, &mut most, shape.id, None, ranges);
        if !mark.alert.trim().is_empty() {
            let ranges = resolve(&mark.alert, &mut counter);
            push(&mut alerts, &mut most, shape.id, None, ranges);
        }
        let Some(text) = &shape.text else { continue };
        let roles = paragraph_build_roles(text);
        let mut paused_here = false;
        let mut owners: Vec<Vec<Range>> = vec![Vec::new(); text.paragraphs.len()];
        for (i, p) in text.paragraphs.iter().enumerate() {
            let pmark = p.overlay.as_ref().unwrap_or(&empty);
            if pmark.pause {
                counter += 1;
                from = counter;
                most = most.max(from);
                paused_here = true;
            }
            let role = roles.get(i).copied().unwrap_or(BuildRole::Unowned);
            let ranges = if !pmark.spec.trim().is_empty() {
                resolve(&pmark.spec, &mut counter)
            } else if let (BuildRole::Member(owner), false) = (role, pmark.pause) {
                // A sub-item shows with its item (unless a pause of its own comes first).
                owners.get(owner).cloned().unwrap_or_default()
            } else if role == BuildRole::Top && !mark.items.trim().is_empty() {
                resolve(&mark.items, &mut counter)
            } else if paused_here {
                vec![Range { from, to: None }]
            } else {
                Vec::new()
            };
            if let Some(slot) = owners.get_mut(i) {
                slot.clone_from(&ranges);
            }
            if (pmark.only || mark.only) && !ranges.is_empty() {
                collapsing.push((shape.id, i));
            }
            push(&mut items, &mut most, shape.id, Some(i), ranges);
            if !pmark.alert.trim().is_empty() {
                let ranges = resolve(&pmark.alert, &mut counter);
                push(&mut alerts, &mut most, shape.id, Some(i), ranges);
            }
        }
        // A code box's line highlights: its other lines dimmed, step by step.
        if let Some((_, spec)) = shape.tags.iter().find(|(k, _)| k == CODE_STEPS_TAG) {
            let entries = code_steps(spec);
            most = most.max(entries.len() as u32);
            for i in 0..text.paragraphs.len() {
                push(&mut dims, &mut most, shape.id, Some(i), dimmed_steps(&entries, i as u32 + 1));
            }
        }
    }
    OverlayPlan { steps: most, items, alerts, collapsing, dims }
}

/// Does anything on `slide` carry an overlay mark?
pub fn has_overlays(slide: &Slide) -> bool {
    slide.shapes.iter().any(|s| {
        s.overlay.as_ref().is_some_and(|o| !o.is_empty())
            || s.text.as_ref().is_some_and(|t| t.paragraphs.iter().any(|p| p.overlay.as_ref().is_some_and(|o| !o.is_empty())))
            || s.tags.iter().any(|(k, v)| k == CODE_STEPS_TAG && !v.trim().is_empty())
    })
}

/// Does anything shown or alerted change from `step` to the next?
fn changes(plan: &OverlayPlan, step: u32) -> bool {
    plan.items.iter().chain(&plan.alerts).chain(&plan.dims).any(|i| shown_on(&i.ranges, step) != shown_on(&i.ranges, step + 1))
}

/// The step the slide shows after each number of clicks: `[1, …]`, one entry a click (steps that
/// change nothing take none).
pub fn click_steps(slide: &Slide) -> Vec<u32> {
    let plan = plan(slide);
    std::iter::once(1).chain((1..plan.steps).filter(|s| changes(&plan, *s)).map(|s| s + 1)).collect()
}

/// The alert colour: beamer's default alerted text.
pub const ALERT_RGB: [u8; 3] = [0xFF, 0x00, 0x00];

/// The instant effects that play `slide`'s overlay steps, one click a step that changes anything.
/// A step that only alerts or stops alerting gets an `alert` effect that draws nothing itself: the
/// timeline colours alerted text from [`OverlayPlan::alerts`].
pub fn overlay_animations(slide: &Slide) -> Vec<Animation> {
    let plan = plan(slide);
    let mut out = Vec::new();
    for step in 1..plan.steps {
        if !changes(&plan, step) {
            continue;
        }
        let before = out.len();
        let mut first = true;
        for item in &plan.items {
            let (now, next) = (shown_on(&item.ranges, step), shown_on(&item.ranges, step + 1));
            if now == next {
                continue;
            }
            let entrance = next;
            out.push(Animation {
                shape: item.shape,
                class: if entrance { AnimClass::Entrance } else { AnimClass::Exit },
                effect: if entrance { "appear" } else { "disappear" }.into(),
                start: if first { AnimStart::OnClick } else { AnimStart::WithPrevious },
                duration_ms: 0,
                paragraph: item.paragraph.and_then(|p| u32::try_from(p).ok()),
                preset_id: Some(1),
                ..Default::default()
            });
            first = false;
        }
        if out.len() == before
            && let Some(item) = plan.alerts.iter().chain(&plan.dims).find(|i| shown_on(&i.ranges, step) != shown_on(&i.ranges, step + 1))
        {
            out.push(Animation {
                shape: item.shape,
                class: AnimClass::Emphasis,
                effect: "alert".into(),
                start: AnimStart::OnClick,
                duration_ms: 0,
                paragraph: item.paragraph.and_then(|p| u32::try_from(p).ok()),
                ..Default::default()
            });
        }
    }
    out
}

/// What a slide show plays on `slide`: its overlay steps, then its own animations.
pub fn show_animations(slide: &Slide) -> Cow<'_, [Animation]> {
    if !has_overlays(slide) {
        return Cow::Borrowed(&slide.animations);
    }
    let mut all = overlay_animations(slide);
    all.extend(slide.animations.iter().cloned());
    Cow::Owned(all)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::{Paragraph, Run, TextBody};
    use crate::{Shape, ShapeId};

    fn para(text: &str, overlay: Option<Overlay>) -> Paragraph {
        Paragraph { runs: vec![Run::new(text)], overlay, ..Default::default() }
    }

    fn mark(pause: bool, spec: &str, items: &str) -> Option<Overlay> {
        Some(Overlay { pause, spec: spec.into(), items: items.into(), ..Default::default() })
    }

    #[test]
    fn an_alert_takes_a_click_of_its_own() {
        let alert = Some(Overlay { alert: "2".into(), ..Default::default() });
        let s = slide(vec![shape(1, None, vec![para("a", None), para("b", alert)])]);
        let plan = plan(&s);
        assert_eq!(plan.steps, 2);
        assert!(plan.items.is_empty(), "an alert covers nothing");
        assert_eq!(click_steps(&s), vec![1, 2]);
        let anims = overlay_animations(&s);
        assert_eq!(anims.len(), 1);
        assert_eq!(anims[0].effect, "alert");
    }

    fn shape(id: u32, overlay: Option<Overlay>, paragraphs: Vec<Paragraph>) -> Shape {
        let text = (!paragraphs.is_empty()).then(|| TextBody { paragraphs, ..Default::default() });
        Shape { id: ShapeId(id), overlay, text, ..Default::default() }
    }

    fn slide(shapes: Vec<Shape>) -> Slide {
        Slide { shapes, ..Default::default() }
    }

    /// Steps on which (shape, paragraph) shows, out of the plan's.
    fn shown(plan: &OverlayPlan, shape: u32, paragraph: Option<usize>) -> Vec<u32> {
        let ranges = plan.items.iter().find(|i| i.shape.0 == shape && i.paragraph == paragraph).map(|i| i.ranges.clone()).unwrap_or_default();
        (1..=plan.steps).filter(|s| shown_on(&ranges, *s)).collect()
    }

    #[test]
    fn a_pause_uncovers_what_follows_one_step_later() {
        let s = slide(vec![
            shape(1, None, vec![para("a", None), para("b", mark(true, "", "")), para("c", None)]),
            shape(2, None, vec![para("after", None)]),
        ]);
        let plan = plan(&s);
        assert_eq!(plan.steps, 2);
        assert_eq!(shown(&plan, 1, Some(0)), vec![1, 2]);
        assert_eq!(shown(&plan, 1, Some(1)), vec![2]);
        assert_eq!(shown(&plan, 1, Some(2)), vec![2], "the paragraphs after the pause too");
        assert_eq!(shown(&plan, 2, None), vec![2], "and the shapes after it");
    }

    #[test]
    fn items_one_a_step_count_like_beamer() {
        // [<+->] on a list, then a \pause: beamer puts what follows on step 5, showing step 3
        // twice (as LuaLaTeX with beamer does); the show skips the repeat, so it is three clicks.
        let s = slide(vec![
            shape(1, mark(false, "", "+-"), vec![para("a", None), para("b", None), para("c", None)]),
            shape(2, mark(true, "", ""), vec![para("d", None)]),
        ]);
        let plan = plan(&s);
        assert_eq!(shown(&plan, 1, Some(0)), vec![1, 2, 3, 4, 5]);
        assert_eq!(shown(&plan, 1, Some(1)), vec![2, 3, 4, 5]);
        assert_eq!(shown(&plan, 1, Some(2)), vec![3, 4, 5]);
        assert_eq!(shown(&plan, 2, None), vec![5]);
        let clicks = overlay_animations(&s).iter().filter(|a| a.start == AnimStart::OnClick).count();
        assert_eq!(clicks, 3);
    }

    #[test]
    fn specifications_read_as_beamer_reads_them() {
        let s = slide(vec![
            shape(1, mark(false, "<1-2>", ""), vec![]),
            shape(2, mark(false, "3", ""), vec![]),
            shape(3, mark(false, "-2,4-", ""), vec![]),
            shape(4, mark(false, "only@2-", ""), vec![]),
        ]);
        let plan = plan(&s);
        assert_eq!(plan.steps, 4);
        assert_eq!(shown(&plan, 1, None), vec![1, 2]);
        assert_eq!(shown(&plan, 2, None), vec![3]);
        assert_eq!(shown(&plan, 3, None), vec![1, 2, 4]);
        assert_eq!(shown(&plan, 4, None), vec![2, 3, 4]);
    }

    #[test]
    fn dot_repeats_the_last_plus() {
        let s =
            slide(vec![shape(1, mark(false, "+-", ""), vec![]), shape(2, mark(false, ".-", ""), vec![]), shape(3, mark(false, "+(1)-", ""), vec![])]);
        let plan = plan(&s);
        assert_eq!(shown(&plan, 1, None), shown(&plan, 2, None), "`.` shows with the `+` before it");
        assert_eq!(shown(&plan, 3, None), vec![3], "+(1) is one past the counter");
    }

    #[test]
    fn a_sub_item_shows_with_its_item() {
        let mut sub = para("sub", None);
        sub.level = 1;
        let s = slide(vec![shape(1, mark(false, "", "+-"), vec![para("a", None), sub, para("b", None)])]);
        let plan = plan(&s);
        assert_eq!(shown(&plan, 1, Some(1)), shown(&plan, 1, Some(0)));
        assert_ne!(shown(&plan, 1, Some(2)), shown(&plan, 1, Some(0)));
    }

    #[test]
    fn bad_specifications_are_refused_with_a_reason() {
        for bad in ["0", "a-", "1--2", "+(x)", "1,,2"] {
            assert!(check(bad).is_err(), "{bad}");
        }
        for good in ["", "1", "2-", "-3", "1-3,5-", "+-", ".(1)", "<+(-1)->", "alert@2"] {
            assert!(check(good).is_ok(), "{good}");
        }
    }

    #[test]
    fn each_step_that_changes_is_one_click() {
        let s = slide(vec![shape(1, mark(false, "1,3", ""), vec![]), shape(2, mark(false, "2-", ""), vec![])]);
        let anims = overlay_animations(&s);
        let clicks = anims.iter().filter(|a| a.start == AnimStart::OnClick).count();
        assert_eq!(clicks, 2, "steps 1→2 and 2→3");
        // Shape 1 shows first, so its first effect is an exit; shape 2 starts covered.
        let first = |id| anims.iter().find(|a| a.shape.0 == id).map(|a| a.class);
        assert_eq!(first(1), Some(AnimClass::Exit));
        assert_eq!(first(2), Some(AnimClass::Entrance));
        assert!(anims.iter().all(|a| a.duration_ms == 0));
    }

    #[test]
    fn the_slides_own_animations_play_after_the_overlays() {
        let mut s = slide(vec![shape(1, mark(true, "", ""), vec![])]);
        s.animations.push(Animation { shape: ShapeId(9), effect: "fly".into(), ..Default::default() });
        let all = show_animations(&s);
        assert_eq!(all.last().map(|a| a.effect.as_str()), Some("fly"));
        assert!(all.len() > 1);
        let plain = slide(vec![shape(1, None, vec![])]);
        assert!(matches!(show_animations(&plain), Cow::Borrowed(_)));
    }
}
