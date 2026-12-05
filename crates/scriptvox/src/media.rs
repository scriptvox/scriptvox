//! Own media as the shot list (PLAN-R1 §5, CAP gap 9; MPT #62, #1696).
//! Your clips and stills are the visuals, in file-name order, cut on the
//! caption pages so shots change with the speech. Path-root check from the
//! MPT #1336 idea: media must live inside the project folder.

use std::path::{Path, PathBuf};

const VIDEO: [&str; 6] = ["mp4", "mov", "mkv", "webm", "m4v", "avi"];
const IMAGE: [&str; 5] = ["jpg", "jpeg", "png", "webp", "bmp"];

#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    Video,
    Image,
    /// The built-in animated gradient (a scene with no clip).
    Gradient,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub path: PathBuf,
    pub kind: Kind,
    /// Where a clip starts playing, in seconds (scene `media_from`).
    pub from: f64,
    /// Where it stops: past this the clip slows or holds, it does not run on (scene `media_to`).
    pub to: Option<f64>,
}

#[derive(Debug, PartialEq)]
pub enum MediaError {
    OutsideRoot(PathBuf),
    Missing(PathBuf),
    Empty(PathBuf),
}

/// Natural order: "clip2" before "clip10".
fn natural_key(s: &str) -> Vec<(u64, String)> {
    let mut out = Vec::new();
    let mut digits = String::new();
    let mut text = String::new();
    for c in s.to_lowercase().chars() {
        if c.is_ascii_digit() {
            if !text.is_empty() {
                out.push((0, std::mem::take(&mut text)));
            }
            digits.push(c);
        } else {
            if !digits.is_empty() {
                out.push((digits.parse().unwrap_or(u64::MAX), String::new()));
                digits.clear();
            }
            text.push(c);
        }
    }
    if !digits.is_empty() {
        out.push((digits.parse().unwrap_or(u64::MAX), String::new()));
    }
    if !text.is_empty() {
        out.push((0, text));
    }
    out
}

/// The kind of a media file, by extension.
pub fn kind_of(p: &Path) -> Option<Kind> {
    let ext = p.extension()?.to_string_lossy().to_lowercase();
    if VIDEO.contains(&ext.as_str()) {
        Some(Kind::Video)
    } else if IMAGE.contains(&ext.as_str()) {
        Some(Kind::Image)
    } else {
        None
    }
}

/// Lists the media in `dir`, which must resolve inside `root`.
pub fn list(dir: &Path, root: &Path) -> Result<Vec<Item>, MediaError> {
    let real = dir
        .canonicalize()
        .map_err(|_| MediaError::Missing(dir.to_path_buf()))?;
    let root = root
        .canonicalize()
        .map_err(|_| MediaError::Missing(root.to_path_buf()))?;
    if !real.starts_with(&root) {
        return Err(MediaError::OutsideRoot(real));
    }
    let mut items: Vec<Item> = std::fs::read_dir(&real)
        .map_err(|_| MediaError::Missing(dir.to_path_buf()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_file())
        // A symlink that points outside the project is outside the project.
        .filter(|p| p.canonicalize().is_ok_and(|c| c.starts_with(&root)))
        .filter_map(|p| {
            let ext = p.extension()?.to_string_lossy().to_lowercase();
            let kind = if VIDEO.contains(&ext.as_str()) {
                Kind::Video
            } else if IMAGE.contains(&ext.as_str()) {
                Kind::Image
            } else {
                return None;
            };
            Some(Item {
                path: p,
                kind,
                from: 0.0,
                to: None,
            })
        })
        .collect();
    items.sort_by_key(|i| natural_key(&i.path.file_name().unwrap_or_default().to_string_lossy()));
    if items.is_empty() {
        return Err(MediaError::Empty(real));
    }
    Ok(items)
}

/// Shot boundaries from caption page starts: shot i runs from page i's start
/// (0 for the first) to the next page's start (`total` for the last).
pub fn shots(page_starts: &[f64], total: f64) -> Vec<(f64, f64)> {
    let mut cuts: Vec<f64> = page_starts.to_vec();
    if cuts.is_empty() {
        cuts.push(0.0);
    }
    cuts[0] = 0.0;
    (0..cuts.len())
        .map(|i| {
            (
                cuts[i],
                if i + 1 < cuts.len() {
                    cuts[i + 1]
                } else {
                    total
                },
            )
        })
        .filter(|(a, b)| b - a > 0.05)
        .collect()
}

/// Shortest shot made by splitting, in seconds.
pub const MIN_SHOT: f64 = 1.2;

/// Every file the user gave should appear: while there are fewer shots than
/// items, split the longest shot in half (never below `MIN_SHOT`).
pub fn spread(mut shots: Vec<(f64, f64)>, items: usize) -> Vec<(f64, f64)> {
    while shots.len() < items {
        let (i, &(a, b)) = shots
            .iter()
            .enumerate()
            .max_by(|x, y| (x.1 .1 - x.1 .0).total_cmp(&(y.1 .1 - y.1 .0)))
            .unwrap();
        if (b - a) / 2.0 < MIN_SHOT {
            break;
        }
        let mid = (a + b) / 2.0;
        shots.splice(i..=i, [(a, mid), (mid, b)]);
    }
    shots
}

/// Crossfade between shots, in seconds.
pub const XFADE: f64 = 0.25;

/// The transition names a brief may use.
pub const TRANSITIONS: &str =
    "fade, slide, cut, wipe, push, cover, dissolve, blur, circle, dip, flash, pixel, radial, wind, zoom, reveal, iris, split, slice, rise";

/// A transition as (FFmpeg xfade name, seconds). Sideways moves follow the reading direction, so an Arabic video moves
/// the other way. `cut` is a one-frame fade, so the timing stays the same as the others.
pub fn transition(name: Option<&str>, rtl: bool, fps: u32) -> Result<(&'static str, f64), String> {
    let side = |ltr, r| if rtl { r } else { ltr };
    Ok(match name.unwrap_or("fade") {
        "fade" => ("fade", XFADE),
        "slide" => (side("smoothleft", "smoothright"), 0.4),
        "cut" => ("fade", 1.0 / f64::from(fps)),
        "wipe" => (side("wipeleft", "wiperight"), 0.35),
        "push" => (side("slideleft", "slideright"), 0.35),
        "cover" => (side("coverleft", "coverright"), 0.35),
        "dissolve" => ("dissolve", 0.4),
        "blur" => ("hblur", 0.3),
        "circle" => ("circleopen", 0.45),
        "dip" => ("fadeblack", 0.5),
        "flash" => ("fadewhite", 0.3),
        "pixel" => ("pixelize", 0.4),
        "radial" => ("radial", 0.45),
        "wind" => (side("hlwind", "hrwind"), 0.4),
        // 13 Nov 2026 (docs/specs/transitions.md, "Five more names"): plain xfade kinds.
        "reveal" => (side("revealleft", "revealright"), 0.35),
        "iris" => ("circleclose", 0.45),
        "split" => ("vertopen", 0.4),
        "slice" => (side("hlslice", "hrslice"), 0.45),
        "rise" => ("slideup", 0.35),
        // Not an xfade name: see `zoom_step` and `xfade_name`.
        "zoom" => ("zoom", 0.4),
        other => return Err(format!("unknown transition {other}: use {TRANSITIONS}")),
    })
}

/// Extra seconds at the end of a shot that goes into an xfade, past the transition itself: 2 frames. FFmpeg's xfade
/// starts the next shot only at a frame of the first one at or after `offset`, and ends the video when the first one
/// stops before it. Shot lengths and offsets each round to whole frames, so with an overlap of one frame (`cut`) the
/// first shot was sometimes one frame short: the video stopped at that cut (13 Nov 2026: 97 frames of 149, and 103
/// of 206). xfade drops the frames it does not need, so the timing does not change.
pub fn xfade_tail(fps: u32) -> f64 {
    2.0 / f64::from(fps)
}

/// The xfade under a transition: `zoom` is a fade over shots that move (FFmpeg's own `zoomin` washes its middle frame out).
pub fn xfade_name(xf: &str) -> &str {
    if xf == "zoom" {
        "fade"
    } else {
        xf
    }
}

/// The filter that drives through a cut: the last `out_s` seconds of a shot push in to 145 percent, gathering speed, and
/// the first `in_s` seconds of the next settle from 120 percent to 100. One `zoompan` step on the shot, no per-pixel
/// expression (130 CPU seconds for 12 frames, 5 Nov 2026). None when the shot has no zoom on either end.
pub fn zoom_step(
    (w, h): (u32, u32),
    fps: u32,
    d: f64,
    in_s: Option<f64>,
    out_s: Option<f64>,
) -> Option<String> {
    if in_s.is_none() && out_s.is_none() {
        return None;
    }
    let frames = |s: f64| (s * f64::from(fps)).round().max(1.0);
    let mut z = "1".to_string();
    if let Some(s) = out_s {
        let (n, from) = (frames(s), frames(d) - frames(s));
        z = format!("if(gt(on,{from}),1+0.45*pow((on-{from})/{n},2),{z})");
    }
    if let Some(s) = in_s {
        let n = frames(s);
        z = format!("if(lt(on,{n}),1+0.2*pow(1-on/{n},2),{z})");
    }
    Some(format!(
        "zoompan=z='{z}':x='iw/2-(iw/zoom/2)':y='ih/2-(ih/zoom/2)':d=1:s={w}x{h}:fps={fps},setsar=1"
    ))
}

/// A video clip shorter than its shot but at least this share of it plays slower to fill the shot.
/// Shorter clips hold their last frame: a slow-down beyond 1/0.7 (about 1.43x) looks wrong.
pub const SLOW_MIN: f64 = 0.7;

/// A clip of 48 fps or more (brief `smooth`: RIFE doubled its frames) may play up to 2 times slower: it still shows
/// 24 real frames a second.
pub const SLOW_MIN_SMOOTH: f64 = 0.5;

/// The `setpts` factor that stretches a clip of `len` seconds at `fps` to `d` seconds, or None to play it as is
/// (it is long enough) or hold its last frame (it is too short to slow down well).
pub fn stretch((len, fps): (f64, f64), d: f64) -> Option<f64> {
    let min = if fps >= 47.9 {
        SLOW_MIN_SMOOTH
    } else {
        SLOW_MIN
    };
    (len > 0.0 && len < d && len >= min * d).then(|| d / len)
}

/// A smaller picture over `label` during `span`, starting at its own first frame, with a thin white edge. A clip that
/// ends early holds its last frame. Bottom corners stay above the captions.
pub fn inset_graph(
    inset: &crate::brief::Inset,
    input: usize,
    label: &str,
    out: &str,
    (a, b): (f64, f64),
    (w, h): (u32, u32),
) -> String {
    let iw = ((w as f32 * inset.width.unwrap_or(0.4)) as u32 / 2 * 2).max(2);
    let m = w * 4 / 100;
    let e = (w / 270).max(2);
    let corner = inset.corner.as_deref().unwrap_or("top_right");
    let x = if corner.ends_with("left") {
        m.to_string()
    } else {
        format!("W-w-{m}")
    };
    let y = if corner.starts_with("top") {
        (h * 8 / 100).to_string()
    } else {
        // Above a two-line caption.
        format!("{}-h", h * if w > h { 72 } else { 66 } / 100)
    };
    format!(
        "[{input}:v]scale={iw}:{}:force_original_aspect_ratio=decrease:force_divisible_by=2,setsar=1,pad=iw+{}:ih+{}:{e}:{e}:white,setpts=PTS-STARTPTS+{a:.3}/TB[ip{input}];{label}[ip{input}]overlay={x}:{y}:enable='between(t,{a:.3},{b:.3})':eof_action=repeat{out}",
        // A tall clip on a wide frame fits by its height.
        h * if w > h { 64 } else { 50 } / 100,
        2 * e,
        2 * e
    )
}

/// A full-frame layer with alpha over one scene: it fits the frame without stretching, starts at the scene, and goes at
/// the scene's end or its own.
pub fn overlay_graph(
    input: usize,
    label: &str,
    out: &str,
    (a, b): (f64, f64),
    (w, h): (u32, u32),
) -> String {
    format!(
        "[{input}:v]scale={w}:{h}:force_original_aspect_ratio=decrease,format=rgba,setpts=PTS-STARTPTS+{a:.3}/TB[ov{input}];{label}[ov{input}]overlay=(W-w)/2:(H-h)/2:enable='between(t,{a:.3},{b:.3})':eof_action=pass{out}"
    )
}

/// The colour look of the whole picture (brief `look`), as an FFmpeg filter on the background before captions and
/// cards, so text keeps its own colours. `natural` (default) changes nothing. No grain: per-frame noise would hide
/// a frozen picture from the slideshow gate. [`LOOKS`] lists the names.
///
/// The named looks, with one line each (`natural`, which changes nothing, is not listed). Each is one linear chain.
pub const LOOKS: &[(&str, &str)] = &[
    ("warm", "warmer colour, a little more saturation"),
    ("cool", "bluer colour"),
    ("film", "softer colour, more contrast, a vignette"),
    ("punchy", "more contrast and colour, a little sharper"),
    ("mono", "black and white"),
    ("sketch", "grey pencil strokes on light paper"),
    ("lineart", "clean black lines on white"),
    (
        "teal_orange",
        "teal shadows and orange highlights, the blockbuster grade",
    ),
    ("bleach", "bleach bypass: little colour, hard contrast"),
    ("noir", "hard black and white with a dark vignette"),
    ("sepia", "old brown photo tone"),
    ("faded", "lifted blacks and soft colour, a faded print"),
    ("neon", "strong magenta and cyan colour for night and tech"),
    ("golden", "golden hour: warm, bright, rich"),
    (
        "day_for_night",
        "a day shot made to look like night: dark and blue",
    ),
    ("muted", "little colour, calm"),
    ("high_key", "bright, low contrast, airy"),
    ("low_key", "dark, high contrast, a vignette"),
    (
        "duotone",
        "two colours only: deep blue shadows to peach highlights",
    ),
];

/// The FFmpeg filter of a name of [`LOOKS`], of `natural` (None) or of a `.cube` file.
pub fn look(name: Option<&str>) -> Result<Option<String>, String> {
    let named = match name.unwrap_or("natural") {
        "natural" => None,
        "teal_orange" => Some("colorbalance=rs=-0.1:bs=0.12:rh=0.12:bh=-0.1,eq=saturation=1.1:contrast=1.05"),
        "bleach" => Some("eq=saturation=0.45:contrast=1.3:brightness=0.02"),
        "noir" => Some("hue=s=0,eq=contrast=1.35:brightness=-0.03,vignette=angle=PI/4"),
        "sepia" => Some("colorchannelmixer=.393:.769:.189:0:.349:.686:.168:0:.272:.534:.131"),
        "faded" => Some("curves=all='0/0.12 1/0.92',eq=saturation=0.8"),
        "neon" => Some("colorbalance=rs=0.15:bs=0.25:gs=-0.1:rh=0.15:bh=0.2:gm=-0.15,eq=saturation=1.6:contrast=1.15"),
        "golden" => Some("colortemperature=temperature=3200:mix=0.8,colorbalance=rh=0.08:bh=-0.08,eq=saturation=1.2:brightness=0.04"),
        "day_for_night" => Some("colorbalance=bs=0.3:bm=0.2:rs=-0.15:gm=-0.05,eq=brightness=-0.22:saturation=0.5:contrast=1.1"),
        "muted" => Some("eq=saturation=0.6"),
        "high_key" => Some("eq=brightness=0.1:contrast=0.85:saturation=0.9"),
        "low_key" => Some("eq=brightness=-0.1:contrast=1.3,vignette=angle=PI/4"),
        "duotone" => Some(
            "hue=s=0,format=gbrp,lutrgb=r=20+val*0.92:g=24+val*0.65:b=80+val*0.16,scale=out_range=tv,format=yuv420p",
        ),
        "warm" => Some("colortemperature=temperature=5000:mix=0.6,eq=saturation=1.08"),
        "cool" => Some("colortemperature=temperature=8500:mix=0.6"),
        "film" => Some("curves=preset=medium_contrast,eq=saturation=0.85,vignette=angle=PI/5"),
        "punchy" => Some("eq=contrast=1.08:saturation=1.25,unsharp=5:5:0.4"),
        "mono" => Some("hue=s=0,eq=contrast=1.1"),
        // One linear chain (it is pasted between labels, so no split or blend): edges of the grey picture, inverted to
        // dark strokes on light paper (`dilation` thickens them). `sketch`: softer pencil strokes on a cream tone;
        // `lineart`: clean black on white (`colorlevels` sends every grey to black). Back to
        // limited-range yuv420p at the end: the grey steps are full range, and the video came out yuvj420p. No paper grain.
        "sketch" => Some(
            "format=gray,gblur=sigma=1,edgedetect=mode=wires:low=0.02:high=0.06,dilation,negate,gblur=sigma=0.5,\
             format=gbrp,colorlevels=rimin=0.3:gimin=0.3:bimin=0.3,lutrgb=r=40+val*0.84:g=38+val*0.83:b=32+val*0.8,\
             scale=out_range=tv,format=yuv420p",
        ),
        "lineart" => Some(
            "format=gray,gblur=sigma=1.2,edgedetect=mode=wires:low=0.04:high=0.12,dilation,negate,\
             format=gbrp,colorlevels=rimin=0.85:gimin=0.85:bimin=0.85,scale=out_range=tv,format=yuv420p",
        ),
        file if file.to_ascii_lowercase().ends_with(".cube") => {
            // Checked here: a bad LUT would stop FFmpeg only after the voice was made and paid for.
            let real = Path::new(file)
                .canonicalize()
                .map_err(|e| format!("look {file}: {e}"))?;
            let root = Path::new(".").canonicalize().map_err(|e| e.to_string())?;
            if !real.starts_with(&root) {
                return Err(format!("look {file} is outside this project folder"));
            }
            let text = std::fs::read_to_string(&real).map_err(|e| format!("look {file}: {e}"))?;
            let size = text
                .lines()
                .find_map(|l| l.trim().strip_prefix("LUT_3D_SIZE"))
                .and_then(|n| n.trim().parse::<usize>().ok());
            let rows = text
                .lines()
                .filter(|l| {
                    let parts: Vec<&str> = l.split_whitespace().collect();
                    parts.len() == 3 && parts.iter().all(|p| p.parse::<f32>().is_ok())
                })
                .count();
            if size.is_none_or(|n| rows < n * n * n) {
                return Err(format!(
                    "look {file} is not a whole 3D LUT: it needs a LUT_3D_SIZE line and that many rows cubed"
                ));
            }
            let abs = std::path::absolute(file).map_err(|e| e.to_string())?;
            return Ok(Some(format!(
                "lut3d=file={}",
                crate::filterpath::filter_path(&abs)
            )));
        }
        other => {
            return Err(format!(
                "unknown look {other}: use natural, {} or a .cube file",
                LOOKS.iter().map(|(n, _)| *n).collect::<Vec<_>>().join(", ")
            ))
        }
    };
    Ok(named.map(String::from))
}

/// Fits a picture into `w`x`h` with nothing cut: the whole picture, over a blurred copy that fills the frame. Blurred at a
/// quarter of the size: at 1080x1920 the blur costs a sixteenth, and it looks the same.
pub fn fit_blur(w: u32, h: u32, tag: usize) -> String {
    format!(
        "split[fitbg{tag}][fitfg{tag}];[fitbg{tag}]scale={w}:{h}:force_original_aspect_ratio=increase,crop={w}:{h},scale={qw}:{qh},boxblur=10:2,scale={w}:{h},setsar=1[fitb{tag}];[fitfg{tag}]scale={w}:{h}:force_original_aspect_ratio=decrease,setsar=1[fitf{tag}];[fitb{tag}][fitf{tag}]overlay=(W-w)/2:(H-h)/2",
        qw = (w / 8).max(1) * 2,
        qh = (h / 8).max(1) * 2,
    )
}

/// The camera moves a scene may name, with one line each (`docs/specs/motion-recipes.md`). Every zoom move also takes
/// a focus point, `name@x,y` with x and y as fractions of the frame (`ken_burns@0.7,0.3`).
pub const CAMERAS: &[(&str, &str)] = &[
    (
        "push_in",
        "a slow zoom in to the centre, 12 percent over the scene",
    ),
    ("pull_out", "a slow zoom out from 112 percent"),
    (
        "pan_left",
        "the view slides to the left across a 12 percent larger frame",
    ),
    ("pan_right", "the view slides to the right"),
    ("slow_push", "a very slow zoom in, 5 percent, for calm talk"),
    (
        "ken_burns",
        "a push of 18 percent to a focus point: the upper third, or `ken_burns@x,y`",
    ),
    (
        "crash_zoom",
        "a fast zoom in of 40 percent in the first 0.3 s, then it holds",
    ),
    ("crash_out", "starts 40 percent in and snaps out in 0.3 s"),
    (
        "punch_in",
        "a jump to 118 percent at the middle of the scene, a cut inside one shot",
    ),
    ("zoom_steps", "three jumps in: 100, 110, 120 percent"),
    (
        "pull_back_reveal",
        "starts at 150 percent and pulls back to the whole frame, easing out",
    ),
    ("breathe", "zooms in 6 percent and back out over the scene"),
    (
        "bounce_in",
        "zooms in 15 percent on a spring that goes past and settles",
    ),
    (
        "tilt_up",
        "the view moves up across a 12 percent taller frame",
    ),
    ("tilt_down", "the view moves down"),
    ("drift", "a slow diagonal move, up and to the right"),
    (
        "whip_left",
        "the shot comes in on a fast blurred whip to the left, then holds",
    ),
    ("whip_right", "a fast blurred whip to the right"),
    ("whip_up", "a fast blurred whip upward"),
    ("whip_down", "a fast blurred whip downward"),
    (
        "shake",
        "a hard impact shake that dies out in about a second",
    ),
    ("handheld", "a soft, steady handheld sway"),
    (
        "rack_focus",
        "starts out of focus and comes sharp in the first 1.2 s",
    ),
    ("rack_out", "goes out of focus in the last 1.2 s"),
    (
        "split_diopter",
        "the left half sharp, the right half soft, a soft line between (no depth)",
    ),
    ("dutch_angle", "the frame held at a 4 degree tilt"),
    ("roll_left", "the frame slowly rolls 3 degrees to the left"),
    (
        "roll_right",
        "the frame slowly rolls 3 degrees to the right",
    ),
    (
        "spin_settle",
        "starts turned 9 degrees and settles level in 0.8 s",
    ),
    (
        "orbit_left",
        "a pan to the left with a small push and roll, as if the camera goes round",
    ),
    ("orbit_right", "the same to the right"),
    (
        "crane_up",
        "the view rises from the bottom to the top of a zoomed frame",
    ),
    ("crane_down", "the view sinks from the top to the bottom"),
    (
        "parallax",
        "on a photo with the depth part: 3 depth layers slide apart, near and far opposite ways; else the picture as a card over a blurred copy",
    ),
    (
        "float",
        "the picture as a card that floats up and down over a blurred copy",
    ),
    (
        "dolly_zoom",
        "the vertigo look: on a photo with the depth part, the far layers grow while the near one keeps its size; else the edges push in around the centre",
    ),
    (
        "dolly_in",
        "a 3D push in: on a photo with the depth part, the camera walks in and near layers grow more than far ones (20 and 5 percent); else a slow zoom in to the centre, 12 percent",
    ),
];

/// A camera move on a shot (scene `camera`), as filters on the frame already cropped to `w`x`h`, over the shot's `d`
/// seconds. `tag` keeps the labels of a move with two layers unique in the graph (the shot's number). Zooms use
/// `zoompan` on a 2x frame (half-pixel steps, as for stills); pans use a per-frame `crop` on a larger frame (`exact`:
/// 1 px steps, the default rounds to 2 px, a visible stutter on a slow pan).
pub fn camera(
    spec: &str,
    (w, h): (u32, u32),
    d: f64,
    fps: u32,
    tag: usize,
) -> Result<String, String> {
    let (name, focus) = match spec.split_once('@') {
        Some((n, f)) => {
            let xy: Vec<f64> = f.split(',').filter_map(|v| v.trim().parse().ok()).collect();
            match xy[..] {
                [x, y] if (0.0..=1.0).contains(&x) && (0.0..=1.0).contains(&y) => (n, Some((x, y))),
                _ => {
                    return Err(format!(
                        "camera {spec}: the focus is `@x,y`, two fractions from 0 to 1, for example ken_burns@0.7,0.3"
                    ))
                }
            }
        }
        None => (spec, None),
    };
    let n = (d * f64::from(fps)).round().max(1.0);
    let f = f64::from(fps);
    // The focus point, kept inside the picture at each zoom. The centre keeps the old expression.
    let (zx, zy) = match focus.or((name == "ken_burns").then_some((0.5, 0.35))) {
        Some((x, y)) => (
            format!("max(0,min(iw-iw/zoom,{x}*iw-iw/zoom/2))"),
            format!("max(0,min(ih-ih/zoom,{y}*ih-ih/zoom/2))"),
        ),
        None => (
            "iw/2-(iw/zoom/2)".to_string(),
            "ih/2-(ih/zoom/2)".to_string(),
        ),
    };
    let zoom_xy = |z: &str, x: &str, y: &str| {
        format!(
            "scale={}:{},zoompan=z='{z}':x='{x}':y='{y}':d=1:s={w}x{h}:fps={fps}",
            w * 2,
            h * 2
        )
    };
    let zoom = |z: &str| zoom_xy(z, &zx, &zy);
    let even = |v: f64| (v / 2.0).round() as u32 * 2;
    // A per-frame crop of a frame `s` times larger.
    let crop = |s: f64, x: &str, y: &str| {
        format!(
            "scale={}:{},crop={w}:{h}:x='{x}':y='{y}':exact=1",
            even(f64::from(w) * s),
            even(f64::from(h) * s)
        )
    };
    let pan = |x: &str| crop(1.12, x, "(ih-oh)/2");
    let tilt = |y: &str| crop(1.12, "(iw-ow)/2", y);
    let p = format!("min(t/{d:.3},1)");
    // Turned by `a` radians (an expression of t, at most `max`): the frame is made large enough that no corner shows.
    let long = f64::from(w.max(h)) / f64::from(w.min(h));
    let rotate = |a: &str, max: f64| {
        let s = max.cos() + long * max.sin() + 0.02;
        format!(
            "scale={}:{},rotate=a='{a}':ow=iw:oh=ih,crop={w}:{h}",
            even(f64::from(w) * s),
            even(f64::from(h) * s)
        )
    };
    // A fast move across the frame and its mirror, with motion blur (5 frames averaged) for its first `wt` seconds
    // only. The sharp copy is cut to start where the blur ends, so a clip runs on with no jump back.
    let wt = (d / 2.0).min(0.35);
    // A slow 5 percent push, under the moves that would otherwise hold a photo still (the slideshow gate fails a
    // picture that does not move for a second).
    let slow = zoom_xy(
        &format!("1+0.05*on/{n}"),
        "iw/2-(iw/zoom/2)",
        "ih/2-(ih/zoom/2)",
    );
    let whip = |vertical: bool, forward: bool| {
        let (flip, stack, size) = if vertical {
            ("vflip", "vstack", h)
        } else {
            ("hflip", "hstack", w)
        };
        // The move ends on the picture itself, never on its mirror: forward, the mirror comes first.
        let (a, b) = if forward { (0, size) } else { (size, 0) };
        let pair = if forward {
            format!("[cm{tag}c][cm{tag}a]")
        } else {
            format!("[cm{tag}a][cm{tag}c]")
        };
        let pos = format!("{a}+({b}-{a})*(1-pow(1-min(t/{wt:.3},1),3))");
        let (x, y) = if vertical {
            ("0".to_string(), pos)
        } else {
            (pos, "0".to_string())
        };
        format!(
            "split[cm{tag}a][cm{tag}b];[cm{tag}b]{flip}[cm{tag}c];{pair}{stack},crop={w}:{h}:x='{x}':y='{y}',split[cm{tag}d][cm{tag}e];\
             [cm{tag}d]tmix=frames=5,trim=duration={wt:.3}[cm{tag}f];[cm{tag}e]trim=start={wt:.3},setpts=PTS-STARTPTS[cm{tag}g];\
             [cm{tag}f][cm{tag}g]concat=n=2:v=1:a=0,{slow}"
        )
    };
    // The picture as a card at 84 percent over a darker blurred copy of itself.
    let card = |bg_x: &str, fg_x: &str, fg_y: &str| {
        format!(
            "split[cm{tag}a][cm{tag}b];[cm{tag}a]scale={qw}:{qh},boxblur=8:2,scale={bw}:{bh},eq=brightness=-0.12,crop={w}:{h}:x='{bg_x}':y='(ih-oh)/2'[cm{tag}c];\
             [cm{tag}b]scale={fw}:{fh}[cm{tag}d];[cm{tag}c][cm{tag}d]overlay=x='{fg_x}':y='{fg_y}'",
            qw = even(f64::from(w) / 4.0),
            qh = even(f64::from(h) / 4.0),
            bw = even(f64::from(w) * 1.15),
            bh = even(f64::from(h) * 1.15),
            fw = even(f64::from(w) * 0.84),
            fh = even(f64::from(h) * 0.84),
        )
    };
    // The frame mixed with a second copy `two` by `k` (0 keeps the frame, 1 takes the copy), per pixel and frame.
    let mix = |two: &str, k: &str| {
        format!(
            "split[cm{tag}a][cm{tag}b];[cm{tag}b]{two}[cm{tag}c];[cm{tag}a][cm{tag}c]blend=all_expr='A*(1-({k}))+B*({k})'"
        )
    };
    let r = (d / 2.0).min(1.2);
    Ok(match name {
        "push_in" | "dolly_in" => zoom(&format!("1+0.12*on/{n}")),
        "pull_out" => zoom(&format!("1.12-0.12*on/{n}")),
        "slow_push" => zoom(&format!("1+0.05*on/{n}")),
        "ken_burns" => zoom(&format!("1+0.18*on/{n}")),
        "crash_zoom" => zoom(&format!(
            "1+0.4*(1-pow(1-min(on/{c},1),3))+0.05*on/{n}",
            c = 0.3 * f
        )),
        "crash_out" => zoom(&format!(
            "1.45-0.4*(1-pow(1-min(on/{c},1),3))-0.05*on/{n}",
            c = 0.3 * f
        )),
        "punch_in" => zoom(&format!("if(lt(on,{}),1,1.18)", (n / 2.0).round())),
        "zoom_steps" => zoom(&format!("1+0.1*min(floor(3*on/{n}),2)")),
        "pull_back_reveal" => zoom(&format!("1.5-0.5*(1-pow(1-min(on/{n},1),3))")),
        "breathe" => zoom(&format!("1.03-0.03*cos(2*PI*on/{n})")),
        "bounce_in" => zoom(&format!("1.15-0.15*exp(-6*on/{f})*cos(10*on/{f})")),
        "pan_right" => pan(&format!("(iw-ow)*{p}")),
        "pan_left" => pan(&format!("(iw-ow)*(1-{p})")),
        "tilt_up" => tilt(&format!("(ih-oh)*(1-{p})")),
        "tilt_down" => tilt(&format!("(ih-oh)*{p}")),
        "drift" => crop(1.12, &format!("(iw-ow)*{p}"), &format!("(ih-oh)*(1-{p})")),
        "whip_left" => whip(false, false),
        "whip_right" => whip(false, true),
        "whip_up" => whip(true, false),
        "whip_down" => whip(true, true),
        "shake" => crop(
            1.1,
            "(iw-ow)/2*(1+0.9*exp(-4*t)*sin(53*t))",
            "(ih-oh)/2*(1+0.9*exp(-4*t)*cos(47*t))",
        ),
        "handheld" => crop(
            1.06,
            "(iw-ow)/2*(1+0.5*sin(1.1*t)+0.3*sin(2.9*t+1))",
            "(ih-oh)/2*(1+0.5*sin(0.9*t+2)+0.3*sin(2.3*t))",
        ),
        "rack_focus" => mix("gblur=sigma=12", &format!("1-min(T/{r:.3},1)")),
        "rack_out" => mix(
            "gblur=sigma=12",
            &format!("max(0,min((T-{:.3})/{r:.3},1))", d - r),
        ),
        "split_diopter" => format!(
            "{slow},{}",
            mix("gblur=sigma=10", "max(0,min((X/W-0.4)/0.2,1))")
        ),
        "dutch_angle" => format!("{slow},{}", rotate("0.07", 0.07)),
        "roll_left" => rotate(&format!("-0.05*{p}"), 0.05),
        "roll_right" => rotate(&format!("0.05*{p}"), 0.05),
        "spin_settle" => rotate("0.15*pow(1-min(t/0.8,1),3)", 0.15),
        "orbit_left" => format!(
            "{},{}",
            zoom_xy(
                &format!("1.12+0.05*on/{n}"),
                &format!("(iw-iw/zoom)*(1-on/{n})"),
                "ih/2-(ih/zoom/2)"
            ),
            rotate(&format!("0.035*{p}"), 0.035)
        ),
        "orbit_right" => format!(
            "{},{}",
            zoom_xy(
                &format!("1.12+0.05*on/{n}"),
                &format!("(iw-iw/zoom)*on/{n}"),
                "ih/2-(ih/zoom/2)"
            ),
            rotate(&format!("-0.035*{p}"), 0.035)
        ),
        "crane_up" => zoom_xy(
            &format!("1.15+0.05*on/{n}"),
            "iw/2-(iw/zoom/2)",
            &format!("(ih-ih/zoom)*(1-on/{n})"),
        ),
        "crane_down" => zoom_xy(
            &format!("1.15+0.05*on/{n}"),
            "iw/2-(iw/zoom/2)",
            &format!("(ih-ih/zoom)*on/{n}"),
        ),
        "parallax" => card(
            &format!("(iw-ow)*{p}"),
            &format!("(W-w)/2+W*0.04*(1-2*{p})"),
            "(H-h)/2",
        ),
        "float" => card(
            "(iw-ow)/2",
            "(W-w)/2",
            &format!("(H-h)/2+H*0.015*sin(2*PI*t/{:.3})", d.max(1.0)),
        ),
        "dolly_zoom" => mix(
            &zoom_xy(
                &format!("1+0.25*on/{n}"),
                "iw/2-(iw/zoom/2)",
                "ih/2-(ih/zoom/2)",
            ),
            "max(0,min((hypot(X/W-0.5,(Y/H-0.5)*H/W)-0.2)/0.12,1))",
        ),
        other => {
            return Err(format!(
                "unknown camera {other}: use {}",
                CAMERAS
                    .iter()
                    .map(|(n, _)| *n)
                    .collect::<Vec<_>>()
                    .join(", ")
            ))
        }
    })
}

/// FFmpeg inputs and the filter chain for the visual track. Items cycle when
/// there are more shots than items. `lens` holds each item's length in seconds and frame rate when known (empty
/// is fine): a video a little shorter than its shot slows down, see [`stretch`]. `moves` holds a camera move per
/// shot (empty is fine), see [`camera`]; stills keep their own push-in. `into` holds a transition into each shot where a
/// scene asks for its own (empty is fine), the others use `tr`. Output label: `[bg]`.
#[allow(clippy::too_many_arguments)]
pub fn graph(
    items: &[Item],
    lens: &[Option<(f64, f64)>],
    moves: &[Option<String>],
    shots: &[(f64, f64)],
    frame: (u32, u32),
    fps: u32,
    tr: (&str, f64),
    into: &[Option<(&str, f64)>],
) -> (Vec<String>, String) {
    graph_part(items, lens, moves, shots, frame, fps, tr, into, None)
}

/// Some shots of the visual track for a render in more than one process (docs/specs/render-split.md).
pub struct Part<'a> {
    /// The first and the last shot of the part, as places in the full shot list.
    pub shots: (usize, usize),
    /// The frame of the full track where shot `shots.0` starts, see [`shot_frame`].
    pub origin: u64,
    /// The arguments of a `format` filter with the pixel format, colour matrix and range of the full track
    /// (`split::Track::pin`): every shot ends in them, so the xfades work on the same numbers.
    pub format: &'a str,
}

/// The frame of the visual track where a shot starts: FFmpeg's xfade rounds the `offset` that [`graph`] prints (3
/// decimals) to whole frames, halves up.
pub fn shot_frame(shots: &[(f64, f64)], i: usize, fps: u32) -> u64 {
    frames_of(shots[i].0 - shots[0].0, fps)
}

/// Seconds as FFmpeg's xfade counts them in frames: the 3 decimals that the graph prints, rounded, halves up.
pub fn frames_of(secs: f64, fps: u32) -> u64 {
    let ms: u64 = format!("{secs:.3}").replace('.', "").parse().unwrap_or(0);
    (ms * u64::from(fps) + 500) / 1000
}

/// [`graph`], or with `part` only the shots of that part: each shot is built as in the full graph (its length, its
/// motion and its file follow its place in the full list), the FFmpeg inputs count from 0, and the xfade offsets
/// are whole frames from the part's origin. The output `[bg]` is then the full track from frame `origin`.
#[allow(clippy::too_many_arguments)]
pub fn graph_part(
    items: &[Item],
    lens: &[Option<(f64, f64)>],
    moves: &[Option<String>],
    shots: &[(f64, f64)],
    (w, h): (u32, u32),
    fps: u32,
    tr: (&str, f64),
    into: &[Option<(&str, f64)>],
    part: Option<&Part>,
) -> (Vec<String>, String) {
    let tr_into = |i: usize| into.get(i).copied().flatten().unwrap_or(tr);
    let mut inputs = Vec::new();
    let mut chains = Vec::new();
    let n = shots.len();
    if n == 0 {
        return (inputs, String::new());
    }
    let (first, last) = part.map_or((0, n - 1), |p| p.shots);
    for (i, (a, b)) in shots.iter().enumerate().take(last + 1).skip(first) {
        // The FFmpeg input of this shot.
        let inp = i - first;
        let item = &items[i % items.len()];
        let len = lens.get(i % items.len()).copied().flatten();
        // Every shot but the last runs longer by the transition, to overlap the next one. `d` times the motion;
        // `dt` is the length of the stream, with the tail the xfade needs.
        let d = b - a + if i + 1 < n { tr_into(i + 1).1 } else { 0.0 };
        let dt = d + if i + 1 < n { xfade_tail(fps) } else { 0.0 };
        let mv = moves
            .get(i)
            .and_then(|m| m.as_deref())
            .and_then(|m| camera(m, (w, h), d, fps, i).ok())
            .map(|f| format!("{f},"))
            .unwrap_or_default();
        let p = item.path.to_string_lossy().into_owned();
        match item.kind {
            Kind::Video => {
                if item.from > 0.0 {
                    inputs.extend(["-ss".into(), format!("{:.3}", item.from)]);
                }
                // The part ends here: reading on would show whatever comes next in the clip.
                let read = item.to.map_or(dt, |t| dt.min(t - item.from));
                inputs.extend(["-t".into(), format!("{read:.3}"), "-i".into(), p]);
                // Fill the frame (centre crop). `framerate` blends to the output rate, so a 24 or 25 fps clip moves
                // evenly (`fps` repeats every 4th or 5th frame: a visible judder). A clip a little short plays slower, a very short one
                // holds its last frame (tpad stays as the guard for rounding). The camera comes after tpad, so it moves over the whole shot.
                let slow = len
                    .and_then(|l| stretch(l, d))
                    .map(|f| format!("setpts={f:.4}*PTS,"))
                    .unwrap_or_default();
                chains.push(format!(
                    "[{inp}:v]{slow}scale={w}:{h}:force_original_aspect_ratio=increase,crop={w}:{h},setsar=1,framerate=fps={fps},fps={fps},setsar=1,tpad=stop_mode=clone:stop_duration={dt:.3},{mv}setsar=1,trim=duration={dt:.3},setpts=PTS-STARTPTS[s{i}]"
                ));
            }
            Kind::Gradient => {
                inputs.extend([
                    "-f".into(),
                    "lavfi".into(),
                    "-i".into(),
                    crate::template::gradient(w, h, fps, dt),
                ]);
                chains.push(format!(
                    "[{inp}:v]setsar=1,fps={fps},trim=duration={dt:.3},setpts=PTS-STARTPTS[s{i}]"
                ));
            }
            Kind::Image => {
                inputs.extend([
                    "-loop".into(),
                    "1".into(),
                    "-framerate".into(),
                    fps.to_string(),
                    "-t".into(),
                    format!("{dt:.3}"),
                    "-i".into(),
                    p,
                ]);
                // Ken Burns: a slow push-in from 100% to about 110%, rendered at 2x for smooth motion.
                let frames = (d * f64::from(fps)).round().max(1.0);
                // A scene `camera` replaces the default push-in.
                if !mv.is_empty() {
                    chains.push(format!(
                        "[{inp}:v]scale={w}:{h}:force_original_aspect_ratio=increase,crop={w}:{h},setsar=1,fps={fps},{mv}setsar=1,trim=duration={dt:.3},setpts=PTS-STARTPTS[s{i}]"
                    ));
                    continue;
                }
                chains.push(format!(
                    "[{inp}:v]scale={}:{}:force_original_aspect_ratio=increase,crop={}:{},zoompan=z='1+0.1*on/{frames}':x='iw/2-(iw/zoom/2)':y='ih/2-(ih/zoom/2)':d=1:s={w}x{h}:fps={fps},setsar=1,trim=duration={dt:.3},setpts=PTS-STARTPTS[s{i}]",
                    w * 2, h * 2, w * 2, h * 2
                ));
            }
        }
    }
    for (i, (a, b)) in shots.iter().enumerate().take(last + 1).skip(first) {
        let next = (i + 1 < n)
            .then(|| tr_into(i + 1))
            .filter(|t| t.0 == "zoom");
        let d = b - a + if i + 1 < n { tr_into(i + 1).1 } else { 0.0 };
        let came = (i > 0).then(|| tr_into(i)).filter(|t| t.0 == "zoom");
        if let Some(z) = zoom_step((w, h), fps, d, came.map(|t| t.1), next.map(|t| t.1)) {
            let end = format!("[s{i}]");
            let c = &mut chains[i - first];
            let body = c.strip_suffix(&end).unwrap_or(c).to_string();
            *c = format!("{body},{z}{end}");
        }
    }
    if let Some(p) = part {
        for (c, i) in chains.iter_mut().zip(first..) {
            let end = format!("[s{i}]");
            let body = c.strip_suffix(&end).unwrap_or(c).to_string();
            *c = format!("{body},format={}{end}", p.format);
        }
    }
    // Crossfades: shot i+1 starts where shot i ends in the timeline, so the total
    // length (and the audio and captions) stays exactly the same.
    if first == last {
        chains.push(format!("[s{first}]null[bg]"));
    } else {
        let mut prev = format!("s{first}");
        for i in first + 1..=last {
            let out = if i == last {
                "bg".to_string()
            } else {
                format!("x{i}")
            };
            let (xf, xd) = tr_into(i);
            let xf = xfade_name(xf);
            let offset = match part {
                None => format!("{:.3}", shots[i].0 - shots[0].0),
                // Whole frames, in microseconds: FFmpeg rounds them back to the same frames.
                Some(p) => format!(
                    "{:.6}",
                    (shot_frame(shots, i, fps) - p.origin) as f64 / f64::from(fps)
                ),
            };
            chains.push(format!(
                "[{prev}][s{i}]xfade=transition={xf}:duration={xd:.3}:offset={offset}[{out}]"
            ));
            prev = out;
        }
    }
    (inputs, chains.join(";"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_inset_shows_in_its_scene_above_the_captions() {
        let inset = crate::brief::Inset {
            file: "a.mp4".into(),
            corner: Some("bottom_left".into()),
            width: None,
        };
        let g = inset_graph(&inset, 3, "[bg]", "[in1]", (2.0, 5.5), (1080, 1920));
        assert!(g.starts_with("[3:v]scale=432:960:force_original"), "{g}");
        assert!(g.contains("setpts=PTS-STARTPTS+2.000/TB"), "{g}");
        assert!(
            g.contains("[bg][ip3]overlay=43:1267-h:enable='between(t,2.000,5.500)'"),
            "{g}"
        );
    }

    #[test]
    fn zoom_is_a_fade_over_shots_that_move() {
        let item = Item {
            path: "a.mp4".into(),
            kind: Kind::Gradient,
            from: 0.0,
            to: None,
        };
        let t = transition(Some("zoom"), false, 30).unwrap();
        let (_, g) = graph(
            &[item],
            &[],
            &[],
            &[(0.0, 2.0), (2.0, 4.0), (4.0, 6.0)],
            (1080, 1920),
            30,
            t,
            &[],
        );
        assert!(
            g.contains("xfade=transition=fade:duration=0.400:offset=2.000"),
            "{g}"
        );
        assert!(!g.contains("transition=zoom"), "{g}");
        let shot = |i: usize| g.split(';').nth(i).unwrap().to_string();
        // The first shot only pushes in, the last only settles, the middle does both, each ends on its own label.
        assert!(
            shot(0).contains("if(gt(on,60),1+0.45*pow((on-60)/12,2),1)")
                && shot(0).ends_with("[s0]"),
            "{g}"
        );
        assert!(
            shot(2).contains("if(lt(on,12),1+0.2*pow(1-on/12,2),1)") && shot(2).ends_with("[s2]"),
            "{g}"
        );
        assert!(
            shot(1).contains("if(lt(on,12)") && shot(1).contains("if(gt(on,60)"),
            "{g}"
        );
        // Another transition adds no step.
        assert_eq!(zoom_step((1080, 1920), 30, 2.0, None, None), None);
    }

    #[test]
    fn every_named_transition_exists_and_a_scene_can_pick_its_own() {
        for name in TRANSITIONS.split(", ") {
            assert!(transition(Some(name), false, 30).is_ok(), "{name}");
        }
        assert_eq!(transition(Some("wipe"), true, 30).unwrap().0, "wiperight");
        // The five names of 13 Nov 2026: the sideways ones turn in Arabic, the others do not.
        for (name, ltr, rtl) in [
            ("reveal", "revealleft", "revealright"),
            ("slice", "hlslice", "hrslice"),
            ("iris", "circleclose", "circleclose"),
            ("split", "vertopen", "vertopen"),
            ("rise", "slideup", "slideup"),
        ] {
            assert_eq!(transition(Some(name), false, 30).unwrap().0, ltr);
            assert_eq!(transition(Some(name), true, 30).unwrap().0, rtl);
        }
        let item = Item {
            path: "a.mp4".into(),
            kind: Kind::Gradient,
            from: 0.0,
            to: None,
        };
        let (_, g) = graph(
            &[item],
            &[],
            &[],
            &[(0.0, 1.0), (1.0, 2.0), (2.0, 3.0)],
            (108, 192),
            30,
            ("fade", XFADE),
            &[None, None, Some(("radial", 0.45))],
        );
        assert!(
            g.contains("xfade=transition=fade:duration=0.250:offset=1.000"),
            "{g}"
        );
        assert!(
            g.contains("xfade=transition=radial:duration=0.450:offset=2.000"),
            "{g}"
        );
    }

    /// The scene times of the brief that lost its last scene on 13 Nov 2026 (97 frames of 149 at 24 fps).
    #[test]
    fn a_shot_runs_two_frames_past_its_cut_so_the_xfade_reaches_the_next_shot() {
        let item = Item {
            path: "a.png".into(),
            kind: Kind::Image,
            from: 0.0,
            to: None,
        };
        let cuts = [(0.0, 1.317), (1.317, 2.645), (2.645, 4.028), (4.028, 6.21)];
        let tr = transition(Some("cut"), false, 24).unwrap();
        let (inputs, g) = graph(&[item], &[], &[], &cuts, (108, 192), 24, tr, &[]);
        // Shot 3 is 1.383 s plus the one frame of the cut plus the tail: 36 frames. With 34 the video stopped here.
        assert!(
            g.contains("trim=duration=1.508,setpts=PTS-STARTPTS[s2]"),
            "{g}"
        );
        assert!(inputs.contains(&"1.508".to_string()), "{inputs:?}");
        for (i, (a, b)) in cuts.iter().enumerate().take(3) {
            let frames = |s: f64| (s * 24.0).round();
            // Each shot holds a frame at the next offset, however the two round.
            assert!(
                frames(b - a + tr.1 + xfade_tail(24)) - 1.0 >= frames(*b) - frames(*a) + 1.0,
                "{i}"
            );
        }
        // The last shot has no tail, and the motion keeps its own length.
        assert!(
            g.contains("trim=duration=2.182,setpts=PTS-STARTPTS[s3]"),
            "{g}"
        );
        assert!(g.contains("on/33'"), "{g}");
    }

    #[test]
    fn transitions_follow_the_reading_direction() {
        assert_eq!(transition(None, false, 30).unwrap(), ("fade", XFADE));
        assert_eq!(
            transition(Some("slide"), false, 30).unwrap().0,
            "smoothleft"
        );
        assert_eq!(
            transition(Some("slide"), true, 30).unwrap().0,
            "smoothright"
        );
        assert!((transition(Some("cut"), false, 30).unwrap().1 - 1.0 / 30.0).abs() < 1e-9);
        assert!(
            transition(Some("zoomin"), false, 30).is_err(),
            "FFmpeg zoomin washes the middle frame out"
        );
        let items = [
            Item {
                path: "a.mp4".into(),
                kind: Kind::Video,
                from: 0.0,
                to: None,
            },
            Item {
                path: "b.mp4".into(),
                kind: Kind::Video,
                from: 0.0,
                to: None,
            },
        ];
        let (_, g) = graph(
            &items,
            &[],
            &[],
            &[(0.0, 1.0), (1.0, 2.0)],
            (1080, 1920),
            30,
            ("smoothleft", 0.4),
            &[],
        );
        assert!(
            g.contains("xfade=transition=smoothleft:duration=0.400:offset=1.000[bg]"),
            "{g}"
        );
        assert!(g.contains("-t") || g.contains("trim=duration=1.467"), "{g}");
    }

    #[test]
    fn natural_order() {
        let mut v = vec!["clip10.mp4", "clip2.mp4", "Clip1.mp4"];
        v.sort_by_key(|s| natural_key(s));
        assert_eq!(v, ["Clip1.mp4", "clip2.mp4", "clip10.mp4"]);
    }

    #[test]
    fn shots_follow_pages_and_cover_the_whole_video() {
        assert_eq!(
            shots(&[0.1, 3.2, 6.0], 8.5),
            vec![(0.0, 3.2), (3.2, 6.0), (6.0, 8.5)]
        );
        assert_eq!(shots(&[], 4.0), vec![(0.0, 4.0)]);
    }

    #[test]
    fn spread_uses_every_item_but_keeps_shots_long_enough() {
        let s = spread(vec![(0.0, 6.0), (6.0, 8.0)], 4);
        assert_eq!(s.len(), 4);
        assert!(s.iter().all(|(a, b)| b - a >= MIN_SHOT));
        assert_eq!((s[0].0, s[3].1), (0.0, 8.0));
        assert!(s.windows(2).all(|w| w[0].1 == w[1].0), "no gaps: {s:?}");
        assert_eq!(spread(vec![(0.0, 2.0)], 5), vec![(0.0, 2.0)]);
    }

    #[test]
    fn outside_root_is_refused() {
        let root = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        std::fs::write(outside.path().join("a.mp4"), b"x").unwrap();
        assert!(matches!(
            list(outside.path(), root.path()),
            Err(MediaError::OutsideRoot(_))
        ));
    }

    #[test]
    fn a_camera_move_runs_over_a_held_last_frame() {
        let item = Item {
            path: "a.mp4".into(),
            kind: Kind::Video,
            from: 0.0,
            to: None,
        };
        let (_, g) = graph(
            &[item],
            &[Some((5.0, 24.0))],
            &[Some("pan_left".into())],
            &[(0.0, 10.0)],
            (1080, 1920),
            30,
            ("fade", 0.0),
            &[],
        );
        assert!(
            g.find("tpad").unwrap() < g.find("crop=1080:1920:x=").unwrap(),
            "{g}"
        );
    }

    #[test]
    fn camera_moves_are_known_or_refused() {
        assert!(camera("push_in", (1080, 1920), 5.0, 30, 0)
            .unwrap()
            .contains("z='1+0.12*on/150'"));
        assert!(camera("pan_left", (1080, 1920), 5.0, 30, 0)
            .unwrap()
            .contains("scale=1210:2150,crop=1080:1920"));
        assert!(camera("swirl", (1080, 1920), 5.0, 30, 0)
            .unwrap_err()
            .contains("use push_in"));
        // A focus point moves the zoom there; a bad one is refused.
        assert!(camera("ken_burns@0.7,0.3", (1080, 1920), 5.0, 30, 0)
            .unwrap()
            .contains("0.7*iw-iw/zoom/2"));
        assert!(camera("push_in@2,0", (1080, 1920), 5.0, 30, 0).is_err());
        // Two-layer moves carry the shot's tag in their labels, so two shots in one graph do not clash.
        assert!(camera("parallax", (1080, 1920), 5.0, 30, 7)
            .unwrap()
            .contains("[cm7a]"));
        let names: std::collections::HashSet<_> = CAMERAS.iter().map(|(n, _)| n).collect();
        assert_eq!(names.len(), CAMERAS.len());
        for (n, _) in CAMERAS {
            assert!(camera(n, (1080, 1920), 5.0, 30, 0).is_ok(), "{n}");
        }
        let items = vec![Item {
            path: "a.mp4".into(),
            kind: Kind::Video,
            from: 0.0,
            to: None,
        }];
        let (_, g) = graph(
            &items,
            &[],
            &[Some("pull_out".into())],
            &[(0.0, 5.0)],
            (1080, 1920),
            30,
            ("fade", XFADE),
            &[],
        );
        assert!(g.contains("zoompan=z='1.12-0.12*on/150'"), "{g}");
    }

    #[test]
    fn looks_are_known_or_refused() {
        assert_eq!(look(None).unwrap(), None);
        assert_eq!(look(Some("natural")).unwrap(), None);
        assert!(look(Some("film")).unwrap().unwrap().contains("vignette"));
        for name in ["sketch", "lineart"] {
            let f = look(Some(name)).unwrap().unwrap();
            assert!(
                f.contains("edgedetect") && !f.contains('['),
                "{name}: one linear chain, {f}"
            );
        }
        assert!(look(Some("vhs")).unwrap_err().contains("use natural"));
        // Test files live in the project: a file outside is refused.
        let d = tempfile::tempdir_in(".").unwrap();
        let bad = d.path().join("bad.cube");
        std::fs::write(&bad, "hello").unwrap();
        assert!(look(bad.to_str()).unwrap_err().contains("LUT_3D_SIZE"));
        let cut = d.path().join("cut.cube");
        std::fs::write(&cut, "LUT_3D_SIZE 2\n0 0 0\n").unwrap();
        assert!(look(cut.to_str()).unwrap_err().contains("LUT_3D_SIZE"));
        let good = d.path().join("good.cube");
        std::fs::write(&good, format!("LUT_3D_SIZE 2\n{}", "0 0 0\n".repeat(8))).unwrap();
        assert!(look(good.to_str()).unwrap().unwrap().starts_with("lut3d="));
        assert!(look(Some("/no/such.cube")).is_err());
        let outside = tempfile::tempdir().unwrap();
        let far = outside.path().join("far.cube");
        std::fs::write(&far, format!("LUT_3D_SIZE 2\n{}", "0 0 0\n".repeat(8))).unwrap();
        assert!(look(far.to_str()).unwrap_err().contains("outside"));
    }

    #[test]
    fn short_clip_slows_or_holds() {
        assert_eq!(stretch((4.0, 24.0), 5.0), Some(1.25));
        assert_eq!(stretch((3.0, 24.0), 5.0), None); // 60 percent: hold the last frame
        assert_eq!(stretch((3.0, 48.0), 5.0), Some(5.0 / 3.0)); // smoothed: 2x slower is fine
        assert_eq!(stretch((2.0, 48.0), 5.0), None);
        assert_eq!(stretch((6.0, 24.0), 5.0), None); // long enough
        assert_eq!(stretch((0.0, 24.0), 5.0), None);
        let items = vec![Item {
            path: "a.mp4".into(),
            kind: Kind::Video,
            from: 0.0,
            to: None,
        }];
        let (_, g) = graph(
            &items,
            &[Some((4.0, 24.0))],
            &[],
            &[(0.0, 5.0)],
            (1080, 1920),
            30,
            ("fade", XFADE),
            &[],
        );
        assert!(g.starts_with("[0:v]setpts=1.2500*PTS,scale="), "{g}");
        let (_, g) = graph(
            &items,
            &[Some((2.0, 24.0))],
            &[],
            &[(0.0, 5.0)],
            (1080, 1920),
            30,
            ("fade", XFADE),
            &[],
        );
        assert!(g.starts_with("[0:v]scale="), "{g}");
    }

    #[test]
    fn items_cycle_when_shots_outnumber_them() {
        let items = vec![Item {
            path: "a.png".into(),
            kind: Kind::Image,
            from: 0.0,
            to: None,
        }];
        let (inputs, g) = graph(
            &items,
            &[],
            &[],
            &[(0.0, 1.0), (1.0, 2.0)],
            (1080, 1920),
            30,
            ("fade", XFADE),
            &[],
        );
        assert_eq!(inputs.iter().filter(|s| *s == "a.png").count(), 2);
        assert!(
            g.ends_with("[s0][s1]xfade=transition=fade:duration=0.250:offset=1.000[bg]"),
            "{g}"
        );
    }
}
