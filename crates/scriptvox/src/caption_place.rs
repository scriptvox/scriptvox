//! `edit --caption-size large@auto`: each caption page keeps off the faces. A page stays at the bottom unless the faces
//! under it in its own time would be covered; then it goes to the top or the middle, wherever it covers least. Our own
//! design in Rust (licence backlog row 11; idea from OpenChatCut, AGPL-3.0, not its code). Spec: docs/specs/caption-auto.md.

/// Where a page is drawn.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Place {
    Bottom,
    Top,
    Middle,
}

/// A face counts as covered from this share of its area under the text (as gate `face_text`).
const COVER: f32 = 0.2;

/// The band a page of `lines` lines takes at `place`, as (top, bottom) in pixels; the text spans the middle 80 percent
/// of the width. `bottom_margin` is the style's own margin at the bottom.
fn band(
    place: Place,
    lines: usize,
    line_h: f32,
    (_, h): (u32, u32),
    bottom_margin: f32,
) -> (f32, f32) {
    let tall = lines.max(1) as f32 * line_h;
    let h = h as f32;
    match place {
        Place::Bottom => (h - bottom_margin - tall, h - bottom_margin),
        Place::Middle => (h - 0.38 * h - tall, h - 0.38 * h),
        Place::Top => (0.12 * h, 0.12 * h + tall),
    }
}

/// The most of any face that the band covers in `[start, end]`: 0 to 1.
fn cover(band: (f32, f32), w: u32, faces: &[(f64, Vec<[f32; 4]>)], start: f64, end: f64) -> f32 {
    let (x0, x1) = (0.1 * w as f32, 0.9 * w as f32);
    faces
        .iter()
        .filter(|(t, _)| *t >= start - 0.25 && *t <= end + 0.25)
        .flat_map(|(_, boxes)| boxes)
        .map(|&[fx, fy, fw, fh]| {
            // The head, not only the finder's tight box: 15 percent more on each side for hair, forehead and chin.
            let (fx, fy, fw, fh) = (fx - 0.15 * fw, fy - 0.15 * fh, 1.3 * fw, 1.3 * fh);
            let iw = (x1.min(fx + fw) - x0.max(fx)).max(0.0);
            let ih = (band.1.min(fy + fh) - band.0.max(fy)).max(0.0);
            iw * ih / (fw * fh).max(1.0)
        })
        .fold(0.0, f32::max)
}

/// The place of each page: (start, end, lines). The bottom while it covers no face; else the place that covers least,
/// in the order top, middle (`top` false when a hook or second line holds the top).
pub fn choose(
    pages: &[(f64, f64, usize)],
    faces: &[(f64, Vec<[f32; 4]>)],
    size: (u32, u32),
    line_h: f32,
    bottom_margin: f32,
    top: bool,
) -> Vec<Place> {
    pages
        .iter()
        .map(|&(s, e, n)| {
            let c = |p: Place| cover(band(p, n, line_h, size, bottom_margin), size.0, faces, s, e);
            let at_bottom = c(Place::Bottom);
            if at_bottom < COVER {
                return Place::Bottom;
            }
            let mut best = (at_bottom, Place::Bottom);
            for p in [Place::Top, Place::Middle]
                .into_iter()
                .filter(|p| top || *p != Place::Top)
            {
                let v = c(p);
                if v + 1e-6 < best.0 {
                    best = (v, p);
                }
            }
            best.1
        })
        .collect()
}

/// The ASS with page n's `Cap` event moved to its place (the event's own vertical margin, and `\an8` for the top).
/// `None` when the file's `Cap` events are not one per page.
pub fn apply(ass: &str, places: &[Place], h: u32) -> Option<String> {
    const CAP: &str = ",Cap,,0,0,0,,";
    if ass
        .lines()
        .filter(|l| l.starts_with("Dialogue: ") && l.contains(CAP))
        .count()
        != places.len()
    {
        return None;
    }
    let mut n = 0;
    let mut out = String::with_capacity(ass.len() + places.len() * 16);
    for line in ass.split_inclusive('\n') {
        if line.starts_with("Dialogue: ") && line.contains(CAP) {
            let moved = match places[n] {
                Place::Bottom => line.to_string(),
                Place::Middle => line.replacen(CAP, &format!(",Cap,,0,0,{},,", h * 38 / 100), 1),
                Place::Top => {
                    line.replacen(CAP, &format!(",Cap,,0,0,{},,{{\\an8}}", h * 12 / 100), 1)
                }
            };
            out.push_str(&moved);
            n += 1;
        } else {
            out.push_str(line);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: (u32, u32) = (1080, 1920);

    #[test]
    fn a_face_low_in_the_frame_sends_the_page_up() {
        // A face at 1500 to 1800 px down: the bottom band (about 1600 to 1720) covers it, the top does not.
        let faces = vec![(1.0, vec![[400.0, 1500.0, 300.0, 300.0]]), (5.0, vec![])];
        let got = choose(
            &[(0.5, 2.0, 2), (4.5, 6.0, 2)],
            &faces,
            SIZE,
            60.0,
            200.0,
            true,
        );
        assert_eq!(got, vec![Place::Top, Place::Bottom]);
    }

    #[test]
    fn no_top_when_a_hook_holds_it() {
        // A face under the bottom band: with the top taken by a hook, the middle.
        let faces = vec![(1.0, vec![[400.0, 1500.0, 300.0, 300.0]])];
        assert_eq!(
            choose(&[(0.5, 2.0, 2)], &faces, SIZE, 60.0, 200.0, false),
            vec![Place::Middle]
        );
    }

    #[test]
    fn a_face_in_the_middle_keeps_the_bottom() {
        let faces = vec![(1.0, vec![[400.0, 600.0, 300.0, 300.0]])];
        assert_eq!(
            choose(&[(0.5, 2.0, 2)], &faces, SIZE, 60.0, 200.0, true),
            vec![Place::Bottom]
        );
    }

    #[test]
    fn apply_moves_each_page_in_order() {
        let ass = "[Events]\nDialogue: 0,0:00:00.00,0:00:01.00,Cap,,0,0,0,,{\\k10}Hi\nDialogue: 0,0:00:01.00,0:00:02.00,Cap,,0,0,0,,{\\k10}You\nDialogue: 1,0:00:00.00,0:00:02.00,Hook,,0,0,0,,X\n";
        let out = apply(ass, &[Place::Top, Place::Middle], 1920).unwrap();
        assert!(out.contains(",Cap,,0,0,230,,{\\an8}{\\k10}Hi"), "{out}");
        assert!(out.contains(",Cap,,0,0,729,,{\\k10}You"), "{out}");
        assert!(out.contains(",Hook,,0,0,0,,X"));
        assert!(apply(ass, &[Place::Top], 1920).is_none());
    }
}
