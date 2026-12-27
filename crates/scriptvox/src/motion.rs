//! Motion recipes (`docs/specs/motion-recipes.md`): every named camera move, transition, card kind, HTML template,
//! look and motion preset an agent can pick, with one line each (`scriptvox recipes --motion`), and the scene field
//! `motion`, a preset that sets a camera move, a transition and a look under one name. The lists come from the tables
//! the renderer uses, so the count cannot drift from what runs.

use crate::brief::Brief;
use serde_json::{json, Value};

/// A preset: name, camera move, transition into the scene, look (`natural`: none), and what it is for.
pub const PRESETS: &[(&str, &str, &str, &str, &str)] = &[
    (
        "documentary",
        "slow_push",
        "dissolve",
        "film",
        "calm factual footage and interviews",
    ),
    (
        "trailer",
        "crash_zoom",
        "dip",
        "teal_orange",
        "a film trailer beat: hit, black, next",
    ),
    (
        "vlog",
        "handheld",
        "cut",
        "punchy",
        "a person talking to the camera, lively",
    ),
    ("noir", "dutch_angle", "dip", "noir", "mystery and crime"),
    (
        "dream",
        "breathe",
        "blur",
        "faded",
        "a memory, a dream, a soft moment",
    ),
    (
        "action",
        "whip_right",
        "push",
        "punchy",
        "fast cuts with energy",
    ),
    (
        "tech",
        "drift",
        "pixel",
        "neon",
        "software, data, the future",
    ),
    (
        "luxury",
        "orbit_right",
        "dissolve",
        "golden",
        "a product or place shown as precious",
    ),
    (
        "news",
        "slow_push",
        "wipe",
        "natural",
        "plain news and facts, no effect in the way",
    ),
    (
        "horror",
        "rack_focus",
        "flash",
        "day_for_night",
        "fear and shock",
    ),
    (
        "nature",
        "crane_up",
        "fade",
        "warm",
        "landscapes and wide places",
    ),
    (
        "sports",
        "punch_in",
        "slice",
        "bleach",
        "games, goals, the hard look of sport",
    ),
    (
        "music_video",
        "zoom_steps",
        "flash",
        "duotone",
        "cuts on the beat, graphic colour",
    ),
    (
        "memory",
        "float",
        "dissolve",
        "sepia",
        "old photos and the past",
    ),
    (
        "product",
        "parallax",
        "circle",
        "high_key",
        "a clean product shot on a page or an ad",
    ),
    (
        "suspense",
        "dolly_zoom",
        "dip",
        "low_key",
        "a moment of shock or fear in one shot",
    ),
    (
        "travel",
        "pan_right",
        "slide",
        "golden",
        "journeys and places",
    ),
    (
        "reveal",
        "pull_back_reveal",
        "iris",
        "film",
        "show the whole picture at the end",
    ),
    (
        "impact",
        "shake",
        "flash",
        "punchy",
        "a hit, a loud word, a big number",
    ),
    (
        "calm",
        "ken_burns",
        "fade",
        "muted",
        "slow talk over photos",
    ),
];

/// One line per transition of `media::TRANSITIONS`.
const TRANSITION_LINES: &[(&str, &str)] = &[
    ("fade", "a crossfade (the default)"),
    (
        "slide",
        "the new shot slides in, the old slides out, in the reading direction",
    ),
    ("cut", "a hard cut"),
    ("wipe", "a hard edge wipes across"),
    ("push", "the new shot pushes the old one out"),
    ("cover", "the new shot slides over the old one"),
    ("dissolve", "a grainy dissolve"),
    ("blur", "a sideways blur between the shots"),
    ("circle", "the new shot opens in a growing circle"),
    ("dip", "through black"),
    ("flash", "through white"),
    ("pixel", "through big pixels"),
    ("radial", "a clock-hand sweep"),
    ("wind", "the old shot blows away in strips"),
    ("zoom", "a zoom into the next shot"),
    (
        "reveal",
        "the old shot slides off and shows the new one under it",
    ),
    ("iris", "the old shot closes in a shrinking circle"),
    ("split", "the old shot splits open from the middle"),
    ("slice", "the old shot cuts away in slices"),
    ("rise", "the new shot rises from below"),
];

/// One line per card kind (`cards::Kind`).
const CARD_LINES: &[(&str, &str)] = &[
    ("title", "a headline"),
    ("stat", "a big number with its unit"),
    ("lower_third", "a name and a role at the side"),
    ("list", "points that come one by one as they are said"),
    ("bars", "a bar chart"),
    ("line", "a line chart that draws in"),
    ("formula", "a math formula, typeset"),
    ("code", "code typed in line by line"),
    ("diff", "a code change, added and removed lines"),
    ("terminal", "commands typed in a terminal, with output"),
    ("plot", "y = f(x) drawn on axes"),
    ("quote", "a quotation and its speaker"),
    ("compare", "two values side by side"),
    ("donut", "parts of a whole"),
    ("timeline", "events down a line as they are said"),
    ("table", "a table with a lit row, column or cell"),
    ("number_line", "values marked on a line"),
    ("diagram", "boxes and arrows"),
    ("steps", "a numbered process, the current step lit"),
    ("progress", "a bar that fills to a value"),
    ("gauge", "a ring that fills to a value"),
    ("post", "a post and its replies, read in turn"),
];

/// One line per HTML template of `browser::TEMPLATES`.
const TEMPLATE_LINES: &[(&str, &str)] = &[
    (
        "kinetic-title",
        "words rise in turn, one in the accent colour",
    ),
    ("counter", "a number counts up to its value"),
    ("bars", "a bar chart that grows"),
    (
        "lower-third",
        "a name and role slide in from the reading side",
    ),
    ("list-reveal", "a list, one item at a time"),
    ("progress-ring", "a ring fills to a percent"),
    (
        "mask-reveal",
        "text shown through a moving mask, then underlined",
    ),
    (
        "stick-figure",
        "a figure walks in, does a pose and says the text",
    ),
    (
        "lottie",
        "a Lottie animation of the project, frame by frame",
    ),
    ("map", "a GeoJSON map: land, a route that draws in, pins"),
    ("3d", "a lit 3D shape that turns, with a picture on it"),
    (
        "page-zoom",
        "a page picture zooms to a region with a cursor and a label",
    ),
    ("typewriter", "text typed in with a blinking cursor"),
    ("word-pop", "words pop in one by one with a spring"),
    (
        "slam-title",
        "a big title slams in and shakes, a line under it",
    ),
    (
        "split-title",
        "two lines slide in from opposite sides and meet",
    ),
    ("glitch-title", "a title with a short colour-split glitch"),
    ("marker-highlight", "a marker sweeps behind the key words"),
    (
        "wipe-panel",
        "a full-frame colour panel wipes in with text and wipes out",
    ),
    (
        "iris-reveal",
        "the scene opens from black through a growing circle",
    ),
    (
        "letterbox",
        "black cinema bars slide in, a title in the top bar",
    ),
    ("countdown", "3, 2, 1 with a ring and a pulse"),
    ("callout", "a dot on a point, a line, and a label"),
    (
        "highlight-box",
        "a box closes in on a region and the rest dims",
    ),
    (
        "circle-mark",
        "a hand-drawn ring round a point, then a label",
    ),
    ("map-pin", "pins drop in turn on the scene's map or picture"),
    ("split-screen", "two pictures slide into two halves"),
    ("ticker", "a news bar with text that runs by"),
    ("sticker", "a badge pops in at an angle"),
    (
        "before-after",
        "a handle sweeps across two pictures, before behind it and after ahead",
    ),
    (
        "quote-card",
        "a card rises, the quote comes word by word, then the author",
    ),
    (
        "timeline",
        "a line draws and each dated step lights up as it is reached",
    ),
    (
        "chat-bubbles",
        "chat messages pop in one by one, sent and received",
    ),
    (
        "spotlight",
        "the frame goes dark but for a soft circle that moves between points",
    ),
    (
        "logo-reveal",
        "a logo springs in, a shine passes over it, then a title",
    ),
];

/// Scene `motion`: each scene's preset fills its `camera`, `transition` (not on the first scene) and `look`, where the
/// scene does not set them. The field is taken out, so the plan sees only the fields it sets.
pub fn apply(b: &mut Brief) -> Result<(), String> {
    for (i, s) in b.scenes.iter_mut().flatten().enumerate() {
        let Some(name) = s.motion.take() else {
            continue;
        };
        let Some(&(_, camera, transition, look, _)) = PRESETS.iter().find(|p| p.0 == name) else {
            return Err(format!(
                "scene {}: unknown motion {name}: use {}",
                i + 1,
                PRESETS.iter().map(|p| p.0).collect::<Vec<_>>().join(", ")
            ));
        };
        s.camera.get_or_insert_with(|| camera.into());
        if i > 0 {
            s.transition.get_or_insert_with(|| transition.into());
        }
        if look != "natural" {
            s.look.get_or_insert_with(|| look.into());
        }
    }
    Ok(())
}

/// `scriptvox recipes --motion`: every motion recipe, one line each, with the brief field that takes it, and the count
/// per category.
pub fn list() -> Value {
    let row = |cat: &str, field: &str, (name, line): (&str, &str)| json!({"category": cat, "name": name, "line": line, "field": field});
    let mut rows: Vec<Value> = vec![];
    rows.extend(
        crate::media::CAMERAS
            .iter()
            .map(|&r| row("camera", "scenes[].camera", r)),
    );
    rows.extend(
        TRANSITION_LINES
            .iter()
            .map(|&r| row("transition", "transition or scenes[].transition", r)),
    );
    rows.extend(
        CARD_LINES
            .iter()
            .map(|&r| row("card", "scenes[].card.kind", r)),
    );
    rows.extend(TEMPLATE_LINES.iter().map(|&r| {
        row(
            "html",
            "scenes[].html: \"template:<name>\" with html_data",
            r,
        )
    }));
    rows.extend(
        crate::media::LOOKS
            .iter()
            .map(|&r| row("look", "look or scenes[].look", r)),
    );
    rows.extend(PRESETS.iter().map(|&(n, c, t, l, u)| {
        let mut v = row("preset", "scenes[].motion", (n, u));
        v["sets"] = json!({"camera": c, "transition": t, "look": l});
        v
    }));
    let mut count = serde_json::Map::new();
    for r in &rows {
        let c = r["category"].as_str().unwrap_or_default().to_string();
        let n = count.get(&c).and_then(Value::as_u64).unwrap_or(0);
        count.insert(c, json!(n + 1));
    }
    count.insert("total".into(), json!(rows.len()));
    json!({"count": count, "recipes": rows})
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn the_list_matches_the_tables_the_renderer_uses() {
        fn names(l: &[(&'static str, &'static str)]) -> Vec<&'static str> {
            l.iter().map(|r| r.0).collect()
        }
        assert_eq!(
            names(TRANSITION_LINES),
            crate::media::TRANSITIONS.split(", ").collect::<Vec<_>>()
        );
        assert_eq!(
            names(TEMPLATE_LINES),
            crate::browser::TEMPLATES
                .iter()
                .map(|t| t.0)
                .collect::<Vec<_>>()
        );
        // Every card line is a real kind, and every kind has a line (the schema's enum).
        let schema = serde_json::to_value(schemars::schema_for!(crate::cards::Kind)).unwrap();
        // A kind with a doc comment is a `const` under `oneOf`; the others share one `enum`.
        let kinds: HashSet<String> = schema["oneOf"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|v| match v.get("enum").and_then(Value::as_array) {
                Some(e) => e.clone(),
                None => vec![v["const"].clone()],
            })
            .filter_map(|v| v.as_str().map(String::from))
            .collect();
        assert_eq!(
            kinds,
            names(CARD_LINES).into_iter().map(String::from).collect()
        );
        for (name, camera, transition, look, _) in PRESETS {
            assert!(
                crate::media::camera(camera, (1080, 1920), 2.0, 30, 0).is_ok(),
                "{name}"
            );
            assert!(
                crate::media::transition(Some(transition), false, 30).is_ok(),
                "{name}"
            );
            assert!(crate::media::look(Some(look)).is_ok(), "{name}");
        }
        let v = list();
        let rows = v["recipes"].as_array().unwrap();
        let unique: HashSet<_> = rows
            .iter()
            .map(|r| (r["category"].to_string(), r["name"].to_string()))
            .collect();
        assert_eq!(unique.len(), rows.len(), "a name twice in one category");
        let sum: u64 = v["count"]
            .as_object()
            .unwrap()
            .iter()
            .filter(|(k, _)| *k != "total")
            .map(|(_, n)| n.as_u64().unwrap())
            .sum();
        assert_eq!(sum, v["count"]["total"].as_u64().unwrap());
        assert_eq!(sum as usize, rows.len());
    }

    #[test]
    fn a_preset_fills_only_what_the_scene_leaves_open() {
        let mut b: Brief = serde_json::from_value(json!({"tts": "none", "scenes": [
            {"script": "One.", "motion": "trailer"},
            {"script": "Two.", "motion": "trailer", "look": "mono"},
            {"script": "Three.", "motion": "news"}]}))
        .unwrap();
        apply(&mut b).unwrap();
        let s = b.scenes.unwrap();
        assert_eq!(
            (
                s[0].camera.as_deref(),
                s[0].transition.as_deref(),
                s[0].look.as_deref()
            ),
            (Some("crash_zoom"), None, Some("teal_orange"))
        );
        assert_eq!(
            (s[1].transition.as_deref(), s[1].look.as_deref()),
            (Some("dip"), Some("mono"))
        );
        assert_eq!(
            (s[2].camera.as_deref(), s[2].look.as_deref()),
            (Some("slow_push"), None)
        );
        assert!(s.iter().all(|x| x.motion.is_none()));
        let mut bad: Brief =
            serde_json::from_value(json!({"scenes": [{"script": "x", "motion": "wobble"}]}))
                .unwrap();
        assert!(apply(&mut bad).unwrap_err().contains("documentary"));
    }
}
