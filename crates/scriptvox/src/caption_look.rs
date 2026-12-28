//! Caption looks: `"captions": "punch"` in a brief or a patch, `--captions punch` in `edit` and `clips`. A look is a
//! named set of the caption options ScriptVox already has (the animation, size, outline, box, text colour, highlight and
//! case); what the agent set itself wins. Licence backlog row 12 (G061): the idea of looks kept as data, each with a few
//! colour choices, from reading Tscaps (AGPL-3.0, `presets/templates/*/template.json`); our own names, colours and code.
//! No position: a look never moves the captions, so a brief with a hook or cards stays valid.
//! Spec: `docs/specs/caption-looks.md`.

use serde_json::{json, Value};

/// One look: (name, animation, size, outline px, box 0 to 1, text colour, highlight colour, case).
pub type Look = (
    &'static str,
    &'static str,
    &'static str,
    f64,
    f64,
    &'static str,
    &'static str,
    &'static str,
);

pub const LOOKS: [Look; 10] = [
    (
        "clean", "karaoke", "normal", 3.0, 0.0, "#FFFFFF", "#FFD43B", "mixed",
    ),
    (
        "panel", "karaoke", "normal", 0.0, 0.75, "#FFFFFF", "#FFD43B", "mixed",
    ),
    (
        "punch", "pop", "large", 5.0, 0.0, "#FFFFFF", "#FF4D6D", "upper",
    ),
    (
        "quiet", "karaoke", "small", 2.0, 0.35, "#F2F2F2", "#9AD1FF", "mixed",
    ),
    (
        "news", "karaoke", "normal", 0.0, 0.9, "#FFFFFF", "#FF5A4E", "mixed",
    ),
    (
        "neon", "pop", "large", 3.0, 0.0, "#E8FFFB", "#39FF14", "upper",
    ),
    (
        "type", "reveal", "normal", 9.0, 0.0, "#FFFFFF", "#97DFFF", "mixed",
    ),
    (
        "bold", "karaoke", "large", 6.0, 0.0, "#FFFFFF", "#FFB703", "upper",
    ),
    (
        "soft", "reveal", "normal", 2.0, 0.0, "#FFF8F0", "#F4A6C0", "mixed",
    ),
    (
        "contrast", "karaoke", "large", 0.0, 1.0, "#FFEB3B", "#FFFFFF", "mixed",
    ),
];

pub fn get(name: &str) -> Option<&'static Look> {
    LOOKS.iter().find(|l| l.0 == name)
}

/// The names, for an error that lists them.
pub fn names() -> String {
    LOOKS.iter().map(|l| l.0).collect::<Vec<_>>().join(", ")
}

/// A brief or a patch as JSON: `"captions": "<look>"` becomes the look's animation, and the look fills the caption
/// fields the document does not set itself (a `null` in a patch counts as set). Run on each document, so a patch to a
/// new look gives that look's values over the old look's.
pub fn expand(v: &mut Value) {
    let Some(look) = v.get("captions").and_then(Value::as_str).and_then(get) else {
        return;
    };
    let &(_, mode, size, outline, box_, text, high, case) = look;
    let Some(o) = v.as_object_mut() else { return };
    o.insert("captions".into(), json!(mode));
    for (k, val) in [
        ("caption_size", json!(size)),
        ("caption_outline", json!(outline)),
        ("caption_box", json!(box_)),
        ("caption_colour", json!(text)),
        ("accent", json!(high)),
        ("caption_case", json!(case)),
    ] {
        o.entry(k).or_insert(val);
    }
}

/// `edit` and `clips`: `--captions <look>` as the look's animation, the look filling the caption options not given.
/// `accent` is `None` where the command has no highlight option. Case is a brief field only.
pub fn apply(
    captions: &mut String,
    style: &mut crate::caption_style::Style,
    accent: Option<&mut Option<String>>,
) {
    let Some(&(_, mode, size, outline, box_, text, high, _)) = get(captions) else {
        return;
    };
    *captions = mode.to_string();
    style.size.get_or_insert_with(|| size.to_string());
    style.outline.get_or_insert(outline);
    style.box_.get_or_insert(box_);
    style.colour.get_or_insert_with(|| text.to_string());
    if let Some(a) = accent {
        a.get_or_insert_with(|| high.to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_look_reads() {
        assert!(get("type").unwrap().3 >= 8.0);
        for l in &LOOKS {
            assert!(
                !["karaoke", "pop", "reveal", "none", "boxed"].contains(&l.0),
                "{}",
                l.0
            );
            assert_ne!(l.5, l.6, "{}: text and highlight differ", l.0);
            assert!(l.1 != "reveal" || l.4 == 0.0, "{}: reveal has no box", l.0);
            // Readable: on no box the outline carries the text; the highlight reads on black.
            assert!(l.3 > 0.0 || l.4 >= 0.75, "{}", l.0);
            assert!(
                crate::captions::contrast_on_black(l.6).unwrap() >= 3.0,
                "{}",
                l.0
            );
        }
    }

    #[test]
    fn a_look_fills_only_what_is_not_set() {
        let mut v = json!({"captions": "punch", "caption_size": "normal"});
        expand(&mut v);
        assert_eq!(v["captions"], "pop");
        assert_eq!(v["caption_size"], "normal");
        assert_eq!(v["accent"], "#FF4D6D");
        let mut v = json!({"captions": "karaoke"});
        expand(&mut v);
        assert_eq!(v, json!({"captions": "karaoke"}));
    }
}
