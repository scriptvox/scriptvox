//! The `post` card (G221): a post on a panel, its author above it, and up to 3 replies under it that each come in
//! when the voice reaches them. For the "a post and its replies, read aloud" kind of video. Our own look: no site
//! name, logo, icon or colour of any site. Idea from reading RedditVideoMakerBot (GPL-3.0), our own code
//! (docs/provenance/card-post.md, docs/specs/card-post.md).

use crate::card_kit::{rect, shape, Area, PANEL, PLAIN};
use crate::cards::{balanced, line, Card};

pub const MAX_TEXT: usize = 240;
pub const MAX_REPLIES: usize = 3;
pub const MAX_REPLY: usize = 140;

pub fn problem(c: &Card) -> Option<String> {
    let text = c.text.as_deref().unwrap_or("").trim();
    if text.is_empty() || text.chars().count() > MAX_TEXT {
        return Some(format!(
            "a post card needs `text`, the post, at most {MAX_TEXT} characters; put the rest in the next scene"
        ));
    }
    let replies = c.items.as_deref().unwrap_or(&[]);
    if replies.len() > MAX_REPLIES
        || replies
            .iter()
            .any(|r| r.trim().is_empty() || r.chars().count() > MAX_REPLY)
    {
        return Some(format!(
            "a post card takes at most {MAX_REPLIES} replies in `items`, each 1 to {MAX_REPLY} characters (\"Name: text\"); put more in the next scene"
        ));
    }
    None
}

/// A reply as (author, text): the part before the first ": " is the author when it is short, else there is none.
fn split(reply: &str) -> (Option<&str>, &str) {
    match reply.split_once(": ") {
        Some((who, t)) if !who.trim().is_empty() && who.chars().count() <= 30 => {
            (Some(who.trim()), t.trim())
        }
        _ => (None, reply.trim()),
    }
}

pub(crate) fn events(c: &Card, a: &Area) -> Vec<String> {
    let text = c.text.as_deref().unwrap_or("").trim();
    if text.is_empty() {
        return vec![];
    }
    let replies: Vec<(Option<&str>, &str)> = c
        .items
        .as_deref()
        .unwrap_or(&[])
        .iter()
        .map(|r| split(r))
        .collect();
    let room = a.bottom - a.top;
    let (x0, x1) = (a.w * 0.07, a.w * 0.93);
    let line_h = |s: u32| s as f32 * (1.25 * a.latin).max(1.0);
    // The size at which the post, its author and every reply fit the room; replies a little smaller.
    let mut s = a.size;
    let (body, rows, pad, gap) = loop {
        let (rs, pad, gap) = (s * 17 / 20, s as f32 * 0.5, s as f32 * 0.45);
        let indent = s as f32 * 1.2;
        let body = balanced(a.wrap, text, s, x1 - x0 - 2.0 * pad);
        let rows: Vec<Vec<String>> = replies
            .iter()
            .map(|(_, t)| balanced(a.wrap, t, rs, x1 - x0 - indent - 2.0 * pad))
            .collect();
        let head = |who: bool| if who { line_h(rs * 4 / 5) } else { 0.0 };
        let post_h = 2.0 * pad
            + (if c.label.is_some() {
                line_h(s * 4 / 5)
            } else {
                0.0
            })
            + body.len() as f32 * line_h(s);
        let replies_h: f32 = rows
            .iter()
            .zip(&replies)
            .map(|(r, (who, _))| {
                gap + 2.0 * pad + head(who.is_some()) + r.len() as f32 * line_h(rs)
            })
            .sum();
        if post_h + replies_h <= room || s <= 6 {
            break (body, rows, pad, gap);
        }
        s -= 1;
    };
    let rs = s * 17 / 20;
    let accent = crate::captions::ACCENT;
    let an = if a.rtl { 9 } else { 7 };
    let mut out = vec![];
    // One panel: its box, an author line in the accent colour, then the text; from `t0` to the card's end.
    let mut panel =
        |t0: f64, left: f32, right: f32, y: f32, who: Option<&str>, lines: &[String], size: u32| {
            let head = who.map_or(0.0, |_| line_h(size * 4 / 5));
            let bottom = y + 2.0 * pad + head + lines.len() as f32 * line_h(size);
            let fade = (if t0 <= a.start + 1e-6 { 200 } else { 250 }, 200);
            out.push(line(
                t0,
                a.end,
                &shape(PANEL, "&H20&", fade),
                &rect(left, y, right, bottom),
            ));
            let x = if a.rtl { right - pad } else { left + pad };
            if let Some(w) = who {
                out.push(line(
                    t0,
                    a.end,
                    &format!(
                        "\\an{an}\\pos({x:.0},{:.0})\\fs{}{PLAIN}\\1c{accent}\\fad({},{})",
                        y + pad,
                        size * 4 / 5,
                        fade.0,
                        fade.1
                    ),
                    &a.text(w, (size * 4 / 5) as f32),
                ));
            }
            out.push(line(
                t0,
                a.end,
                &format!(
                    "\\an{an}\\pos({x:.0},{:.0})\\fs{size}{PLAIN}\\b0\\fad({},{})",
                    y + pad + head,
                    fade.0,
                    fade.1
                ),
                &lines
                    .iter()
                    .map(|l| a.text(l, size as f32))
                    .collect::<Vec<_>>()
                    .join("\\N"),
            ));
            bottom
        };
    let mut y = panel(a.start, x0, x1, a.top, c.label.as_deref(), &body, s);
    // A reply comes when the voice says its first words, its author's name included ("Ana says: ..."), by the list
    // card's rule; else at an even step after the post. Keyed on the text alone, a reply came after its name was
    // heard (real run, 13 Dec).
    let mut keys = vec![text.to_string()];
    keys.extend(c.items.as_deref().unwrap_or(&[]).iter().cloned());
    let at = crate::cards::reveal_times(&keys, a.said, a.start, a.end);
    let indent = s as f32 * 1.2;
    for (i, ((who, _), lines)) in replies.iter().zip(&rows).enumerate() {
        let (left, right) = if a.rtl {
            (x0, x1 - indent)
        } else {
            (x0 + indent, x1)
        };
        let t0 = at[i + 1].min(a.end - 0.3).max(a.start);
        y = panel(t0, left, right, y + gap, *who, lines, rs);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::card_kit::testkit::{assert_inside, events, word, FRAMES};
    use serde_json::json;

    fn card(v: serde_json::Value) -> Card {
        serde_json::from_value(v).unwrap()
    }

    #[test]
    fn a_post_is_checked() {
        let p = |v: serde_json::Value| card(v).problem().unwrap_or_default();
        assert_eq!(
            p(
                json!({"kind": "post", "text": "My cat opened the fridge.", "label": "Sam", "items": ["Lee: Mine too"]})
            ),
            ""
        );
        assert!(p(json!({"kind": "post"})).contains("needs `text`"));
        assert!(p(json!({"kind": "post", "text": "x".repeat(241)})).contains("at most 240"));
        assert!(
            p(json!({"kind": "post", "text": "a", "items": ["1", "2", "3", "4"]}))
                .contains("at most 3 replies")
        );
        assert!(p(json!({"kind": "post", "text": "a", "items": [" "]})).contains("replies"));
        assert!(p(json!({"kind": "post", "text": "a", "values": [1]}))
            .contains("does not draw `values`"));
        assert_eq!(split("Lee: Mine too"), (Some("Lee"), "Mine too"));
        assert_eq!(split("no author here"), (None, "no author here"));
    }

    #[test]
    fn a_long_post_and_three_replies_stay_inside_every_frame_and_replies_wait_for_the_voice() {
        let c = card(json!({"kind": "post", "label": "Sam",
            "text": "My cat learned to open the fridge last week, and now she takes the cheese every night while we sleep. What do I do?",
            "items": ["Lee: Put a child lock on the door, it works for us.", "Ana: Give her a cheese of her own.", "Omar: She is smarter than you now."]}));
        for frame in FRAMES {
            let ev = events(
                &c,
                "en",
                frame,
                &[word("Lee", 2.0), word("Ana", 3.0), word("Omar", 4.0)],
            );
            assert_inside(&ev, "en", frame, "post");
            // The first reply comes in when its author's name is said, not at the start.
            let reply = ev.iter().find(|e| e.contains("child lock")).unwrap();
            assert!(reply.contains("0:00:02.00"), "{reply}");
        }
        let ar = card(
            json!({"kind": "post", "label": "سارة", "text": "تعلمت قطتي فتح الثلاجة.", "items": ["علي: ضع قفلا على الباب."]}),
        );
        for frame in FRAMES {
            assert_inside(&events(&ar, "ar", frame, &[]), "ar", frame, "post ar");
        }
    }
}
