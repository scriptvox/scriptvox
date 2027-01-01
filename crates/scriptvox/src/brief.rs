//! The brief: one JSON file that describes a video (`make --brief f`). CLI
//! flags override its fields. `scriptvox schema brief` prints its JSON Schema.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// One spoken line of a dub, on the base video's own times.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Line {
    /// Seconds from the start of the base video.
    pub start: f64,
    /// When the source line ends. The new line may run past it into the gap before the next line.
    pub end: f64,
    /// The words to say.
    pub text: String,
    /// Another voice for this line: a voice id of the same engine (`scriptvox voices`), for a second speaker.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voice: Option<String>,
}

/// One scene: its narration and, optionally, its own visual.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Scene {
    /// The narration of this scene. Leave it out, with `seconds`, for a scene with no words.
    #[serde(default)]
    pub script: String,
    /// For a scene with no `script`: how long its picture shows, in seconds (0.2 to 600). No voice and no caption; any `music` plays on. A scene with a script takes the time of its words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seconds: Option<f64>,
    /// A clip or photo for this scene, inside the project, relative to the brief.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub media: Option<PathBuf>,
    /// Where `media` starts playing, in seconds, when it is a clip. Default: its start.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub media_from: Option<f64>,
    /// Where that clip stops, in seconds. Past it the clip slows or holds its last frame, and never runs on into what
    /// comes next in the file. Default: its end.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub media_to: Option<f64>,
    /// The sound of this scene's own `media` clip: `none` (default, the clip is silent), `under` (quiet, about 12 dB
    /// under the voice) or `keep` (at the voice's level, lowered while the voice speaks). It is the same part of the
    /// file as the picture, at the clip's own speed. Generated video can use `under` on a row with audio. Not for stock or open images.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sound: Option<String>,
    /// A stock search term for this scene (Pexels or Pixabay with a key, else Commons and Internet Archive).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stock: Option<String>,
    /// A search term for a free picture for this scene, found with no key through `media search`. Each picture keeps its own
    /// licence in credits.txt and in export; its terms do not stop the run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub open_image: Option<String>,
    /// An AI video clip for this scene, made by a generator row (costs money; `plan` prices it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generate: Option<GenScene>,
    /// Motion text over this scene: title, stat, lower_third, list, bars, line, formula, code, diff, terminal, plot, quote, compare, donut,
    /// timeline, table, number_line, diagram, steps, progress or gauge.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card: Option<crate::cards::Card>,
    /// Or 1 to 4 cards that show one after the other in this scene, never two together, in time order. Each is a
    /// `card` with its own start, `on` (a spoken word) or `at` (seconds from the scene's start), and its own `hold`;
    /// a card ends 0.2 s before the next starts. With no times the cards share the scene evenly. Not with `card`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cards: Option<Vec<crate::cards::Card>>,
    /// A camera move made by scriptvox on this scene's clip or photo, the same every time. Zooms: `push_in`, `pull_out`,
    /// `slow_push`, `ken_burns`, `crash_zoom`, `crash_out`, `punch_in`, `zoom_steps`, `pull_back_reveal`, `breathe`,
    /// `bounce_in`. Moves: `pan_left`, `pan_right`, `tilt_up`, `tilt_down`, `drift`, `crane_up`, `crane_down`,
    /// `orbit_left`, `orbit_right`, `whip_left`, `whip_right`, `whip_up`, `whip_down`, `shake`, `handheld`. Turns:
    /// `dutch_angle`, `roll_left`, `roll_right`, `spin_settle`. Focus: `rack_focus`, `rack_out`, `split_diopter`. Layers:
    /// `parallax`, `float`, `dolly_zoom`, `dolly_in`; on a photo, with `scriptvox setup depth`, `parallax`, `dolly_zoom`
    /// and `dolly_in` (a 3D push in) move 3 depth layers (else a flat split or zoom, with a note). A zoom takes a focus point, `ken_burns@0.7,0.3` (x, y as fractions). `scriptvox recipes --motion` gives one line each. Generated clips
    /// need it: their own camera words barely move (measured on Wan 2.2 5B).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub camera: Option<String>,
    /// A motion preset: a camera move, a transition into the scene and a look under one name. `documentary`, `trailer`,
    /// `vlog`, `noir`, `dream`, `action`, `tech`, `luxury`, `news`, `horror`, `nature`, `sports`, `music_video`,
    /// `memory`, `product`, `suspense`, `travel`, `reveal`, `impact`, `calm` (`scriptvox recipes --motion` lists what
    /// each sets). The scene's own `camera`, `transition` and `look` win; the first scene takes no transition.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub motion: Option<String>,
    /// This scene's own colour look, on top of the video's `look`: `warm`, `cool`, `film`, `punchy`, `mono`, `sketch`, `lineart`, any other
    /// name of the brief `look`, or a `.cube`
    /// file. The grade changes in time, scene by scene. With `look_area` it covers only that part of the frame.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look: Option<String>,
    /// With `look`: the part of the frame it covers, `[x, y, w, h]` as fractions of the frame (0 to 1), for example
    /// `[0, 0, 0.5, 1]` for the left half.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look_area: Option<[f64; 4]>,
    /// A smaller picture over this scene (a speaker over slides, a detail over a wide shot). Its own sound is not used.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inset: Option<Inset>,
    /// A full-frame layer with a transparent background over this scene, inside the project, relative to the brief: a
    /// WebM (VP8 or VP9 with alpha), a MOV (ProRes 4444 or Animation) or a PNG, for example a Manim, Remotion or
    /// HyperFrames render. It fits the frame without stretching and starts with the scene; captions stay on top. Its
    /// own sound is not used. A file with no alpha is refused, as it would hide the scene.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overlay: Option<PathBuf>,
    /// An HTML page inside the project, relative to the brief, drawn over this scene as a layer with alpha by the
    /// opt-in browser part (`scriptvox setup browser`). Its CSS animations, Web Animations and requestAnimationFrame
    /// follow the scene's clock from 0. It may load only files of the project, never the network. Not with `overlay`.
    /// Also `template:<name>`, or `pack:<pack>/<file>.html` from `scriptvox packs`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub html: Option<PathBuf>,
    /// With `html: "template:<name>"`: the template's data, as JSON (`docs/specs/scene-html.md`). Templates:
    /// kinetic-title {text, mark}, counter {from, to, label, prefix, suffix, decimals, seconds}, bars {title, items:
    /// [{label, value}], unit}, lower-third {name, role}, list-reveal {title, items, each}, progress-ring {value, label},
    /// mask-reveal {text}, stick-figure {text, walk, pose: wave, run, jump or think}, lottie {file: a Lottie JSON of the project or `pack:<pack>/<file>.json`, fit: contain or cover,
    /// speed, loop}, map {file: a GeoJSON of the project, title, seconds}, 3d {shape: knot, torus, box, sphere or card,
    /// color, image (a picture of the project on the shape), spin (turns in 5 s), title}, page-zoom {image: a picture of the project, such as `capture`'s page.png, zoom: [x, y, w, h] as
    /// fractions, label, cursor, hold, zoom_s}, typewriter {text, cps}, word-pop {text, mark, each}, slam-title {text,
    /// sub}, split-title {top, bottom}, glitch-title {text, seconds}, marker-highlight {text, mark: index or [first,
    /// last]}, wipe-panel {text, hold, color}, iris-reveal {x, y, seconds, color}, letterbox {ratio, title}, countdown
    /// {from, each, label, end}, callout {x, y, text}, highlight-box {box: [x, y, w, h], label, dim}, circle-mark {x,
    /// y, r, label}, map-pin {pins: [{x, y, label}], each}, split-screen {first, second: pictures of the project,
    /// first_label, second_label}, ticker {label, text or items, speed}, sticker {text, x, y, angle, round}, before-after {before, after: pictures of the project, before_label,
    /// after_label}, quote-card {text, author}, timeline {items: [{when, what}] or text, each}, chat-bubbles {messages:
    /// [{from: "me" or a name, text}], each}, spotlight {points: [[x, y]], labels, r, each}, logo-reveal {image: a logo
    /// of the project, title, subtitle}. Points
    /// and boxes are fractions of the frame. Each also takes `lang` and `accent` (#rrggbb).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub html_data: Option<serde_json::Value>,
    /// A talking head for this scene, from one picture (opt-in part, `scriptvox setup presenter`): the face speaks the
    /// scene's own words in the scene's voice, and the clip is the scene's picture. Not with `media`, `stock`,
    /// `open_image` or `generate`; the scene needs a `script`. Slow: about 4 s of CPU a frame at 25 fps.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub presenter: Option<Presenter>,
    /// Another speaker for this scene: a voice id of the same engine (`scriptvox voices`), for a dialogue. The open `selfhost`
    /// voice has one speaker and refuses this.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voice: Option<String>,
    /// The transition into this scene, instead of the video's `transition`. Same names. Not on the first scene.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transition: Option<String>,
    /// A note for whoever edits the brief, such as what to put in this scene (`analyze --like --per-shot` writes
    /// them). Nothing reads it while making the video.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

/// The first of a brief's `script_file` and cutaway files that lies outside the project folder.
pub fn file_outside_project(b: &Brief) -> Option<PathBuf> {
    let root = std::path::Path::new(".").canonicalize().ok()?;
    b.script_file
        .iter()
        .chain(b.captions_file.iter())
        .chain(b.cutaways.iter().filter_map(|c| c.file.as_ref()))
        .map(|p| p.canonicalize().unwrap_or_else(|_| lexical(&root.join(p))))
        .find(|p| !p.starts_with(&root))
}

/// A path that does not exist is judged by its words (`..` taken back), not skipped: else `../../etc/hostname` gave
/// "cannot read" on macOS and "outside" on Linux, and the answer told whether a file outside the project exists.
fn lexical(p: &std::path::Path) -> PathBuf {
    use std::path::Component;
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            c => out.push(c),
        }
    }
    out
}

/// A picture over the base video for a few seconds (brief `cutaways`). The base video's own sound plays on.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Cutaway {
    /// Seconds of the base video where it starts.
    pub at: f64,
    /// How long it shows, 0.5 s or more. A clip shorter than this holds its last frame.
    pub seconds: f64,
    /// A clip or still inside the project, relative to the brief. Or `prompt`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<PathBuf>,
    /// Or the shot to make with a generator row (the plan prices it). The brief's `style` goes at its end.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt: Option<String>,
    /// A row from `scriptvox providers`. Default: the cheapest ready row that fits the shape, which can be a paid row.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// A still from an image row instead of a clip: far faster.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub still: Option<bool>,
}

/// Scene `presenter`: the picture that speaks (docs/specs/presenter.md).
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Presenter {
    /// A picture with one face that looks at the camera, inside the project, relative to the brief (up to 2 megapixels).
    pub picture: PathBuf,
    /// Whose face it is: `own` (your face), `generated` (a picture ScriptVox made in this project) or a consent file
    /// of the person, relative to the brief (kept as its sha256 only). Required.
    pub consent: String,
    /// Keep the head still: only the face moves. Default false (a small head motion with the voice).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub still: Option<bool>,
}

/// A picture in picture.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Inset {
    /// A clip or photo inside the project, relative to the brief.
    pub file: PathBuf,
    /// `top_right` (default), `top_left`, `bottom_right` or `bottom_left`. The bottom ones stay above the captions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub corner: Option<String>,
    /// Share of the frame width, 0.2 to 0.6. Default 0.4.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<f32>,
}

/// One fact of the script and where it comes from.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Source {
    /// The fact as the script states it, for example "Revenue grew 42 percent in 2025".
    pub text: String,
    /// Where it comes from: a page (`https://...`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// The name of the source: a report, a book, a person. Give `url`, `title` or both.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// The short name of who published it ("Wikipedia", "NASA"): the name that a `sources_card` shows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub publisher: Option<String>,
}

impl Source {
    /// What is wrong with this source, if anything. Nothing is fetched: this checks the form only.
    pub fn problem(&self) -> Option<String> {
        let t = self.text.trim();
        if t.is_empty() || t.chars().count() > 300 {
            return Some("`text` is the fact in 1 to 300 characters".into());
        }
        let url = self.url.as_deref().map(str::trim).filter(|u| !u.is_empty());
        let title = self
            .title
            .as_deref()
            .map(str::trim)
            .filter(|u| !u.is_empty());
        if url.is_none() && title.is_none() {
            return Some(format!("\"{t}\" has no `url` and no `title`"));
        }
        if let Some(u) = url {
            if !(u.starts_with("https://") || u.starts_with("http://"))
                || u.contains(char::is_whitespace)
            {
                return Some(format!(
                    "`url` of \"{t}\" is not a web address (https://...)"
                ));
            }
        }
        None
    }

    /// One line for credits.txt.
    pub fn credit(&self) -> String {
        let from = [self.title.as_deref(), self.url.as_deref()]
            .into_iter()
            .flatten()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(", ");
        format!("Source: {} ({from})", self.text.trim())
    }
}

/// A generated clip: what to show, and optionally which row, how long and a first frame.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct GenScene {
    /// The shot: subject, action, camera, light, style.
    pub prompt: String,
    /// A row from `scriptvox providers` (generators). Default: the cheapest row with a key that fits the aspect.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// Clip length to ask for. Default: the scene narration length, estimated from its words. Up to 30 s above the
    /// row's longest clip: a chain of clips, each from the last frame of the one before (needs image to video).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seconds: Option<f64>,
    /// A still picture from an image row instead of a clip: far faster (about 10 s against minutes), with a slow push-in
    /// or the scene's `camera`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub still: Option<bool>,
    /// A first-frame image inside the project, relative to the brief (image to video).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image: Option<PathBuf>,
    /// Reference pictures after image and before the cast, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ref_images: Vec<PathBuf>,
    /// Voice samples before the cast, in order. Each needs a voices add consent record.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ref_voices: Vec<PathBuf>,
    /// Or a prompt for a first frame: an image row makes it, then the clip starts from it (image to video).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_frame: Option<String>,
    /// The picture the clip ends on, inside the project, relative to the brief. Needs `image` or `first_frame`, and a
    /// row with `takes_last_frame` in `scriptvox providers`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_frame: Option<PathBuf>,
    /// `false`: this scene leaves out the brief's `character` or `characters` (a skyline, a chart, an empty room).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub character: Option<bool>,
    /// Which of the brief's `characters` are in this scene, by name (up to 4 pictures for stills or first frames, or max_references for direct video). Default: all of them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub who: Vec<String>,
    /// Which take this scene uses (1 to the brief's `takes`). Default 1. `resume <run> --take 3=2` sets it; a take that
    /// was made already comes back free.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub take: Option<u32>,
}

/// The same person or thing in every generated scene.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Character {
    /// The name scenes use in `who` (brief `characters`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Describe them: an image row makes one reference picture, once, and keeps it. Clip prompts carry these words too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt: Option<String>,
    /// A picture of them inside the project, relative to the brief (PNG, JPEG or WebP). Add `prompt` when the video has
    /// clips: a clip row reads words only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<PathBuf>,
    /// A turnaround: more pictures of the same person from other angles, made by the image row from the reference
    /// picture, and a sheet of all of them. A number 1 to 3: side, back, three quarters, in that order. A list of 1 to
    /// 9 angle names: those angles, in your order (left and right are as seen in the picture). Every still and first
    /// frame then gets the reference and the first 3 views, so put the angles your shots need first. A picture takes at
    /// most 4 references in all.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub views: Option<Views>,
    /// What it is (licence backlog row 23): `person` (default), `place` (one wide picture with no people; no `views`) or
    /// `object` (the object alone on plain light grey; `views` as a number only). The same mechanism: one reference
    /// picture kept for every scene that names it in `who`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<Kind>,
    /// A saved persona by name (`scriptvox persona list`): its first picture is `file`, its `about` is `prompt`, and
    /// its voice and look fill the brief's `tts`, `voice` and `look` when the brief has none. A field set here wins.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub persona: Option<String>,
    /// Voice reference on rows that accept one. Requires a consent record for this sample.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voice_sample: Option<PathBuf>,
    /// Set by scriptvox when the brief loads: the persona's content hash. A change to the persona changes the plan id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub persona_sha256: Option<String>,
}

/// What a character is (`Character::kind`).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Person,
    Place,
    Object,
}

impl Character {
    /// A person unless the brief says otherwise.
    pub fn is_person(&self) -> bool {
        matches!(self.kind, None | Some(Kind::Person))
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Brief {
    /// The narration. Pause tags like `[pause 1.5]` are allowed (0.1 to 10 s each; a pause at the end holds the picture and the music), and delivery cues like `[whisper]` for a voice whose row takes them (`takes_tags` in `scriptvox voices`). Use this or `script_file`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub script: Option<String>,
    /// Scenes in order: each with its narration and its own clip, photo or stock term.
    /// Cuts fall on scene boundaries. Use this, `script` or `script_file`. A scene with `seconds` and no `script` has no words: its picture shows for that time, with no voice and no caption (a reel with music only: every scene with `seconds`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scenes: Option<Vec<Scene>>,
    /// A dub on the times of the base video: each line starts at its own `start` and fits its own time. Needs
    /// `base_video`. Use this in place of `script`, `script_file` and `scenes`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lines: Option<Vec<Line>>,
    /// A text file with the narration, relative to the brief.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub script_file: Option<PathBuf>,
    /// en, ar, es, fr, de, pt or id (`scriptvox voices` lists them), or one of about 60 more with a local voice (`setup voice-mms --lang <code>`). Default: detected from the script.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lang: Option<String>,
    /// TTS engine: edge, elevenlabs, kokoro, kokoro-rust, mms (a local voice of one more language, `setup voice-mms`), selfhost (an open voice on your own GPU service), or none: no voice, the script runs
    /// as captions at reading pace over the picture and any music. `reveal` captions suit it; for words as the main picture add
    /// `"caption_at": "middle"` and `"caption_size": 160` (at the bottom and normal size they are small, eval 7 Dec).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tts: Option<String>,
    /// With tts elevenlabs, eleven_v4 acts [directions] in each scene and leaves them out of captions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tts_model: Option<String>,
    /// Voice id from `scriptvox voices`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voice: Option<String>,
    /// Target length in seconds; the narration is fitted before render. An `outro` comes after it and adds its own `seconds` (2.5 by default): for a hard limit, such as 15 s, give the limit minus the outro. A brief with `duration` and no script, script_file, scenes or lines is a video with no words of that length (picture and `music` only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration: Option<f64>,
    /// 9:16, 16:9, 1:1, 4:5, 3:4, 4:3, 2:3 or 21:9. Generated clips are asked as 9:16 (tall shapes) or 16:9 (wide shapes) and
    /// cropped to the frame.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aspect: Option<String>,
    /// The short side of the frame in px: 720, 1080 (default), 1440 or 2160, for every `aspect` (16:9 at 2160 is 3840x2160). Text, cards, logo and outro follow it; a smaller clip is scaled up. `plan` gives the render time and disk use.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<u32>,
    /// Frames per second of the video: 24 (film; generated clips at 24 play frame for frame), 25, 30 (default) or 60.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fps: Option<u32>,
    /// Folder of your own clips and stills, inside the project, relative to the brief.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub media: Option<PathBuf>,
    /// Stock search terms, one per shot, or `auto`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stock: Option<Vec<String>>,
    /// A headline shown big for the first 1.6 seconds (the hook).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hook: Option<String>,
    /// Caption style: `karaoke` (default: up to two lines, the spoken word lights up) , `pop` (1 to 3 big words
    /// at a time, each page pops in), `reveal` (up to 3 lines, no box, each word appears when it is said) or `none`
    /// (no captions in the picture; the SRT and VTT files are still written). Or a look, which also fills the caption
    /// fields and `accent` the brief does not set: clean, panel, punch, quiet, news, neon, type, bold, soft, contrast.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub captions: Option<String>,
    /// The transition between shots: `fade` (default, 0.25 s), `slide`, `cut`, `wipe`, `push`, `cover`,
    /// `dissolve`, `blur`, `circle`, `dip` (through black), `flash` (through white), `pixel`, `radial`, `wind`, `zoom`,
    /// `reveal`, `iris`, `split`, `slice` or `rise`.
    /// Sideways moves follow the reading direction. A scene's own `transition` wins for the cut into that scene.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transition: Option<String>,
    /// The colour look of the picture: `natural` (default), `warm`, `cool`, `film` (softer colour, more contrast,
    /// a vignette), `punchy` (more contrast and colour), `mono`, `sketch` (grey pencil strokes on light paper), `lineart`
    /// (dark lines on white), `teal_orange`, `bleach`, `noir`, `sepia`, `faded`, `neon`, `golden`, `day_for_night`, `muted`,
    /// `high_key`, `low_key`, `duotone` (`scriptvox recipes --motion` gives one line each), or a `.cube` 3D LUT file relative to the brief (a grade
    /// from your colourist). Captions and cards keep their colours.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look: Option<String>,
    /// Built-in sound effects: a whoosh into each scene cut, a pop when a card appears, ticks while a stat counts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sfx: Option<bool>,
    /// `beat`: each scene boundary moves to the nearest beat of the music bed when that beat is at most 0.25 s away;
    /// the picture, the scene's card and the whoosh move, the voice and the captions do not. Needs `scenes` and
    /// `music` as a built-in bed with a beat (`pulse`) or a music file in the project. A boundary with no beat near,
    /// or a bed with no steady beat, stays where it was; the result's `cut_on` lists each boundary.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cut_on: Option<String>,
    /// Upscale each generated clip with an upscale row (SeedVR2 3B on your own GPU service): a 704x1280 Wan clip comes back
    /// as 1080x1920 with real detail instead of plain scaling. Adds about a minute per clip.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub upscale: Option<bool>,
    /// Smooth motion for each generated clip with an interpolate row (RIFE on your own GPU service): new frames between
    /// the clip's own, 24 to 48 fps. A clip a little short for its scene then plays up to 2 times slower without
    /// a stutter (24 fps clips: 1.43 times at most). Adds about half a minute per clip.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub smooth: Option<bool>,
    /// Sound for each video scene from its own picture (MMAudio on your own GPU service), low under the voice. The
    /// terms of the model are in `providers` and in `metadata.json`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ambience: Option<bool>,
    /// calm, pulse, library:<name> (a song with a free licence, `scriptvox media music` lists them), a music file in the project, an https address, or none. Any song or media file can be used (mp3, m4a, wav, or a video for its sound): the choice and the responsibility are yours. A file shorter than the video starts again, and the music fades out in the last second. An address: `make` downloads its sound one time through `fetch` (run `scriptvox setup fetch` first), and `plan` lists the download.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub music: Option<String>,
    /// The start of the cut of a music file or of music from an address: seconds as a number (`12.5`) or as text (`"12.5"`), or a clock (`"0:12"`).
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "seconds_text"
    )]
    #[schemars(with = "Option<SecondsOrClock>")]
    pub music_from: Option<String>,
    /// The end of that cut, in the same forms.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "seconds_text"
    )]
    #[schemars(with = "Option<SecondsOrClock>")]
    pub music_to: Option<String>,
    /// A video to re-voice: it plays from the start under the new narration, and its own sound is dropped
    /// (translate: transcribe it with `scriptvox analyze --transcript`, write the new script, set `lang`). Give the
    /// narration as `script` or `script_file`, not `scenes`: the base video replaces the other visuals.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_video: Option<PathBuf>,
    /// The base video's own sound under the new voice: `none` (default), `keep` (all of it, low and ducked) or
    /// `background` (its voice removed by a stem row, so the music and ambience stay: a dub). Replaces the
    /// music bed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_sound: Option<String>,
    /// Pictures over `base_video` at its own times, each a file or a generated shot: one plan prices them all, then
    /// they go over the video with its own sound and captions on top. Needs `base_video`, and no script, scenes or lines.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cutaways: Vec<Cutaway>,
    /// Written forms the voice says another way, `{"ACME": "A C M E"}`, or with IPA between slashes and then the respelled form, `{"Doha": "/ˈdoʊhə/ doh-ha"}` (a voice with `takes_ipa` says the IPA). The captions keep the written form. A brand file
    /// may hold this.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub say: BTreeMap<String, String>,
    /// How far any bed sits under the voice: `quiet`, `normal` (default) or `loud`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub music_level: Option<String>,
    /// The plain background, when a scene has no picture: `dusk` (default, purple to yellow), `night`, `ocean`, `forest`,
    /// `sand`, `slate`, or 2 or 3 of your colours as `#0b1020,#1b2a4a`. It moves slowly.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<String>,
    /// `true`: a waveform that follows the video's own sound (voice and music as heard), in the `accent` colour, over
    /// the plain background of the scenes with no picture and no card. For a podcast clip or a voice-only video. It
    /// stays clear of the captions. Needs sound: a voice, a narration or music.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waveform: Option<bool>,
    /// `true`: a thin bar along the bottom edge that fills from left to right over the video, in the `accent` colour,
    /// so a viewer sees how much is left. It ends where an `outro` starts. It sits under the captions' bottom margin.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub progress: Option<bool>,
    /// `true`: motion blur on the picture. Each frame is blended with the one before and after it (1, 2, 1), so a
    /// moving shot, a camera move or a fast pan smears as a camera would show it. A still picture does not change.
    /// Captions, cards and `html` layers stay sharp: they go on after it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub motion_blur: Option<bool>,
    /// How the music makes room for the voice: `full` (default: the whole bed goes about 9 dB down while the voice
    /// speaks) or `band` (only the middle of the music, 300 Hz to 4 kHz where speech lives, goes down; its bass and
    /// shine stay).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duck: Option<String>,
    /// A look added to the end of every `generate` prompt, so the clips of a video or a series look alike. For example
    /// "ink illustration, muted colours, soft morning light". Name the result, not the making.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<String>,
    /// A seed for every generated still and clip: the same seed and brief give the same pictures on rows that take one
    /// (`takes_seed` in `scriptvox providers`, today the local image row). The plan says when a row does not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed: Option<u64>,
    /// How `make` picks a video row for a `generate` scene with no `model`: `price` (default, the cheapest), `speed` (the
    /// shortest measured time, `takes_s`) or `quality` (the most clip checks passed on this machine). The plan's
    /// `picked:` text shows the score parts; `scriptvox providers --kind video --rank --prefer <x>` lists them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prefer: Option<String>,
    /// Takes (2 to 4): each generated scene is made that many times, a contact sheet shows them side by side, and
    /// `resume <run> --take <scene>=<take>` picks another at no cost. Each take costs as much as the scene. Scenes that
    /// start from a picture or a character have one take.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub takes: Option<u32>,
    /// Generated clip jobs on network rows that `make` keeps going at once: 1 to 32, default 4 (or one per server of a
    /// row with more `bases`). Set it to the servers and their `WORKERS` you have: more only waits in their queue. The
    /// spend cap and the plan approval hold as before; the plan and the result give the count (`generate_at_once`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parallel: Option<u32>,
    /// With `takes`: a vision service (`SCRIPTVOX_VISION_URL`; under `--local-only` one on this machine) scores each
    /// take of a scene against its prompt and words (0 to 10, one reason), and the video uses the best. Scores and
    /// reasons go into `takes.json`. A scene with its own `take` (`resume --take`) is not judged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub judge_takes: Option<bool>,
    /// The brand's font for captions, cards and the hook: a TTF or OTF file inside the project, relative to the brief.
    /// It must hold every letter of the script. You answer for its licence.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font: Option<PathBuf>,
    /// Your own recorded narration (wav, mp3, m4a or flac) instead of a voice: no TTS. Keep `script` as the words said:
    /// captions follow them, exactly with a speech to text row, else at an even pace. The file sets the length, so
    /// no `duration`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub narration: Option<PathBuf>,
    /// A voice sample to clone (wav or mp3 inside the project), with `tts: selfhost`: the open voice on your own GPU
    /// service speaks the script in that voice. It needs a consent record first (`scriptvox voices add --sample f
    /// --own`, or `--consent <proof>` for another person). The result says the voice is an AI clone.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voice_sample: Option<PathBuf>,
    /// Caption cues to burn instead of the ones made from the voice, inside the project: the cue file `scriptvox captions
    /// <run>` writes (JSON with each word's time), or an SRT (its words share each cue's time). One cue is one caption
    /// page. A cue file made for other spoken words is not used: the captions then follow the voice, with a warning.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub captions_file: Option<PathBuf>,
    /// Where captions sit: `bottom` (default), `middle` (lower middle, a common short-form place) or `top`. `middle` and
    /// `top` need a video with no `hook` and no scene `card`, which use that space. Off the faces, page by page: make it
    /// with `captions` `none`, then `scriptvox edit <video> --captions-file <run>/words.json --caption-size large@auto`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub caption_at: Option<String>,
    /// The case of the caption words: `upper` (all capitals), `lower`, or `mixed` (default: as the script is written).
    /// Only the captions change; the cards, the hook and the words file keep the script's case.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(extend("enum" = ["upper", "lower", "mixed", null]))]
    pub caption_case: Option<String>,
    /// How big the captions are: `small` (four fifths), `normal` (default), `large` (five quarters), or a percent of
    /// normal from `"50%"` to `"200%"`, for example `"115%"`. The lines are measured again at the new size, so they
    /// still fit the frame. The hook, the cards and `captions_second` keep their size.
    /// A bare number is read as a percent: 115 is `"115%"`.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "size_text"
    )]
    pub caption_size: Option<String>,
    /// A black outline around the caption letters, in px on a 1080 px short side: 0 to 12 (it follows the frame's
    /// size). Default: none inside the box; with `caption_box` 0, a tenth of the caption size.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub caption_outline: Option<f64>,
    /// The black box behind the captions, as its opacity: 0 is no box, 1 is solid black. Default 0.65. Not for
    /// `captions` `reveal`, which has no box. With no box, the gate `contrast` warns when the letters cannot be
    /// read on the picture.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub caption_box: Option<f64>,
    /// The caption words' colour, `#RRGGBB` (default white). The spoken word keeps `accent` (yellow by default):
    /// yellow words need another `accent`.
    #[serde(
        default,
        alias = "caption_color",
        skip_serializing_if = "Option::is_none"
    )]
    pub caption_colour: Option<String>,
    /// The colours of the cards, the hook and the end card: `dark` (default, light text on dark boxes) or `paper` for a light `background`: dark text, light boxes, thin rules, and the `accent` for headers, marks and numbers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card_style: Option<String>,
    /// `true`: a stick-figure video from the script. Each scene with words and no `html` or `overlay` of its own gets
    /// `html: "template:stick-figure"` (needs `scriptvox setup browser`), and its action words pick the pose: `run`
    /// (ran, rush, fast ...), `jump` (happy, won, hooray ...), `think` (idea, why, remember ...), else `wave`. A `script`
    /// with no `scenes` is cut into one scene a sentence.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stick_figure: Option<bool>,
    /// `true`: the video is meant to play in a loop. It only asks for the gate `loop_seam`, which compares the last
    /// frame with the first and warns when the jump shows. It changes nothing in the video.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub r#loop: Option<bool>,
    /// How fast the voice speaks: 1.0 is the voice's own pace, 0.75 is slower, 1.3 is faster (ElevenLabs: up to 1.2).
    /// For `tts` edge, elevenlabs, kokoro-rust and none. With `duration` the voice keeps this pace, and the length is
    /// reached by a tempo change of at most 16 percent, or the run stops and says how many words to add or cut.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voice_rate: Option<f64>,
    /// With `media`: each line of the script gets the file from the folder that shows it, instead of the folder order. A
    /// vision service you set looks at each file once. `plan` sends nothing and names the host; `make` sends the frames and
    /// lists the picks in `media_match`, and a later `plan` shows them. To change one, write `scenes` yourself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub media_match: Option<bool>,
    /// Key words or phrases of the script that stay in the accent colour on their caption page, for example
    /// `["90 percent", "free"]`. Few of them, or nothing stands out.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub emphasis: Vec<String>,
    /// A small second caption line under the main one, for example a translation: one entry per sentence of the
    /// script, in order. Each shows while its sentence is said. Not with `caption_at` `top`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub captions_second: Vec<String>,
    /// The same person or thing in every generated scene: each still and first frame starts from one reference
    /// picture, and a clip with no first frame gets one. Name them in the scene prompts as "the same woman". Where they
    /// must be recognised, ask for the face toward the camera (a medium shot): reading or looking down hides the face.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub character: Option<Character>,
    /// Two or more people in one story, each with a `name`. A scene names who is in it with `generate.who`.
    /// Name an r2v video model and omit image and first_frame to send the selected pictures and views directly.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub characters: Vec<Character>,
    /// A logo on every frame: a PNG (transparent background) in a top corner, under the captions. `"logo.png"` alone, or
    /// `{"file": "logo.png", "corner": "left", "width": 0.12}`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub logo: Option<Logo>,
    /// The brand colour as `#RRGGBB`: the highlight of the spoken word and the bars of a chart (default yellow).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accent: Option<String>,
    /// An end card after the narration: the picture blurs and darkens, the logo (if any) shows large in the middle,
    /// and `text` (a call to action, at most 60 characters) under it. The music runs on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outro: Option<Outro>,
    /// Or a music bed made by a music row from this description (style, instruments, mood, tempo; no vocals).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub music_prompt: Option<String>,
    /// Or a free music bed found with no key through `media search`, from these search words. It keeps its own licence.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub music_search: Option<String>,
    /// The facts the script states and where each comes from (at most 20). ScriptVox fetches nothing and does not judge
    /// them: `export` writes them to `metadata.json` and to the credits, and they travel in the MP4's recipe, so a
    /// viewer or an editor can check a number.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<Source>,
    /// `true`: a card "Sources" on the last scene with the names of the publishers of `sources` (each `publisher`, else `title`, else the host of `url`), in English or Arabic. Needs `scenes` and `sources`. Default: no card.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sources_card: Option<bool>,
    /// A brand kit (a JSON file inside the project, path relative to the brief) with the look of a series: lang, tts, voice, aspect, size, fps,
    /// captions, caption_at, caption_size, caption_outline, caption_box, caption_colour, font, style, background, music_level, transition, look, sfx, music, music_prompt, logo, accent, outro, card_style, say. A field in the brief wins. Its logo, font, .cube look and music file are relative to the kit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub brand: Option<PathBuf>,
}

/// A character's `views`: a number (the first 1 to 3 of side, back, three quarters) or a list of named angles.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(untagged)]
pub enum Views {
    Count(u8),
    Angles(Vec<Angle>),
}

/// One angle of a character's turnaround. Left and right are as seen in the picture: `profile_left` faces the left
/// edge of the picture.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Angle {
    Front,
    ThreeQuartersLeft,
    ThreeQuartersRight,
    ProfileLeft,
    ProfileRight,
    Back,
    FromAbove,
    FromBelow,
    CloseUp,
}

impl Angle {
    /// The words the image row gets for this angle: the angle first (a 4 step model with a reference copies the
    /// reference when the angle comes last, real run 3 Dec 2026), then the framing.
    pub fn words(self) -> (&'static str, &'static str) {
        match self {
            Angle::Front => ("Front view: the character faces the camera straight on, both sides of its body equally visible", "Full body, standing"),
            Angle::ThreeQuartersLeft => ("Three quarters view from a front corner: the character is turned 45 degrees toward the left edge of the picture. Its front and its side are both visible, at an angle, and its head is turned the same way", "Full body, standing"),
            Angle::ThreeQuartersRight => ("Three quarters view from a front corner: the character is turned 45 degrees toward the right edge of the picture. Its front and its side are both visible, at an angle, and its head is turned the same way", "Full body, standing"),
            Angle::ProfileLeft => ("Strict side view in profile: the character faces the left edge of the picture, we see only one side of its body and head", "Full body, standing"),
            Angle::ProfileRight => ("Strict side view in profile: the character faces the right edge of the picture, we see only one side of its body and head", "Full body, standing"),
            Angle::Back => ("Rear view, the camera is behind the character: we see its back and the back of its head, its face and eyes are hidden, its left and right sides are swapped compared with the reference picture", "Full body, standing"),
            Angle::FromAbove => ("High angle view, the camera is above the character and looks down on it: we see the top of its head and shoulders, and its body gets smaller toward the feet", "Full body"),
            Angle::FromBelow => ("Worm's-eye view: the camera lies on the floor close to the character's feet and points steeply up at it. Its feet are large at the bottom of the picture, we see the underside of its body and of its head, and its head is small at the top", "Full body"),
            Angle::CloseUp => ("Close-up: only the head and shoulders of the character fill the picture, facing the camera", "Head and shoulders"),
        }
    }
}

impl Views {
    /// The names of the angles to make, in order, for the plan.
    pub fn names(&self) -> Vec<String> {
        match self {
            Views::Count(n) => ["side", "back", "three quarters"]
                .iter()
                .take(usize::from(*n))
                .map(|n| n.to_string())
                .collect(),
            Views::Angles(l) => l
                .iter()
                .map(|a| {
                    serde_json::to_value(a)
                        .unwrap_or_default()
                        .as_str()
                        .unwrap_or("")
                        .replace('_', " ")
                })
                .collect(),
        }
    }

    /// The prompt of view `k` of a character described by `who`. A number keeps the words of 2 Dec 2026, so pictures
    /// already made stay in the store.
    pub fn prompt(&self, k: usize, who: &str, object: bool) -> String {
        const OLD: [&str; 3] = [
            "side view, in profile",
            "back view, seen from behind",
            "three quarters view",
        ];
        match self {
            Views::Count(_) if object => format!(
                "{who}, the same object as in the reference picture, same shape, colours and markings, {}, the object alone, plain light grey background",
                OLD[k]
            ),
            Views::Count(_) => format!(
                "{who}, the same person as in the reference picture, same face, hair and clothes, {}, full body, standing, plain grey background",
                OLD[k]
            ),
            Views::Angles(l) => {
                let (angle, framing) = l[k].words();
                let how = if l[k] == Angle::FromBelow {
                    "seen from below"
                } else {
                    "turned"
                };
                format!("{angle}. The same character as in the reference picture, {how}: {who}. {framing}, plain grey background")
            }
        }
    }

    /// The view of the list that view `k` gets as its reference, in place of the character's picture. `back` takes a
    /// profile: from the front picture the local 4 step row gave the front pose back (real run 3 Dec 2026), from the
    /// profile it turned (4 Dec). With the front and the profile together it still gave the front pose back. None
    /// when the list has no profile.
    pub fn parent(&self, k: usize) -> Option<usize> {
        let Views::Angles(l) = self else { return None };
        if l[k] != Angle::Back {
            return None;
        }
        [Angle::ProfileLeft, Angle::ProfileRight]
            .iter()
            .find_map(|p| l.iter().position(|a| a == p))
    }

    /// The order to make the views in: a view before the views that take it as a reference.
    pub fn order(&self) -> Vec<usize> {
        let n = self.names().len();
        let (first, then): (Vec<usize>, Vec<usize>) =
            (0..n).partition(|&k| self.parent(k).is_none());
        first.into_iter().chain(then).collect()
    }

    /// The text that goes in the scene keys. A number: as before.
    pub fn key(&self) -> String {
        match self {
            Views::Count(n) => n.to_string(),
            Views::Angles(l) => serde_json::to_string(l).unwrap_or_default(),
        }
    }
}

/// The schema of a time that is seconds as a number, or text (`"12.5"`, `"0:12"`). The brief keeps it as text.
#[derive(JsonSchema)]
#[serde(untagged)]
#[allow(dead_code)] // a schema only
enum SecondsOrClock {
    Seconds(f64),
    Text(String),
}

/// `music_from` and `music_to` as text: `12.5` (a number) is `"12.5"`, as `--music-from 12.5` gives it.
fn seconds_text<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    Ok(match Option::<serde_json::Value>::deserialize(d)? {
        Some(serde_json::Value::Number(n)) => Some(n.to_string()),
        Some(serde_json::Value::String(s)) => Some(s),
        None | Some(serde_json::Value::Null) => None,
        Some(v) => {
            return Err(serde::de::Error::custom(format!(
                "seconds as a number, or text like \"0:12\", not {v}"
            )))
        }
    })
}

/// The first field of a JSON object that `T` does not take when it stands alone, with the reason. For an error that
/// does not name its field ("invalid type: integer `0`, expected a string"). Every field of `T` must be optional.
fn bad_field<T: serde::de::DeserializeOwned>(obj: &serde_json::Value) -> Option<(String, String)> {
    obj.as_object()?.iter().find_map(|(k, val)| {
        serde_json::from_value::<T>(serde_json::json!({k: val}))
            .err()
            .map(|e| (k.clone(), e.to_string()))
    })
}

/// `caption_size` as text: a name, a percent, or a bare number that is taken as a percent.
fn size_text<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    Ok(match Option::<serde_json::Value>::deserialize(d)? {
        Some(serde_json::Value::Number(n)) => Some(format!("{n}%")),
        Some(serde_json::Value::String(s)) => Some(s),
        None | Some(serde_json::Value::Null) => None,
        Some(v) => {
            return Err(serde::de::Error::custom(format!(
                "caption_size is text or a number, not {v}"
            )))
        }
    })
}

/// The end card.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Outro {
    /// The line under the logo, for example a web address or "Follow for more".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// Length in seconds, 1 to 6 (default 2.5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seconds: Option<f64>,
}

/// A logo in a corner of every frame. Also taken as the PNG path alone (`"logo": "logo.png"`).
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, PartialEq)]
#[serde(deny_unknown_fields, try_from = "LogoIn")]
pub struct Logo {
    /// A PNG inside the project, relative to the brief. A transparent background reads best.
    pub file: PathBuf,
    /// The top corner: `right` (default) or `left`. Not mirrored for Arabic: a brand keeps its place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub corner: Option<String>,
    /// Width as a share of the frame width, 0.05 to 0.4 (default 0.16).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<f32>,
    /// 0.2 to 1 (default 0.9).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opacity: Option<f32>,
}

/// `logo` as written: the object, or the PNG path alone (agent-first eval 7 Dec: `"logo": "logo.png"`, as the field's
/// doc reads, was refused with "expected struct Logo").
#[derive(Deserialize, JsonSchema)]
#[serde(untagged)]
enum LogoIn {
    /// The PNG path alone.
    File(PathBuf),
    /// The PNG with its place, size and opacity.
    // Read as JSON first, so a wrong field keeps serde's own message (an untagged enum loses it).
    Full(#[schemars(with = "LogoFields")] serde_json::Value),
}

/// The PNG with its place, size and opacity.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct LogoFields {
    /// A PNG inside the project, relative to the brief. A transparent background reads best.
    file: PathBuf,
    /// The top corner: `right` (default) or `left`. Not mirrored for Arabic: a brand keeps its place.
    #[serde(default)]
    corner: Option<String>,
    /// Width as a share of the frame width, 0.05 to 0.4 (default 0.16).
    #[serde(default)]
    width: Option<f32>,
    /// 0.2 to 1 (default 0.9).
    #[serde(default)]
    opacity: Option<f32>,
}

impl TryFrom<LogoIn> for Logo {
    type Error = String;
    fn try_from(l: LogoIn) -> Result<Self, String> {
        match l {
            LogoIn::File(file) => Ok(Logo {
                file,
                corner: None,
                width: None,
                opacity: None,
            }),
            LogoIn::Full(v) => serde_json::from_value::<LogoFields>(v)
                .map(|f| Logo {
                    file: f.file,
                    corner: f.corner,
                    width: f.width,
                    opacity: f.opacity,
                })
                .map_err(|e| format!("logo: {e}")),
        }
    }
}

/// A serde error with where it is (`scenes[1].card`) and the closest allowed name for a typo (4 Nov 2026 eval:
/// "unknown variant `bullets`" did not say which scene, "unknown field `captoins`" did not say "captions").
fn explain(v: &serde_json::Value, e: serde_json::Error) -> String {
    let mut msg = e.to_string();
    let scenes = v["scenes"].as_array().into_iter().flatten().enumerate();
    for (i, sc) in scenes {
        if let Err(se) = serde_json::from_value::<Scene>(sc.clone()) {
            let bad = |c: &serde_json::Value| {
                !c.is_null() && serde_json::from_value::<crate::cards::Card>(c.clone()).is_err()
            };
            let in_list = sc["cards"].as_array().and_then(|l| l.iter().position(bad));
            let at = match in_list {
                _ if bad(&sc["card"]) => ".card".to_string(),
                Some(j) => format!(".cards[{j}]"),
                None => String::new(),
            };
            // The field of the scene, when the error does not name one.
            let at = match bad_field::<Scene>(sc) {
                Some((k, _)) if at.is_empty() && !se.to_string().starts_with("unknown field") => {
                    format!(".{k}")
                }
                _ => at,
            };
            msg = format!("scenes[{i}]{at}: {se}");
            break;
        }
    }
    // A top-level field with the wrong type: serde says the type and not the field.
    if msg == e.to_string() && !msg.starts_with("unknown field") {
        if let Some((k, why)) = bad_field::<Brief>(v) {
            msg = format!("{k}: {why}");
        }
    }
    if let Some(s) = did_you_mean(&msg) {
        msg.push_str(&format!(" (did you mean `{s}`?)"));
    }
    msg
}

/// For "unknown field `x`, expected one of `a`, `b`" (or variant): the allowed name closest to `x`.
fn did_you_mean(msg: &str) -> Option<String> {
    let rest = msg.split_once("unknown ")?.1;
    let mut ticks = rest.split('`').skip(1).step_by(2);
    let bad = ticks.next()?;
    let names: Vec<&str> = ticks.collect();
    // Letters do not say that a pie is a donut ("pie" gave `line`).
    let same = [
        ("pie", "donut"),
        ("doughnut", "donut"),
        ("bar", "bars"),
        ("chart", "bars"),
        ("graph", "line"),
    ];
    if let Some((_, c)) = same.iter().find(|(b, c)| *b == bad && names.contains(c)) {
        return Some((*c).to_string());
    }
    names
        .into_iter()
        .map(|c| (strsim::jaro_winkler(bad, c), c))
        .filter(|(s, _)| *s > 0.7)
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, c)| c.to_string())
}

/// The fix line for a brief that did not load.
pub fn load_fix(err: &str, path: &Path) -> String {
    if err.starts_with("brand ") && err.ends_with("outside this project folder") {
        "Move the brand file into the project folder and name it relative to the brief.".into()
    } else if err == crate::persona::OFF_MSG {
        crate::persona::OFF_FIX.into()
    } else if err.starts_with("persona ") {
        "Run `scriptvox persona list` for the saved names, or `scriptvox persona add <name> --picture <file>`.".into()
    } else if err.contains("is not a brand field") {
        "Drop that field from the brand file: it holds only the fields it lists. Put one video's own fields in the brief."
            .into()
    } else if err.starts_with("cannot read") {
        format!(
            "Check the path: {} does not exist or cannot be read.",
            std::path::absolute(path)
                .unwrap_or(path.to_path_buf())
                .display()
        )
    } else {
        "Run `scriptvox schema brief` to see the format.".into()
    }
}

/// The narration text: the script file (`--script` or `script_file`), else `script`, `lines` or `scenes`. None: there is none.
pub fn script_text(file: Option<&Path>, b: &Brief) -> Result<Option<String>, String> {
    let join = |parts: Vec<&str>| Some(parts.join(" "));
    Ok(match (file, &b.script) {
        (Some(p), _) => {
            let s = std::fs::read_to_string(p)
                .map_err(|e| format!("cannot read {}: {e}", p.display()))?;
            // A voice would read the marks of a Markdown file aloud, and captions would show them.
            Some(if p.extension().is_some_and(|e| e == "md") {
                plain_markdown(&s)
            } else {
                s
            })
        }
        (None, Some(s)) => Some(s.clone()),
        (None, None) if b.lines.is_some() => {
            join(b.lines.iter().flatten().map(|l| l.text.trim()).collect())
        }
        (None, None) if b.scenes.is_some() => {
            join(b.scenes.iter().flatten().map(|s| s.script.trim()).collect())
        }
        (None, None) => None,
    })
}

/// This process's `--brief-base`: `serve` keeps a brief from a request outside the project, and its paths stay
/// relative to the project.
static BASE: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();

pub fn set_base(b: Option<std::path::PathBuf>) {
    if let Some(b) = b {
        let _ = BASE.set(b);
    }
}

impl Brief {
    pub fn load(path: &Path) -> Result<Self, String> {
        // The brief itself, as an MCP client gives it (text that starts with `{`), with its paths from the project
        // folder; else a file, with its paths from the file's folder (agent-first eval 7 Dec).
        let inline = path.to_string_lossy().trim_start().starts_with('{');
        let text = if inline {
            path.to_string_lossy().into_owned()
        } else {
            std::fs::read_to_string(path)
                .map_err(|e| format!("cannot read {}: {e}", path.display()))?
        };
        let path = if inline { Path::new("the brief") } else { path };
        let base = BASE.get().map(|b| b.as_path()).unwrap_or(if inline {
            Path::new(".")
        } else {
            path.parent().unwrap_or(Path::new("."))
        });
        let mut v: serde_json::Value = serde_json::from_str(&text)
            .map_err(|e| format!("{} is not a valid brief: {e}", path.display()))?;
        // Before the brand kit: the brief wins over the persona, and the persona over the kit.
        crate::persona::merge(&mut v)?;
        if let Some(bp) = v
            .get("brand")
            .and_then(|x| x.as_str())
            .map(|x| base.join(x))
        {
            merge_brand(&mut v, &bp)?;
        }
        // After the kit: a look the brief or its kit names fills what neither sets (`caption_look.rs`).
        crate::caption_look::expand(&mut v);
        let mut b: Brief = serde_json::from_value(v.clone()).map_err(|e| {
            format!(
                "{} is not a valid brief: {}",
                path.display(),
                explain(&v, e)
            )
        })?;
        // Before the checks of the cards: the Sources card is a card as the others.
        crate::sources_card::apply(&mut b)?;
        crate::stick::apply(&mut b)?;
        crate::motion::apply(&mut b)?;
        // Paths in a brief are relative to the brief.
        b.script_file = b.script_file.map(|p| base.join(p));
        b.media = b.media.map(|p| base.join(p));
        b.base_video = b.base_video.map(|p| base.join(p));
        for c in &mut b.cutaways {
            c.file = c.file.take().map(|p| base.join(p));
        }
        b.narration = b.narration.map(|p| base.join(p));
        b.captions_file = b.captions_file.map(|p| base.join(p));
        if let Some(o) = &b.outro {
            if !(1.0..=6.0).contains(&o.seconds.unwrap_or(2.5)) {
                return Err("outro seconds is 1 to 6".into());
            }
            if o.text.as_ref().is_some_and(|t| t.chars().count() > 60) {
                return Err("outro text is at most 60 characters".into());
            }
            if o.text.is_none() && b.logo.is_none() {
                return Err("an outro needs text, a logo, or both".into());
            }
        }
        if let Some(c) = &b.accent {
            if crate::captions::ass_colour(c).is_none() {
                return Err(format!("accent {c} is not a colour like #1F6FEB"));
            }
            let k = crate::captions::contrast_on_black(c).unwrap_or(0.0);
            if k < 3.0 {
                return Err(format!("accent {c} is too dark on the black caption box (contrast {k:.1}, needs 3); pick a lighter shade"));
            }
        }
        crate::audio::music_gap_db(b.music_level.as_deref())?;
        if let Some(bg) = &b.background {
            crate::template::background_colours(bg)?;
        }
        b.font = b.font.map(|p| base.join(p));
        b.look = b.look.map(|l| {
            if l.to_ascii_lowercase().ends_with(".cube") {
                base.join(l).to_string_lossy().into_owned()
            } else {
                l
            }
        });
        if let Some(f) = &b.font {
            crate::template::read_font(f)?;
        }
        if b.caption_at.as_deref() == Some("auto") {
            return Err(format!(
                "{}. {}",
                crate::make::CAPTION_AUTO.0,
                crate::make::CAPTION_AUTO.1
            ));
        }
        if !matches!(
            b.caption_at.as_deref(),
            None | Some("bottom" | "middle" | "top")
        ) {
            return Err("caption_at is bottom, middle or top".into());
        }
        if !matches!(
            b.caption_case.as_deref(),
            None | Some("upper" | "lower" | "mixed")
        ) {
            return Err("caption_case is upper, lower or mixed".into());
        }
        crate::captions::size_scale(b.caption_size.as_deref())?;
        if let Some(e) = crate::card_style::problem(
            b.card_style.as_deref(),
            b.background.as_deref(),
            b.accent.as_deref(),
        ) {
            return Err(e);
        }
        crate::size::check(b.size)?;
        if let Some(e) = crate::caption_style::problem(
            b.caption_outline,
            b.caption_box,
            b.caption_colour.as_deref(),
            b.captions.as_deref(),
        ) {
            return Err(e);
        }
        // The range only: `make` checks it against the engine it picks.
        crate::fit::voice_rate_pct(b.voice_rate, "edge")?;
        if !b.captions_second.is_empty() {
            if b.caption_at.as_deref() == Some("top") {
                return Err(
                    "captions_second sits under the main captions: not with caption_at top".into(),
                );
            }
            if b.captions_second.iter().any(|t| t.trim().is_empty()) {
                return Err(
                    "captions_second has an empty entry: give one line per sentence".into(),
                );
            }
        }
        let placed = matches!(b.caption_at.as_deref(), Some("middle" | "top"));
        let uses_space = b.hook.is_some()
            || b.scenes
                .iter()
                .flatten()
                .any(|s| crate::scene_cards::of(s).next().is_some());
        if placed && uses_space {
            return Err("caption_at middle or top needs a video with no hook and no scene card: they use that space".into());
        }
        for c in b.character.iter_mut().chain(b.characters.iter_mut()) {
            c.voice_sample = c.voice_sample.take().map(|p| base.join(p));
            c.file = c.file.take().map(|f| base.join(f));
            let prompt = c.prompt.as_deref().is_some_and(|t| !t.trim().is_empty());
            if !prompt && c.file.is_none() {
                return Err("a character needs a prompt, a file, or both".into());
            }
            if let Some(f) = c.file.as_ref().filter(|f| !f.is_file()) {
                return Err(format!("character {} does not exist", f.display()));
            }
            match (c.kind, &c.views) {
                (Some(Kind::Place), Some(_)) => {
                    return Err("a place has one picture: drop its `views`".into());
                }
                (Some(Kind::Object), Some(Views::Angles(_))) => {
                    return Err("an object's `views` is a number, 1 to 3 (side, back, three quarters): the angle names describe a body".into());
                }
                (_, Some(Views::Count(v))) if !(1..=3).contains(v) => {
                    return Err("a character's `views` is 1 to 3 (side, back, three quarters), or a list of angle names".into());
                }
                (_, Some(Views::Angles(l)))
                    if l.is_empty() || (1..l.len()).any(|i| l[..i].contains(&l[i])) =>
                {
                    return Err("a character's `views` list names 1 to 9 angles, each once".into());
                }
                _ => {}
            }
        }
        let names: Vec<&str> = b
            .characters
            .iter()
            .filter_map(|c| c.name.as_deref())
            .collect();
        if names.len() != b.characters.len()
            || (1..names.len()).any(|i| names[..i].contains(&names[i]))
        {
            return Err("each of `characters` needs its own `name`".into());
        }
        if b.character.is_some() && !b.characters.is_empty() {
            return Err("give `character` or `characters`, not both".into());
        }
        if let Some(l) = b.logo.as_mut() {
            l.file = base.join(&l.file);
            if !l.file.is_file() {
                return Err(format!("logo {} does not exist", l.file.display()));
            }
            if !matches!(l.corner.as_deref(), None | Some("right") | Some("left")) {
                return Err("logo corner is right or left".into());
            }
            if !(0.05..=0.4).contains(&l.width.unwrap_or(0.16)) {
                return Err("logo width is a share of the frame width, 0.05 to 0.4".into());
            }
        }
        if let Some(sc) = b.scenes.as_mut() {
            for s in sc.iter_mut() {
                s.media = s.media.take().map(|p| base.join(p));
                if let Some(o) = s.overlay.take() {
                    let o = base.join(o);
                    if !o.is_file() || crate::media::kind_of(&o).is_none() {
                        return Err(format!(
                            "overlay {} is not a clip or picture in the project",
                            o.display()
                        ));
                    }
                    s.overlay = Some(o);
                }
                if let Some(pr) = s.presenter.as_mut() {
                    pr.picture = base.join(&pr.picture);
                    if !pr.picture.is_file() {
                        return Err(format!(
                            "presenter picture {} does not exist",
                            pr.picture.display()
                        ));
                    }
                    if !matches!(pr.consent.as_str(), "own" | "generated") {
                        pr.consent = base.join(&pr.consent).to_string_lossy().into_owned();
                    }
                }
                if let Some(i) = s.inset.as_mut() {
                    i.file = base.join(&i.file);
                    if !i.file.is_file() || crate::media::kind_of(&i.file).is_none() {
                        return Err(format!(
                            "inset {} is not a clip or photo in the project",
                            i.file.display()
                        ));
                    }
                    if !matches!(
                        i.corner.as_deref(),
                        None | Some("top_right" | "top_left" | "bottom_right" | "bottom_left")
                    ) {
                        return Err(
                            "inset corner is top_right, top_left, bottom_right or bottom_left"
                                .into(),
                        );
                    }
                    if !(0.2..=0.6).contains(&i.width.unwrap_or(0.4)) {
                        return Err("inset width is a share of the frame width, 0.2 to 0.6".into());
                    }
                }
                if let Some(g) = s.generate.as_mut() {
                    g.image = g.image.take().map(|p| base.join(p));
                    for p in g.ref_images.iter_mut().chain(&mut g.ref_voices) {
                        *p = base.join(&*p);
                    }
                    g.last_frame = g.last_frame.take().map(|p| base.join(p));
                }
            }
        }
        let given = [
            b.script.is_some(),
            b.script_file.is_some(),
            b.scenes.as_ref().is_some_and(|s| !s.is_empty()),
            b.lines.is_some(),
        ]
        .iter()
        .filter(|x| **x)
        .count();
        for (i, sc) in b.scenes.iter().flatten().enumerate() {
            if let Some(p) = crate::scene_cards::problem(sc) {
                return Err(format!("{}: scene {}: {p}", path.display(), i + 1));
            }
        }
        if !b.cutaways.is_empty() {
            if given != 0 || b.base_video.is_none() {
                return Err(format!(
                    "{}: cutaways go over a base_video with its own sound, and no script, script_file, scenes or lines",
                    path.display()
                ));
            }
        } else if given != 1 && !(given == 0 && b.duration.is_some()) {
            return Err(format!(
                "{}: give exactly one of `script`, `script_file`, `scenes` and `lines` (or, for a video with no words, `duration` alone)",
                path.display()
            ));
        }
        Ok(b)
    }
}

/// The brief of a run, from the request in its recipe: the brief fields only, empty ones left out, `script` left out
/// when there are `scenes` (agent-first eval 7 Dec: "the same ad for three cities" needed the brief for `batch`, and
/// the recipe's request has make's own fields, such as `approve` and `run_id`). None when it does not load as a brief.
pub fn of_request(req: &serde_json::Value) -> Option<serde_json::Value> {
    use serde_json::Value;
    let schema = schema("brief")?;
    let fields = schema["properties"].as_object()?;
    let mut b: serde_json::Map<String, Value> = req
        .as_object()?
        .iter()
        .filter(|(k, v)| {
            fields.contains_key(*k)
                && !matches!(v, Value::Null | Value::Bool(false))
                && v.as_array().is_none_or(|a| !a.is_empty())
                && v.as_object().is_none_or(|o| !o.is_empty())
                && v.as_str().is_none_or(|s| !s.is_empty())
        })
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    if b.get("scenes").and_then(Value::as_array).is_some() {
        b.remove("script");
    }
    // make keeps `stock` as one comma list; the brief has a list.
    if let Some(Value::String(t)) = b.get("stock").cloned() {
        b.insert("stock".into(), t.split(',').map(str::trim).collect());
    }
    let b = Value::Object(b);
    serde_json::from_value::<Brief>(b.clone()).ok().map(|_| b)
}

/// JSON Schema documents, by name.
pub fn schema(name: &str) -> Option<serde_json::Value> {
    Some(match name {
        "brief" => serde_json::to_value(schemars::schema_for!(Brief)).ok()?,
        "result" => serde_json::to_value(schemars::schema_for!(crate::envelope::Envelope)).ok()?,
        "event" => serde_json::from_str(include_str!("../../../schemas/event.json")).ok()?,
        "openapi" => crate::openapi::spec(),
        _ => return None,
    })
}

pub const SCHEMAS: [&str; 4] = ["brief", "result", "event", "openapi"];

/// The brief fields the main skill lists (`skill.rs`). Every other field is listed in the second skill,
/// `scriptvox-reference`, so a new field goes there until its name is added here. Keep this list short: the main
/// skill has a length test.
pub const COMMON_FIELDS: [&str; 25] = [
    "accent",
    "aspect",
    "background",
    "caption_at",
    "caption_size",
    "captions",
    "duration",
    "hook",
    "lang",
    "logo",
    "media",
    "music",
    "music_level",
    "narration",
    "outro",
    "say",
    "scenes",
    "script",
    "script_file",
    "sfx",
    "sources",
    "stock",
    "transition",
    "tts",
    "voice",
];

/// The brief fields a brand file may hold: the look and sound of a series, nothing about one video's content.
pub const BRAND_KEYS: [&str; 26] = [
    "lang",
    "tts",
    "voice",
    "aspect",
    "size",
    "fps",
    "captions",
    "transition",
    "look",
    "sfx",
    "music",
    "music_prompt",
    "logo",
    "accent",
    "outro",
    "font",
    "caption_at",
    "caption_size",
    "caption_outline",
    "caption_box",
    "caption_colour",
    "style",
    "background",
    "music_level",
    "say",
    "card_style",
];

/// Fill the brief's missing fields from the brand file; a field the brief sets wins. A logo path in the brand file is
/// relative to the brand file.
fn merge_brand(v: &mut serde_json::Value, path: &Path) -> Result<(), String> {
    // Checked before the file is read: a kit is part of the project, as the files a brief names.
    let root = Path::new(".").canonicalize().map_err(|e| e.to_string())?;
    let real = path
        .canonicalize()
        .unwrap_or_else(|_| lexical(&root.join(path)));
    if !real.starts_with(&root) {
        return Err(format!(
            "brand {} is outside this project folder",
            path.display()
        ));
    }
    let text =
        std::fs::read_to_string(path).map_err(|e| format!("brand {}: {e}", path.display()))?;
    let mut brand: serde_json::Map<String, serde_json::Value> = serde_json::from_str(&text)
        .map_err(|e| format!("brand {} is not a JSON object: {e}", path.display()))?;
    if let Some(k) = brand.keys().find(|k| !BRAND_KEYS.contains(&k.as_str())) {
        return Err(format!(
            "brand {}: {k} is not a brand field (use {})",
            path.display(),
            BRAND_KEYS.join(", ")
        ));
    }
    for key in ["font", "look"] {
        if let Some(f) = brand.get(key).and_then(|f| f.as_str()).map(String::from) {
            if key == "look" && !f.to_ascii_lowercase().ends_with(".cube") {
                continue;
            }
            let dir = path.parent().unwrap_or(Path::new("."));
            let full = std::path::absolute(dir.join(&f)).unwrap_or(dir.join(&f));
            brand.insert(key.into(), full.display().to_string().into());
        }
    }
    // A music file next to the kit. A built-in bed, a library name or an address names no file there and stays.
    if let Some(m) = brand.get_mut("music") {
        let dir = path.parent().unwrap_or(Path::new("."));
        if let Some(full) = m.as_str().map(|s| dir.join(s)).filter(|f| f.is_file()) {
            *m = std::path::absolute(&full)
                .unwrap_or(full)
                .display()
                .to_string()
                .into();
        }
    }
    if let Some(f) = brand.get_mut("logo").and_then(|l| l.get_mut("file")) {
        if let Some(rel) = f.as_str() {
            let dir = path.parent().unwrap_or(Path::new("."));
            *f = serde_json::Value::String(
                std::path::absolute(dir.join(rel))
                    .unwrap_or(dir.join(rel))
                    .display()
                    .to_string(),
            );
        }
    }
    let obj = v.as_object_mut().ok_or("a brief is a JSON object")?;
    for (k, x) in brand {
        if obj.get(&k).is_none_or(|y| y.is_null()) {
            obj.insert(k, x);
        }
    }
    Ok(())
}

/// The words of a Markdown script: no heading, list or quote marks, no emphasis marks, no code fence lines.
pub fn plain_markdown(md: &str) -> String {
    md.lines()
        .filter(|l| !l.trim_start().starts_with("```"))
        .map(|l| {
            let l = l.trim_start();
            let l = l
                .trim_start_matches('#')
                .trim_start_matches('>')
                .trim_start();
            let l = l
                .strip_prefix("- ")
                .or_else(|| l.strip_prefix("* "))
                .or_else(|| l.strip_prefix("+ "))
                .unwrap_or(l);
            let digits = l.chars().take_while(char::is_ascii_digit).count();
            let l = if digits > 0 {
                l[digits..].strip_prefix(". ").unwrap_or(l)
            } else {
                l
            };
            l.replace("**", "").replace('`', "")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {

    /// `views: 2` keeps the words of 2 Dec 2026 (so its store keys hold); a named angle puts the angle first.
    #[test]
    fn view_prompts_keep_old_words_and_put_named_angles_first() {
        use super::{Angle, Views};
        assert_eq!(
            Views::Count(2).prompt(1, "a woman", false),
            "a woman, the same person as in the reference picture, same face, hair and clothes, back view, seen from behind, full body, standing, plain grey background"
        );
        let named = Views::Angles(vec![Angle::ProfileLeft, Angle::CloseUp]);
        assert_eq!(named.names(), ["profile left", "close up"]);
        assert!(named
            .prompt(0, "a robot", false)
            .starts_with("Strict side view in profile"));
        assert!(!named.prompt(1, "a robot", false).contains("Full body"));
    }

    /// Back takes the left profile (else the right one), made first; with no profile in the list, the reference.
    #[test]
    fn back_comes_after_its_profile() {
        use super::{Angle, Views};
        let l = Views::Angles(vec![
            Angle::Back,
            Angle::ThreeQuartersLeft,
            Angle::ProfileRight,
            Angle::ProfileLeft,
        ]);
        assert_eq!(l.parent(0), Some(3));
        assert_eq!(l.parent(1), None);
        assert_eq!(l.order(), [1, 2, 3, 0]);
        let r = Views::Angles(vec![Angle::Back, Angle::ProfileRight]);
        assert_eq!(r.parent(0), Some(1));
        assert_eq!(Views::Angles(vec![Angle::Back]).parent(0), None);
        assert_eq!(Views::Count(3).order(), [0, 1, 2]);
        assert!(Views::Angles(vec![Angle::FromBelow])
            .prompt(0, "a robot", false)
            .contains("seen from below: a robot"));
    }

    #[test]
    fn markdown_marks_are_not_read_aloud() {
        assert_eq!(
            super::plain_markdown(
                "# Title here\n- A first **point**.\n2. Next `one`.\n> Said\n2024 was good."
            ),
            "Title here\nA first point.\nNext one.\nSaid\n2024 was good."
        );
    }

    #[test]
    fn a_pie_offers_the_donut() {
        let m = "unknown variant `pie`, expected one of `line`, `donut`";
        assert_eq!(did_you_mean(m).as_deref(), Some("donut"));
        let m = "unknown variant `pie`, expected one of `line`";
        assert_eq!(did_you_mean(m).as_deref(), Some("line"));
    }

    #[test]
    fn a_bad_brief_says_where_and_what_was_meant() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("b.json");
        std::fs::write(&p, r#"{"captoins":"pop","scenes":[{"script":"a"}]}"#).unwrap();
        let e = super::Brief::load(&p).unwrap_err();
        assert!(e.contains("did you mean `captions`"), "{e}");
        std::fs::write(
            &p,
            r#"{"scenes":[{"script":"a"},{"script":"b","card":{"kind":"lsit","items":["x"]}}]}"#,
        )
        .unwrap();
        let e = super::Brief::load(&p).unwrap_err();
        assert!(
            e.contains("scenes[1].card:") && e.contains("did you mean `list`"),
            "{e}"
        );
        let e = super::Brief::load(&d.path().join("none.json")).unwrap_err();
        assert!(super::load_fix(&e, &d.path().join("none.json")).starts_with("Check the path"));
    }

    use super::*;

    #[test]
    fn a_brand_file_fills_missing_fields_and_the_brief_wins() {
        // Inside the project (the working folder): a kit outside it is refused.
        let tmp = tempfile::tempdir_in(".").unwrap();
        let d = tmp.path();
        std::fs::create_dir_all(d.join("kit")).unwrap();
        std::fs::write(d.join("kit/logo.png"), b"png").unwrap();
        std::fs::write(d.join("kit/song.mp3"), b"mp3").unwrap();
        std::fs::write(
            d.join("kit/brand.json"),
            r##"{"accent": "#FFD040", "look": "warm", "aspect": "4:5", "logo": {"file": "logo.png"}, "music": "song.mp3"}"##,
        )
        .unwrap();
        let p = d.join("b.json");
        std::fs::write(
            &p,
            r#"{"script": "Hi.", "brand": "kit/brand.json", "look": "cool"}"#,
        )
        .unwrap();
        let b = Brief::load(&p).unwrap();
        assert_eq!(b.accent.as_deref(), Some("#FFD040"));
        assert_eq!(b.aspect.as_deref(), Some("4:5"));
        assert_eq!(b.look.as_deref(), Some("cool"), "the brief wins");
        assert!(
            b.logo.unwrap().file.ends_with("kit/logo.png"),
            "logo path is relative to the brand file"
        );
        assert!(
            b.music.unwrap().ends_with("kit/song.mp3"),
            "music next to the kit"
        );
        std::fs::write(d.join("kit/brand.json"), r#"{"script": "no"}"#).unwrap();
        assert!(Brief::load(&p).unwrap_err().contains("not a brand field"));
        let far = tempfile::tempdir().unwrap();
        std::fs::write(far.path().join("brand.json"), "{}").unwrap();
        let brief = serde_json::json!({"script": "Hi.", "brand": far.path().join("brand.json")});
        std::fs::write(&p, brief.to_string()).unwrap();
        let e = Brief::load(&p).unwrap_err();
        assert!(e.contains("outside this project folder"), "{e}");
        assert!(load_fix(&e, &p).contains("Move the brand file"));
    }

    #[test]
    fn a_scene_card_is_checked_when_the_brief_loads() {
        let d = std::env::temp_dir().join(format!("rvx-brief-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("b.json");
        let write = |card: &str| {
            std::fs::write(
                &p,
                format!(r#"{{"scenes": [{{"script": "Hi.", "card": {card}}}]}}"#),
            )
            .unwrap()
        };
        write(r#"{"kind": "stat", "text": "90%", "label": "of water"}"#);
        assert_eq!(
            Brief::load(&p).unwrap().scenes.unwrap()[0]
                .card
                .as_ref()
                .unwrap()
                .kind,
            crate::cards::Kind::Stat
        );
        write(r#"{"kind": "list", "items": []}"#);
        assert!(Brief::load(&p)
            .unwrap_err()
            .contains("scene 1: a list card needs 1 to 5 items"));
        write(r#"{"kind": "wipe"}"#);
        assert!(Brief::load(&p).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn caption_place_is_refused_where_a_hook_or_card_uses_the_space() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("b.json");
        let load = |body: &str| {
            std::fs::write(&p, body).unwrap();
            Brief::load(&p)
        };
        assert!(load(r#"{"script": "Hi there.", "caption_at": "top"}"#).is_ok());
        assert!(load(r#"{"script": "Hi there.", "caption_at": "side"}"#).is_err());
        // `auto` names the two calls that do it (make, then edit with the words file).
        let e = load(r#"{"script": "Hi there.", "caption_at": "auto"}"#).unwrap_err();
        assert!(e.contains("large@auto") && e.contains("words.json"), "{e}");
        assert!(load(r#"{"script": "Hi there.", "captions_second": ["Salut."]}"#).is_ok());
        assert!(load(
            r#"{"script": "Hi there.", "captions_second": ["Salut."], "caption_at": "top"}"#
        )
        .is_err());
        assert!(load(r#"{"script": "Hi there.", "captions_second": [" "]}"#).is_err());
        assert!(load(r#"{"script": "Hi there.", "caption_at": "middle", "hook": "X"}"#).is_err());
        assert!(load(r#"{"script": "Hi there.", "caption_at": "bottom", "hook": "X"}"#).is_ok());
    }

    #[test]
    fn the_brief_itself_loads_with_paths_from_the_project_folder() {
        // As an MCP client gives it (eval 7 Dec): no file, so the paths are from the working folder.
        let b = Brief::load(Path::new(r#" {"script": "Hi there.", "lang": "en"}"#)).unwrap();
        assert_eq!(b.script.as_deref(), Some("Hi there."));
        let e = Brief::load(Path::new(r#"{"script": "Hi.", "nope": 1}"#)).unwrap_err();
        assert!(e.starts_with("the brief is not a valid brief"), "{e}");
    }

    #[test]
    fn a_logo_is_checked_when_the_brief_loads() {
        let d = std::env::temp_dir().join(format!("rvx-logo-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("l.png"), b"png").unwrap();
        let p = d.join("b.json");
        let load = |logo: &str| {
            std::fs::write(&p, format!(r#"{{"script": "Hi.", "logo": {logo}}}"#)).unwrap();
            Brief::load(&p)
        };
        assert_eq!(
            load(r#"{"file": "l.png"}"#).unwrap().logo.unwrap().file,
            d.join("l.png")
        );
        assert!(load(r#"{"file": "none.png"}"#)
            .unwrap_err()
            .contains("does not exist"));
        assert!(load(r#"{"file": "l.png", "corner": "bottom"}"#)
            .unwrap_err()
            .contains("right or left"));
        assert!(load(r#"{"file": "l.png", "width": 0.9}"#)
            .unwrap_err()
            .contains("0.05 to 0.4"));
        // The path alone (eval 7 Dec), and a wrong field keeps its name.
        assert_eq!(
            load(r#""l.png""#).unwrap().logo.unwrap().file,
            d.join("l.png")
        );
        assert!(load(r#"{"file": "l.png", "size": 0.1}"#)
            .unwrap_err()
            .contains("unknown field `size`"));
        let _ = std::fs::remove_dir_all(&d);
    }
}

#[cfg(test)]
mod outside_tests {
    #[test]
    fn a_missing_path_is_judged_by_its_words() {
        let root = std::path::Path::new("/p/q");
        assert_eq!(
            super::lexical(&root.join("../../etc/x")),
            std::path::Path::new("/etc/x")
        );
        assert!(super::lexical(&root.join("a/../b")).starts_with(root));
    }

    /// Row 23: a place takes no views, an object takes a number of views with object words, and an unknown kind is
    /// refused.
    #[test]
    fn a_place_or_an_object_is_a_character_of_its_own_kind() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("b.json");
        let load = |c: &str| {
            std::fs::write(&p, format!(r#"{{"script":"a","character":{c}}}"#)).unwrap();
            super::Brief::load(&p)
        };
        let e = load(r#"{"prompt":"a desert oasis","kind":"place","views":1}"#).unwrap_err();
        assert!(e.contains("a place has one picture"), "{e}");
        let e = load(r#"{"prompt":"a red kettle","kind":"object","views":["back"]}"#).unwrap_err();
        assert!(e.contains("an object's `views` is a number"), "{e}");
        assert!(load(r#"{"prompt":"a red kettle","kind":"thing"}"#).is_err());
        let b = load(r#"{"prompt":"a red kettle","kind":"object","views":2}"#).unwrap();
        assert!(!b.character.as_ref().unwrap().is_person());
        let v = super::Views::Count(2).prompt(1, "a red kettle", true);
        assert!(v.contains("same object") && !v.contains("face"), "{v}");
        assert!(load(r#"{"prompt":"a woman"}"#)
            .unwrap()
            .character
            .unwrap()
            .is_person());
    }
}
