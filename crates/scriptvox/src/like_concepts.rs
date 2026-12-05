//! `analyze <video> --like <brief> --concepts N` (docs/specs/like-concepts.md): N briefs with the reference's shape and
//! style and a new idea each (angle, hook, structure), from one call to the user's text row. The model gives words
//! only; the code copies the shape and the style from the style brief and checks that the ideas differ. `main` then
//! plans each brief, so each comes with its plan id and cost. Idea from OpenMontage's concept step; our own design and code.

use serde_json::{json, Value};

pub const MIN: usize = 2;
/// 3 at most: a thinking model on 64 tokens a second ends 3 concepts (9000 tokens) inside the 180 s of one call.
pub const MAX: usize = 3;
/// One answer that is not valid is asked again once.
pub const MAX_CALLS: u32 = 2;
/// The prompt is at most this long (the shape of 8 scenes and the fault of the answer before).
pub const PROMPT_CHARS: usize = 6000;
/// Room for a thinking model before its answer.
pub fn max_tokens(n: usize) -> u32 {
    3000 + 2000 * n as u32
}

pub const SYSTEM: &str = "You write short video concepts. Reply with one JSON object only.";

/// The words of a script.
fn words(s: &str) -> usize {
    s.split_whitespace().count()
}

/// Words a scene should have: the reference's own count, or 2.5 words a second of its length.
fn target(sc: &Value, secs: f64) -> usize {
    let s = sc["script"].as_str().unwrap_or("");
    if s.starts_with("Write about ") {
        (secs * 2.5).round().max(3.0) as usize
    } else {
        words(s).max(3)
    }
}

/// The prompt: the subject (or the person's topic) and the shape, one line per scene.
pub fn prompt(style: &Value, brief: &Value, n: usize, topic: Option<&str>) -> String {
    let heard = brief["scenes"].as_array().into_iter().flatten().any(|s| {
        s["script"]
            .as_str()
            .is_some_and(|t| !t.starts_with("Write about "))
    });
    let what = match topic {
        Some(t) => format!("The new video is about: {t}."),
        // The words say the subject better than a look at the frames.
        None if heard => {
            "The new videos keep the subject of the reference, which its words below show.".into()
        }
        None => format!(
            "The reference video is about: {}. The new videos keep this subject.",
            style["subject"].as_str().unwrap_or("its subject")
        ),
    };
    let lines: Vec<String> = brief["scenes"]
        .as_array()
        .into_iter()
        .flatten()
        .zip(style["scenes"].as_array().into_iter().flatten())
        .enumerate()
        .map(|(i, (sc, st))| {
            let secs = st["end"].as_f64().unwrap_or(0.0) - st["start"].as_f64().unwrap_or(0.0);
            let card = sc["card"]["kind"].as_str().unwrap_or("none");
            let words = match card {
                "list" | "steps" => "2 to 5 short items, at most 40 characters each",
                "diagram" => "2 to 4 box labels in the order the arrows go, at most 24 characters each",
                "none" => "an empty list",
                _ => "one title of at most 50 characters",
            };
            let script = sc["script"].as_str().unwrap_or("");
            let said = if script.starts_with("Write about ") {
                String::new()
            } else {
                format!(" The reference says: \"{script}\" (do not copy it).")
            };
            format!(
                "Scene {}: role {}, {:.1} s, about {} words; card {card}: card_words is {words}.{said}",
                i + 1,
                st["role"].as_str().unwrap_or("explain"),
                secs,
                target(sc, secs)
            )
        })
        .collect();
    format!(
        "{what}\nThe reference has this shape:\n{}\n\nWrite {n} different concepts for a new video with this shape: the \
         same number of scenes, each with its role, length and card kind. The concepts differ in the angle (the point \
         of view), the hook (the first sentence) and the structure (for example problem and fix, myth and fact, a \
         list, a story, a question). Plain words, short sentences, no names of real people or brands, no numbers you \
         cannot be sure of.\nReply with JSON: {{\"concepts\": [{{\"angle\": \"...\", \"structure\": \"...\", \"hook\": \
         \"the first sentence, at most 80 characters\", \"scenes\": [{{\"script\": \"what the voice says\", \
         \"card_words\": [\"...\"]}}]}}]}}. The hook is also the start of the first scene's script.",
        lines.join("\n")
    )
}

/// The concepts of an answer, each a brief: the style brief with new scripts and card words, the `duration` left out
/// (the length follows the voice). An answer is valid only when each concept has every scene, the hooks and the angles
/// differ, and each brief loads.
pub fn build(
    answer: &str,
    brief: &Value,
    n: usize,
    check: &std::path::Path,
) -> Result<Vec<(Value, Value)>, String> {
    let v = crate::text_rows::first_json(answer).ok_or("the answer holds no JSON object")?;
    let list = v["concepts"]
        .as_array()
        .ok_or("the answer has no `concepts` list")?;
    if list.len() != n {
        return Err(format!("the answer has {} concepts, not {n}", list.len()));
    }
    let scenes = brief["scenes"].as_array().cloned().unwrap_or_default();
    let mut out = vec![];
    let mut seen: Vec<(String, String)> = vec![];
    for (k, c) in list.iter().enumerate() {
        let at = |e: String| format!("concept {}: {e}", k + 1);
        let text = |key: &str, max: usize| -> Result<String, String> {
            let s = c[key].as_str().unwrap_or("").trim().to_string();
            if s.is_empty() || s.chars().count() > max {
                return Err(at(format!(
                    "`{key}` is empty or longer than {max} characters"
                )));
            }
            Ok(s)
        };
        let (angle, hook, structure) = (
            text("angle", 200)?,
            text("hook", 80)?,
            text("structure", 80)?,
        );
        let key = (angle.to_lowercase(), hook.to_lowercase());
        if seen.iter().any(|s| s.0 == key.0 || s.1 == key.1) {
            return Err(at(
                "its angle or hook is the same as another concept's: each concept needs its own"
                    .into(),
            ));
        }
        seen.push(key);
        let got = c["scenes"]
            .as_array()
            .ok_or_else(|| at("no `scenes` list".into()))?;
        if got.len() != scenes.len() {
            return Err(at(format!("{} scenes, not {}", got.len(), scenes.len())));
        }
        let mut b = brief.clone();
        b.as_object_mut().map(|o| o.remove("duration"));
        let mut total = 0;
        for (i, (sc, new)) in scenes.iter().zip(got).enumerate() {
            let script = new["script"].as_str().unwrap_or("").trim();
            if script.is_empty() || script.chars().count() > 600 {
                return Err(at(format!(
                    "scene {}: the script is empty or over 600 characters",
                    i + 1
                )));
            }
            total += words(script);
            let cw: Vec<String> = new["card_words"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|w| w.as_str())
                .map(|w| w.trim().chars().take(50).collect::<String>())
                .filter(|w| !w.is_empty())
                .collect();
            let s = &mut b["scenes"][i];
            s["script"] = json!(script);
            if let Some(kind) = sc["card"]["kind"].as_str() {
                let kind = if kind == "title" || cw.len() >= 2 {
                    kind
                } else {
                    "title"
                };
                if let Some(card) = crate::like_style::card(kind, &cw) {
                    s["card"] = card;
                }
            }
            let role = sc["note"]
                .as_str()
                .unwrap_or("")
                .replace(" Write your own words.", "");
            s["note"] = json!(format!("{role} Concept {}: {angle}", k + 1));
        }
        std::fs::write(check, b.to_string()).map_err(|e| e.to_string())?;
        crate::brief::Brief::load(check).map_err(|e| at(format!("the brief is not valid: {e}")))?;
        out.push((
            b,
            json!({"angle": angle, "hook": hook, "structure": structure, "words": total}),
        ));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn starter() -> (Value, Value) {
        let brief = json!({"aspect": "9:16", "duration": 10.0, "captions": "pop", "accent": "#F2E600", "scenes": [
            {"script": "Write about 13 words for this scene.", "card": {"kind": "title", "text": "Your title"}, "note": "Role: hook."},
            {"script": "Write about 13 words for this scene.", "card": {"kind": "list", "items": ["a", "b"]}, "note": "Role: proof."}]});
        let style = json!({"subject": "rain gardens in cities", "scenes": [
            {"start": 0.0, "end": 5.0, "role": "hook"}, {"start": 5.0, "end": 10.0, "role": "proof"}]});
        (brief, style)
    }

    fn concept(hook: &str, angle: &str) -> String {
        format!(
            r#"{{"angle":"{angle}","structure":"problem and fix","hook":"{hook}","scenes":[
            {{"script":"{hook} Roofs and roads send rain to the drains.","card_words":["Where rain goes"]}},
            {{"script":"A rain garden holds the water and the soil cleans it.","card_words":["Fewer floods","Cleaner water"]}}]}}"#
        )
    }

    #[test]
    fn the_prompt_holds_the_shape_and_the_subject() {
        let (b, s) = starter();
        let p = prompt(&s, &b, 3, None);
        assert!(p.contains("rain gardens in cities"));
        assert!(p.contains("Scene 2: role proof, 5.0 s, about 13 words; card list"));
        assert!(prompt(&s, &b, 3, Some("bike lanes")).contains("about: bike lanes"));
    }

    #[test]
    fn concepts_keep_the_style_and_must_differ() {
        let (b, _) = starter();
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("c.json");
        let two = format!(
            r#"<think>{{ plan }}</think>{{"concepts":[{},{}]}}"#,
            concept("Where does rain go?", "the drain"),
            concept("Your street floods.", "the home owner")
        );
        let got = build(&two, &b, 2, &f).unwrap();
        assert_eq!(got.len(), 2);
        let (c, info) = &got[1];
        assert_eq!(c["accent"], "#F2E600");
        assert!(c["duration"].is_null());
        assert_eq!(c["scenes"][0]["card"]["text"], "Where rain goes");
        assert_eq!(
            c["scenes"][1]["card"]["items"],
            json!(["Fewer floods", "Cleaner water"])
        );
        assert_eq!(info["hook"], "Your street floods.");
        // The same hook twice, a missing concept or a missing scene: not valid.
        let same = format!(
            r#"{{"concepts":[{},{}]}}"#,
            concept("Where does rain go?", "a"),
            concept("Where does rain go?", "b")
        );
        assert!(build(&same, &b, 2, &f).unwrap_err().contains("same"));
        assert!(build(&two, &b, 3, &f).unwrap_err().contains("not 3"));
        let short = two.replacen(
            r#",
            {"script":"A rain garden"#,
            r#"],"x":[{"script":"A rain garden"#,
            1,
        );
        assert!(build(&short, &b, 2, &f).is_err());
    }
}
