//! Brief `stick_figure: true` (docs/specs/stick-figure.md): a stick-figure video from a script in one call. Each scene
//! with words and no page of its own gets `html: "template:stick-figure"`, with a pose picked from its action words. A
//! brief with `script` and no `scenes` is cut into one scene a sentence first.

use crate::brief::Brief;
use serde_json::json;

/// The poses of the `stick-figure` template, each with the words that pick it (whole words, lower case). The first
/// pose with a word in the scene wins; none: `wave`. ponytail: a word list, not a parser; more words go here.
pub const POSES: [(&str, &[&str]); 4] = [
    (
        "run",
        &[
            "run", "runs", "ran", "running", "rush", "rushed", "hurry", "hurried", "race", "raced",
            "chase", "chased", "escape", "escaped", "fast", "quick", "quickly", "sprint",
            "sprinted",
        ],
    ),
    (
        "jump",
        &[
            "jump",
            "jumped",
            "jumps",
            "happy",
            "win",
            "wins",
            "won",
            "celebrate",
            "celebrated",
            "excited",
            "great",
            "hooray",
            "yay",
            "joy",
            "finally",
            "yes",
        ],
    ),
    (
        "think",
        &[
            "think", "thinks", "thought", "idea", "wonder", "wondered", "why", "how", "question",
            "remember", "learn", "learned", "plan", "maybe", "know", "puzzle", "puzzled",
        ],
    ),
    (
        "wave",
        &["hello", "hi", "welcome", "bye", "goodbye", "meet"],
    ),
];

/// The pose of a scene's words.
pub fn pose(words: &str) -> &'static str {
    let ws: Vec<String> = words
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect();
    POSES
        .iter()
        .find(|(_, keys)| ws.iter().any(|w| keys.contains(&w.as_str())))
        .map_or("wave", |(p, _)| p)
}

/// The script's sentences, for a brief with no scenes.
fn sentences(script: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for w in script.split_whitespace() {
        if !cur.is_empty() {
            cur.push(' ');
        }
        cur.push_str(w);
        if crate::captions::ends_sentence(w) {
            out.push(std::mem::take(&mut cur));
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

pub fn apply(b: &mut Brief) -> Result<(), String> {
    if b.stick_figure.take() != Some(true) {
        return Ok(());
    }
    if b.scenes.is_none() {
        let Some(script) = b.script.take().filter(|s| !s.trim().is_empty()) else {
            return Err("stick_figure needs `script` or `scenes`".into());
        };
        let scenes = sentences(&script)
            .into_iter()
            .map(|s| serde_json::from_value(json!({"script": s})))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        b.scenes = Some(scenes);
    }
    for s in b.scenes.iter_mut().flatten() {
        if s.script.trim().is_empty() || s.html.is_some() || s.overlay.is_some() {
            continue;
        }
        s.html = Some("template:stick-figure".into());
        // The walk in takes about a third of the scene (its words at 2.6 a second), so a short scene still shows
        // its pose: 0.6 to 2 s, a run at most 1 s.
        let p = pose(&s.script);
        let est = s.script.split_whitespace().count() as f64 / 2.6;
        let walk = (est * 0.35).clamp(0.6, if p == "run" { 1.0 } else { 2.0 });
        s.html_data = Some(json!({"pose": p, "walk": (walk * 10.0).round() / 10.0}));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_pick_the_pose_and_a_script_becomes_scenes() {
        assert_eq!(pose("Sam was late, so he ran to the bus."), "run");
        assert_eq!(pose("A random window."), "wave");
        assert_eq!(pose("He won! Hooray."), "jump");
        assert_eq!(pose("Then he had an idea."), "think");
        assert_eq!(pose("Hello, I am Sam."), "wave");
        assert_eq!(pose("The bus is red."), "wave");
        let mut b: Brief = serde_json::from_value(json!({"stick_figure": true,
            "script": "Hello, I am Sam. I was late, so I ran. Then I had an idea."}))
        .unwrap();
        apply(&mut b).unwrap();
        let s = b.scenes.as_ref().unwrap();
        assert_eq!(s.len(), 3);
        let poses: Vec<&str> = s
            .iter()
            .map(|x| x.html_data.as_ref().unwrap()["pose"].as_str().unwrap())
            .collect();
        assert_eq!(poses, ["wave", "run", "think"]);
        assert_eq!(
            s[1].html.as_deref(),
            Some(std::path::Path::new("template:stick-figure"))
        );
        assert!(b.script.is_none() && b.stick_figure.is_none());
        assert_eq!(
            s[0].html_data.as_ref().unwrap()["walk"],
            0.6,
            "a short scene walks in fast"
        );
        // A scene with its own page keeps it; no words at all is refused.
        let mut b: Brief = serde_json::from_value(json!({"stick_figure": true, "scenes": [
            {"script": "Hi.", "html": "template:counter", "html_data": {"to": 3}}]}))
        .unwrap();
        apply(&mut b).unwrap();
        assert_eq!(b.scenes.unwrap()[0].html_data.as_ref().unwrap()["to"], 3);
        let mut b: Brief =
            serde_json::from_value(json!({"stick_figure": true, "duration": 5})).unwrap();
        assert!(apply(&mut b).is_err());
    }
}
