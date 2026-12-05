//! `export --timeline fcpxml|otio|edl` (G053, G192): the video as an editor's timeline. The picture is cut at its shot changes
//! (one clip per shot, all from the one file), and the sound is the narration and music stems, or the video's own
//! sound. FCPXML 1.10 (Final Cut Pro, DaVinci Resolve) and OpenTimelineIO JSON (Kdenlive, Resolve, many tools) are
//! written from their public specifications; no code read. CMX 3600 EDL for older editors. The chapters go in all
//! three as markers.

use serde_json::{json, Value};
use std::path::Path;

/// One file on the timeline, from 0 for `frames`.
pub struct Sound<'a> {
    pub name: &'a str,
    pub file: &'a Path,
    pub frames: u64,
}

/// Shots as (first frame, frames), from cut times in seconds; together they cover `total` frames.
pub fn shots(cuts: &[f64], fps: u32, total: u64) -> Vec<(u64, u64)> {
    let mut at: Vec<u64> = cuts
        .iter()
        .map(|c| (c * f64::from(fps)).round() as u64)
        .filter(|&f| f > 0 && f < total)
        .collect();
    at.sort_unstable();
    at.dedup();
    let mut out = Vec::new();
    let mut start = 0;
    for f in at.into_iter().chain([total]) {
        if f > start {
            out.push((start, f - start));
            start = f;
        }
    }
    out
}

fn url(p: &Path) -> String {
    let abs = std::path::absolute(p).unwrap_or(p.to_path_buf());
    let s = abs.to_string_lossy().replace('\\', "/");
    let s = if s.starts_with('/') {
        s
    } else {
        format!("/{s}")
    };
    // Only the characters a path may hold that break a URL or XML.
    let enc: String = s
        .chars()
        .map(|c| match c {
            ' ' => "%20".into(),
            '#' => "%23".into(),
            '%' => "%25".into(),
            '&' => "%26".into(),
            '<' => "%3C".into(),
            '>' => "%3E".into(),
            '"' => "%22".into(),
            c => c.to_string(),
        })
        .collect();
    format!("file://{enc}")
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// FCPXML 1.10: one sequence; the shots in the spine; each stem a connected clip on its own lane under the picture.
pub fn fcpxml(
    name: &str,
    video: &Path,
    (w, h): (u32, u32),
    fps: u32,
    shots: &[(u64, u64)],
    sounds: &[Sound],
    markers: &[(f64, String)],
) -> String {
    let t = |f: u64| format!("{f}/{fps}s");
    let total: u64 = shots.iter().map(|s| s.1).sum();
    let mut res = format!(
        "    <format id=\"r1\" name=\"FFVideoFormat{h}p{fps}\" frameDuration=\"1/{fps}s\" width=\"{w}\" height=\"{h}\"/>\n    <asset id=\"r2\" name=\"{}\" start=\"0s\" duration=\"{}\" hasVideo=\"1\" hasAudio=\"1\" format=\"r1\" audioSources=\"1\" audioChannels=\"2\" audioRate=\"48000\">\n      <media-rep kind=\"original-media\" src=\"{}\"/>\n    </asset>\n",
        esc(&video.file_name().unwrap_or_default().to_string_lossy()),
        t(total),
        esc(&url(video))
    );
    for (i, s) in sounds.iter().enumerate() {
        res.push_str(&format!(
            "    <asset id=\"r{}\" name=\"{}\" start=\"0s\" duration=\"{}\" hasAudio=\"1\" audioSources=\"1\" audioChannels=\"2\" audioRate=\"48000\">\n      <media-rep kind=\"original-media\" src=\"{}\"/>\n    </asset>\n",
            i + 3,
            esc(s.name),
            t(s.frames),
            esc(&url(s.file))
        ));
    }
    let mut spine = String::new();
    for (k, (start, len)) in shots.iter().enumerate() {
        // The stems hang on the first shot; with stems, the picture's own sound is turned down.
        spine.push_str(&format!(
            "          <asset-clip ref=\"r2\" name=\"shot {}\" offset=\"{}\" start=\"{}\" duration=\"{}\">\n",
            k + 1,
            t(*start),
            t(*start),
            t(*len)
        ));
        if !sounds.is_empty() {
            spine.push_str("            <adjust-volume amount=\"-96dB\"/>\n");
        }
        if k == 0 {
            for (i, s) in sounds.iter().enumerate() {
                spine.push_str(&format!(
                    "            <asset-clip ref=\"r{}\" lane=\"-{}\" name=\"{}\" offset=\"0s\" start=\"0s\" duration=\"{}\" audioRole=\"{}\"/>\n",
                    i + 3,
                    i + 1,
                    esc(s.name),
                    t(s.frames),
                    if s.name.starts_with("music") { "music" } else { "dialogue" }
                ));
            }
        }
        for (f, m) in frames_of(markers, fps) {
            if f >= *start && f < start + len {
                spine.push_str(&format!(
                    "            <marker start=\"{}\" duration=\"1/{fps}s\" value=\"{}\"/>\n",
                    t(f),
                    esc(&m)
                ));
            }
        }
        spine.push_str("          </asset-clip>\n");
    }
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE fcpxml>\n<fcpxml version=\"1.10\">\n  <resources>\n{res}  </resources>\n  <library>\n    <event name=\"scriptvox\">\n      <project name=\"{}\">\n        <sequence format=\"r1\" duration=\"{}\" tcStart=\"0s\" tcFormat=\"NDF\" audioLayout=\"stereo\" audioRate=\"48k\">\n          <spine>\n{spine}          </spine>\n        </sequence>\n      </project>\n    </event>\n  </library>\n</fcpxml>\n",
        esc(name),
        t(total)
    )
}

fn range(start: u64, len: u64, fps: u32) -> Value {
    json!({"OTIO_SCHEMA": "TimeRange.1",
        "start_time": {"OTIO_SCHEMA": "RationalTime.1", "rate": f64::from(fps), "value": start as f64},
        "duration": {"OTIO_SCHEMA": "RationalTime.1", "rate": f64::from(fps), "value": len as f64}})
}

fn clip(name: &str, file: &Path, start: u64, len: u64, avail: u64, fps: u32) -> Value {
    json!({"OTIO_SCHEMA": "Clip.2", "name": name, "metadata": {}, "effects": [], "markers": [], "enabled": true,
        "source_range": range(start, len, fps),
        "active_media_reference_key": "DEFAULT_MEDIA",
        "media_references": {"DEFAULT_MEDIA": {"OTIO_SCHEMA": "ExternalReference.1", "name": name, "metadata": {},
            "target_url": url(file), "available_range": range(0, avail, fps), "available_image_bounds": null}}})
}

fn track(name: &str, kind: &str, children: Vec<Value>) -> Value {
    track_marked(name, kind, children, vec![])
}

fn track_marked(name: &str, kind: &str, children: Vec<Value>, markers: Vec<Value>) -> Value {
    json!({"OTIO_SCHEMA": "Track.1", "name": name, "kind": kind, "metadata": {}, "effects": [], "markers": markers,
        "enabled": true, "source_range": null, "children": children})
}

/// OpenTimelineIO JSON: a video track of shots, and an audio track per stem, or the video's own sound.
pub fn otio(
    name: &str,
    video: &Path,
    fps: u32,
    shots: &[(u64, u64)],
    sounds: &[Sound],
    markers: &[(f64, String)],
) -> Value {
    let total: u64 = shots.iter().map(|s| s.1).sum();
    let pic: Vec<Value> = shots
        .iter()
        .enumerate()
        .map(|(k, (s, l))| clip(&format!("shot {}", k + 1), video, *s, *l, total, fps))
        .collect();
    let marks = frames_of(markers, fps)
        .into_iter()
        .filter(|(f, _)| *f < total)
        .map(|(f, m)| {
            json!({"OTIO_SCHEMA": "Marker.2", "name": m, "color": "RED", "metadata": {}, "comment": "",
                "marked_range": range(f, 0, fps)})
        })
        .collect();
    let mut tracks = vec![track_marked("V1", "Video", pic, marks)];
    if sounds.is_empty() {
        tracks.push(track(
            "A1",
            "Audio",
            vec![clip("sound", video, 0, total, total, fps)],
        ));
    }
    for (i, s) in sounds.iter().enumerate() {
        tracks.push(track(
            &format!("A{}", i + 1),
            "Audio",
            vec![clip(s.name, s.file, 0, s.frames, s.frames, fps)],
        ));
    }
    json!({"OTIO_SCHEMA": "Timeline.1", "name": name, "metadata": {}, "global_start_time": null,
        "tracks": {"OTIO_SCHEMA": "Stack.1", "name": "tracks", "metadata": {}, "effects": [], "markers": [],
            "enabled": true, "source_range": null, "children": tracks}})
}

/// Marker times as frames, names on one line.
fn frames_of(markers: &[(f64, String)], fps: u32) -> Vec<(u64, String)> {
    markers
        .iter()
        .filter(|(s, _)| s.is_finite() && *s >= 0.0)
        .map(|(s, m)| {
            let one: String = m.split_whitespace().collect::<Vec<_>>().join(" ");
            ((s * f64::from(fps)).round() as u64, one)
        })
        .collect()
}

/// Non-drop timecode HH:MM:SS:FF.
fn tc(f: u64, fps: u32) -> String {
    let fps = u64::from(fps.max(1));
    let s = f / fps;
    format!(
        "{:02}:{:02}:{:02}:{:02}",
        s / 3600,
        s / 60 % 60,
        s % 60,
        f % fps
    )
}

/// CMX 3600 EDL: one event per shot of the picture (with its own sound, or the picture alone when there are stems,
/// then one stereo event per stem), and the markers as `* LOC:` lines under the shot that holds them.
pub fn edl(
    name: &str,
    video: &Path,
    fps: u32,
    shots: &[(u64, u64)],
    sounds: &[Sound],
    markers: &[(f64, String)],
) -> String {
    let line = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut out = format!("TITLE: {}\nFCM: NON-DROP FRAME\n\n", line(name));
    let file = video.file_name().unwrap_or_default().to_string_lossy();
    let marks = frames_of(markers, fps);
    let mut n = 0;
    let track = if sounds.is_empty() { "AA/V" } else { "V" };
    for (start, len) in shots {
        n += 1;
        let (a, b) = (tc(*start, fps), tc(start + len, fps));
        out.push_str(&format!(
            "{n:03}  AX       {track:<5} C        {a} {b} {a} {b}\n* FROM CLIP NAME: {}\n",
            line(&file)
        ));
        for (f, m) in marks
            .iter()
            .filter(|(f, _)| *f >= *start && *f < start + len)
        {
            out.push_str(&format!("* LOC: {} RED     {m}\n", tc(*f, fps)));
        }
        out.push('\n');
    }
    for s in sounds {
        n += 1;
        let (a, b) = (tc(0, fps), tc(s.frames, fps));
        out.push_str(&format!(
            "{n:03}  AX       AA    C        {a} {b} {a} {b}\n* FROM CLIP NAME: {}\n\n",
            line(&s.file.file_name().unwrap_or_default().to_string_lossy())
        ));
    }
    out
}

/// CapCut's token for the draft's own folder: a media path under it moves with the draft
/// (docs/specs/export-timeline.md, CapCut; the constant from capcut-cli-david, MIT).
pub const CAPCUT_DRAFT_DIR: &str =
    "##_draftpath_placeholder_0E685133-18CE-45ED-8CB8-2904A212EC80_##";

/// Every material slot of a CapCut 8 draft, empty unless filled here.
const CAPCUT_SLOTS: &[&str] = &[
    "flowers",
    "videos",
    "tail_leaders",
    "audios",
    "images",
    "texts",
    "effects",
    "stickers",
    "canvases",
    "transitions",
    "audio_effects",
    "audio_fades",
    "beats",
    "material_animations",
    "placeholders",
    "placeholder_infos",
    "speeds",
    "common_mask",
    "chromas",
    "text_templates",
    "realtime_denoises",
    "audio_pannings",
    "audio_pitch_shifts",
    "video_trackings",
    "hsl",
    "drafts",
    "color_curves",
    "hsl_curves",
    "primary_color_wheels",
    "log_color_wheels",
    "video_effects",
    "audio_balances",
    "handwrites",
    "manual_deformations",
    "manual_beautys",
    "plugin_effects",
    "sound_channel_mappings",
    "green_screens",
    "shapes",
    "material_colors",
    "digital_humans",
    "digital_human_model_dressing",
    "smart_crops",
    "ai_translates",
    "audio_track_indexes",
    "loudnesses",
    "vocal_beautifys",
    "vocal_separations",
    "smart_relights",
    "time_marks",
    "multi_language_refs",
    "video_shadows",
    "video_strokes",
    "video_radius",
];

/// A uuid from `seed` and a label: the same run gives the same draft.
fn seeded_uuid(seed: &str, label: &str) -> String {
    use sha2::Digest;
    let h = sha2::Sha256::digest(format!("{seed}\n{label}").as_bytes());
    let mut b = [0u8; 16];
    b.copy_from_slice(&h[..16]);
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let x: String = b.iter().map(|v| format!("{v:02X}")).collect();
    format!(
        "{}-{}-{}-{}-{}",
        &x[..8],
        &x[8..12],
        &x[12..16],
        &x[16..20],
        &x[20..]
    )
}

/// A CapCut (JianYing) draft: `draft_content.json` and `draft_meta_info.json` as JSON. Times are microseconds.
/// `video` and each sound are file names in the draft's `Resources` folder. The shots of the one picture go on the
/// video track (silent when there are sounds), each sound on its own audio track from 0, each cue `(start, end, text)`
/// a text segment. `fold` is the draft folder as written; `made_us` the time to stamp (the run's, so the draft is
/// stable). Shapes from public docs and the MIT capcut-cli-david (docs/specs/export-timeline.md); own code.
#[allow(clippy::too_many_arguments)]
pub fn capcut(
    seed: &str,
    (w, h): (u32, u32),
    fps: u32,
    video: &str,
    shots: &[(u64, u64)],
    sounds: &[(&str, &str)],
    cues: &[(f64, f64, String)],
    fold: &str,
    made_us: i64,
) -> (Value, Value) {
    let n = std::cell::Cell::new(0);
    let id = |what: &str| {
        n.set(n.get() + 1);
        seeded_uuid(seed, &format!("{what} {}", n.get()))
    };
    // Each segment ends where the next frame starts, so the segments add up to the video exactly.
    let us = |f: u64| (f as f64 * 1e6 / f64::from(fps.max(1))).round() as i64;
    let total = us(shots.iter().map(|s| s.1).sum());
    let tr = |start: i64, dur: i64| json!({"start": start, "duration": dur});
    let mut m: serde_json::Map<String, Value> = CAPCUT_SLOTS
        .iter()
        .map(|s| (s.to_string(), json!([])))
        .collect();
    let push = |m: &mut serde_json::Map<String, Value>, slot: &str, v: Value| {
        m[slot].as_array_mut().expect("slot").push(v)
    };
    let path = |f: &str| format!("{CAPCUT_DRAFT_DIR}/Resources/{f}");
    // The small materials every segment points at, one set per segment.
    let companions = |m: &mut serde_json::Map<String, Value>, picture: bool| -> Vec<String> {
        let ids: Vec<String> = (0..if picture { 6 } else { 4 })
            .map(|_| id("companion"))
            .collect();
        push(
            m,
            "speeds",
            json!({"id": ids[0], "type": "speed", "speed": 1.0, "mode": 0, "curve_speed": null}),
        );
        push(
            m,
            "placeholder_infos",
            json!({"id": ids[1], "type": "placeholder_info", "error_path": "",
            "error_text": "", "meta_type": "none", "res_path": "", "res_text": ""}),
        );
        push(
            m,
            "sound_channel_mappings",
            json!({"id": ids[2], "type": "none", "audio_channel_mapping": 0,
            "is_config_open": false}),
        );
        push(
            m,
            "vocal_separations",
            json!({"id": ids[3], "type": "vocal_separation", "choice": 0,
            "enter_from": "", "final_algorithm": "", "production_path": "", "removed_sounds": [], "time_range": null}),
        );
        if picture {
            push(
                m,
                "canvases",
                json!({"id": ids[4], "type": "canvas_color", "album_image": "", "blur": 0.0,
                "color": "", "image": "", "image_id": "", "image_name": "", "source_platform": 0, "team_id": ""}),
            );
            push(
                m,
                "material_colors",
                json!({"id": ids[5], "type": "material_color", "gradient_angle": 90.0,
                "gradient_colors": [], "gradient_percents": [], "height": 0.0, "is_color_clip": false,
                "is_gradient": false, "solid_color": "", "width": 0.0}),
            );
        }
        ids
    };
    let segment = |sid: String,
                   mid: &str,
                   target: Value,
                   source: Value,
                   refs: Vec<String>,
                   volume: f64,
                   render: i64,
                   y: f64| {
        json!({"id": sid, "material_id": mid, "target_timerange": target, "source_timerange": source,
            "speed": 1.0, "volume": volume, "last_nonzero_volume": 1.0, "visible": true, "reverse": false,
            "clip": {"alpha": 1.0, "rotation": 0.0, "scale": {"x": 1.0, "y": 1.0}, "transform": {"x": 0.0, "y": y},
                "flip": {"horizontal": false, "vertical": false}},
            "uniform_scale": {"on": true, "value": 1.0}, "render_index": render, "track_render_index": 0,
            "track_attribute": 0, "extra_material_refs": refs, "common_keyframes": [], "keyframe_refs": [],
            "is_loop": false, "is_tone_modify": false, "intensifies_audio": false, "cartoon": false, "group_id": "",
            "raw_segment_id": "", "template_id": "", "template_scene": "default", "is_placeholder": false,
            "source": "segmentsourcenormal", "state": 0, "desc": ""})
    };
    let track = |tid: String, kind: &str, name: &str, segs: Vec<Value>| {
        json!({"id": tid, "type": kind, "name": name, "attribute": 0, "flag": 0, "is_default_name": false,
            "segments": segs})
    };
    let mut tracks = vec![];
    // The picture: one material per segment (CapCut's rule), all the same file.
    let mut segs = vec![];
    for (start, len) in shots {
        let (a, b) = (us(*start), us(start + len));
        let mid = id("video");
        push(
            &mut m,
            "videos",
            json!({"id": mid, "type": "video", "path": path(video), "material_name": video,
            "duration": total, "width": w, "height": h, "has_audio": true, "category_id": "", "category_name": "local",
            "check_flag": 7, "crop": {"lower_left_x": 0.0, "lower_left_y": 1.0, "lower_right_x": 1.0,
                "lower_right_y": 1.0, "upper_left_x": 0.0, "upper_left_y": 0.0, "upper_right_x": 1.0, "upper_right_y": 0.0},
            "extra_type_option": 0, "local_material_id": "", "media_path": "", "source_platform": 0, "team_id": ""}),
        );
        let refs = companions(&mut m, true);
        let vol = if sounds.is_empty() { 1.0 } else { 0.0 };
        segs.push(segment(
            id("segment"),
            &mid,
            tr(a, b - a),
            tr(a, b - a),
            refs,
            vol,
            14000,
            0.0,
        ));
    }
    tracks.push(track(id("track"), "video", "video", segs));
    for (name, file) in sounds {
        let mid = id("audio");
        push(
            &mut m,
            "audios",
            json!({"id": mid, "type": "extract_music", "name": file, "path": path(file),
            "duration": total, "category_id": "", "category_name": "local", "check_flag": 1, "music_id": "",
            "source_platform": 0, "team_id": "", "wave_points": []}),
        );
        let refs = companions(&mut m, false);
        let seg = segment(
            id("segment"),
            &mid,
            tr(0, total),
            tr(0, total),
            refs,
            1.0,
            11000,
            0.0,
        );
        tracks.push(track(id("track"), "audio", name, vec![seg]));
    }
    let mut segs = vec![];
    for (s, e, text) in cues {
        let a = ((s * 1e6).round() as i64).clamp(0, total);
        let b = ((e * 1e6).round() as i64).clamp(0, total);
        let text = text.trim();
        if b <= a || text.is_empty() {
            continue;
        }
        let mid = id("text");
        // `range` counts UTF-16 code units.
        let content = json!({"text": text, "styles": [{"range": [0, text.encode_utf16().count()], "size": 8.0,
            "bold": false, "italic": false, "underline": false,
            "fill": {"alpha": 1.0, "content": {"render_type": "solid", "solid": {"alpha": 1.0, "color": [1.0, 1.0, 1.0]}}}}]});
        push(
            &mut m,
            "texts",
            json!({"id": mid, "type": "text", "content": content.to_string(), "alignment": 1,
            "font_size": 8.0, "text_color": "#FFFFFF", "typesetting": 0, "letter_spacing": 0.0, "line_spacing": 0.02,
            "line_feed": 1, "line_max_width": 0.82, "force_apply_line_max_width": false, "check_flag": 7,
            "fixed_width": -1.0, "fixed_height": -1.0}),
        );
        let refs = companions(&mut m, false);
        segs.push(segment(
            id("segment"),
            &mid,
            tr(a, b - a),
            Value::Null,
            refs,
            1.0,
            15000,
            -0.75,
        ));
    }
    if !segs.is_empty() {
        tracks.push(track(id("track"), "text", "captions", segs));
    }
    // No machine of ours in the file: platform ids stay empty.
    let platform = json!({"os": "windows", "os_version": "", "app_id": 359289, "app_version": "8.5.0",
        "app_source": "cc", "device_id": "", "hard_disk_id": "", "mac_address": ""});
    let draft_id = seeded_uuid(seed, "draft");
    let content = json!({
        "id": draft_id, "version": 360000, "new_version": "167.0.0", "name": seed, "duration": total,
        "create_time": made_us / 1_000_000, "update_time": made_us / 1_000_000, "fps": f64::from(fps),
        "is_drop_frame_timecode": false, "color_space": -1,
        "config": {"video_mute": false, "record_audio_last_index": 1, "extract_audio_last_index": 1,
            "original_sound_last_index": 1, "subtitle_recognition_id": "", "subtitle_taskinfo": [],
            "lyrics_recognition_id": "", "lyrics_taskinfo": [], "subtitle_sync": true, "lyrics_sync": true,
            "voice_change_sync": false, "sticker_max_index": 1, "adjust_max_index": 1, "material_save_mode": 0,
            "export_range": null, "maintrack_adsorb": true, "combination_max_index": 1, "attachment_info": [],
            "zoom_info_params": null, "system_font_list": [], "multi_language_mode": "none",
            "multi_language_main": "none", "multi_language_current": "none", "multi_language_list": [],
            "subtitle_keywords_config": null, "use_float_render": false},
        "canvas_config": {"ratio": "original", "width": w, "height": h, "background": null},
        "tracks": tracks, "group_container": null, "materials": m,
        "keyframes": {"videos": [], "audios": [], "texts": [], "stickers": [], "filters": [], "adjusts": [],
            "handwrites": [], "effects": []},
        "keyframe_graph_list": [], "platform": platform, "last_modified_platform": platform,
        "mutable_config": null, "cover": null, "retouch_cover": null, "extra_info": null, "relationships": [],
        "render_index_track_mode_on": true, "free_render_index_mode_on": false, "static_cover_image_path": "",
        "source": "default", "time_marks": null, "path": "", "lyrics_effects": [],
        "uneven_animation_template_info": {"composition": "", "content": "", "order": "", "sub_template_info_list": []},
        "draft_type": "video", "smart_ads_info": {"page_from": "", "routine": "", "draft_url": ""},
    });
    let root = Path::new(fold)
        .parent()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();
    let name = Path::new(fold)
        .file_name()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();
    let kinds: Vec<Value> = [0, 1, 2, 3, 6, 7, 8]
        .iter()
        .map(|t| json!({"type": t, "value": []}))
        .collect();
    let meta = json!({
        "cloud_draft_cover": false, "cloud_draft_sync": false, "draft_cover": "draft_cover.jpg",
        "draft_fold_path": fold, "draft_id": draft_id, "draft_is_invisible": false, "draft_is_from_deeplink": "false",
        "draft_materials": kinds,
        "draft_materials_copied_info": [], "draft_name": name, "draft_need_rename_folder": false,
        "draft_new_version": "167.0.0", "draft_removable_storage_device": "", "draft_root_path": root,
        "draft_segment_extra_info": [], "draft_timeline_materials_size_": 0, "draft_type": "",
        "tm_draft_cloud_completed": "", "tm_draft_cloud_entry_id": -1, "tm_draft_cloud_modified": 0,
        "tm_draft_cloud_parent_entry_id": -1, "tm_draft_cloud_space_id": -1, "tm_draft_cloud_user_id": -1,
        "tm_draft_create": made_us, "tm_draft_modified": made_us, "tm_draft_removed": 0, "tm_duration": total,
    });
    (content, meta)
}

/// `edit --keep-timeline` (G203): the picture track of an editor's timeline (OTIO, FCPXML or EDL) as the parts of the
/// video to keep, in seconds of the video, in the timeline's order. Every clip must come from `video` (by its file
/// name); gaps are skipped. Only the shapes ScriptVox writes and the common ones are read: OTIO `Clip` on the first
/// video track, FCPXML `asset-clip` in the spine, EDL video events.
pub fn keep_from(
    text: &str,
    file: &Path,
    video: &Path,
    fps: f64,
) -> Result<Vec<(f64, f64)>, String> {
    let name = video
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let same = |src: &str| {
        let s = src.replace("%20", " ");
        s.rsplit(['/', '\\']).next() == Some(name.as_str())
    };
    let ext = file
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    let parts = match ext.as_str() {
        "otio" => otio_parts(text, &same)?,
        "fcpxml" => fcpxml_parts(text, &same)?,
        "edl" => edl_parts(text, &same, fps)?,
        _ => return Err("the timeline is an .otio, .fcpxml or .edl file".into()),
    };
    if parts.is_empty() {
        return Err(format!(
            "the timeline has no clip of {name} on its picture track"
        ));
    }
    Ok(parts)
}

fn otio_parts(text: &str, same: &dyn Fn(&str) -> bool) -> Result<Vec<(f64, f64)>, String> {
    let v: Value = serde_json::from_str(text).map_err(|e| format!("not OTIO JSON: {e}"))?;
    let tracks = v["tracks"]["children"].as_array().ok_or("no tracks")?;
    let pic = tracks
        .iter()
        .find(|t| t["kind"] == "Video")
        .ok_or("no video track")?;
    let mut out = Vec::new();
    for c in pic["children"].as_array().into_iter().flatten() {
        if !c["OTIO_SCHEMA"]
            .as_str()
            .is_some_and(|s| s.starts_with("Clip"))
        {
            continue;
        }
        let url = c["media_references"]["DEFAULT_MEDIA"]["target_url"]
            .as_str()
            .or(c["media_reference"]["target_url"].as_str())
            .unwrap_or("");
        if !same(url) {
            return Err(format!("a clip comes from another file: {url}"));
        }
        let r = &c["source_range"];
        let rate = r["start_time"]["rate"]
            .as_f64()
            .filter(|x| *x > 0.0)
            .ok_or("a clip has no rate")?;
        let s = r["start_time"]["value"]
            .as_f64()
            .ok_or("a clip has no start")?
            / rate;
        let d = r["duration"]["value"]
            .as_f64()
            .ok_or("a clip has no duration")?
            / rate;
        out.push((s, s + d));
    }
    Ok(out)
}

/// `"30/30s"`, `"2s"` or `"1001/30000s"` to seconds.
fn rational(t: &str) -> Option<f64> {
    let t = t.trim().strip_suffix('s')?;
    match t.split_once('/') {
        Some((a, b)) => Some(a.parse::<f64>().ok()? / b.parse::<f64>().ok()?.max(1e-9)),
        None => t.parse().ok(),
    }
}

/// The value of `name="..."` in one XML tag.
fn attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let key = format!(" {name}=\"");
    let i = tag.find(&key)? + key.len();
    tag[i..].split('"').next()
}

fn fcpxml_parts(text: &str, same: &dyn Fn(&str) -> bool) -> Result<Vec<(f64, f64)>, String> {
    // The assets: id to the file.
    let mut src = std::collections::HashMap::new();
    for chunk in text.split("<asset ").skip(1) {
        let head = format!(" {}", chunk.split('>').next().unwrap_or(""));
        let id = attr(&head, "id").unwrap_or("").to_string();
        let file = chunk
            .split("<media-rep")
            .nth(1)
            .and_then(|m| attr(m, "src"))
            .or_else(|| attr(&head, "src"))
            .unwrap_or("")
            .to_string();
        src.insert(id, file);
    }
    let spine = text
        .split("<spine>")
        .nth(1)
        .and_then(|s| s.split("</spine>").next())
        .ok_or("no spine")?;
    let mut out = Vec::new();
    // Only clips at the top of the spine: a connected clip (with a `lane`) is not on the picture track.
    for chunk in spine.split("<asset-clip").skip(1) {
        let tag = format!(" {}", chunk.split('>').next().unwrap_or(""));
        if attr(&tag, "lane").is_some() {
            continue;
        }
        let file = attr(&tag, "ref")
            .and_then(|r| src.get(r))
            .cloned()
            .unwrap_or_default();
        if !same(&file) {
            return Err(format!("a clip comes from another file: {file}"));
        }
        let s = attr(&tag, "start").and_then(rational).unwrap_or(0.0);
        let d = attr(&tag, "duration")
            .and_then(rational)
            .ok_or("a clip has no duration")?;
        out.push((s, s + d));
    }
    if out.is_empty() && spine.contains("<clip") {
        return Err(
            "this FCPXML has `clip` elements, not `asset-clip`: export it again with plain clips"
                .into(),
        );
    }
    Ok(out)
}

/// `01:00:02:15` at `fps` to seconds.
fn timecode(t: &str, fps: f64) -> Option<f64> {
    let p: Vec<f64> = t
        .split([':', ';'])
        .map(|x| x.parse::<f64>().ok())
        .collect::<Option<_>>()?;
    (p.len() == 4).then(|| p[0] * 3600.0 + p[1] * 60.0 + p[2] + p[3] / fps.round().max(1.0))
}

fn edl_parts(text: &str, same: &dyn Fn(&str) -> bool, fps: f64) -> Result<Vec<(f64, f64)>, String> {
    let mut out = Vec::new();
    let mut lines = text.lines().peekable();
    while let Some(l) = lines.next() {
        let f: Vec<&str> = l.split_whitespace().collect();
        // NNN REEL TRACK C src_in src_out rec_in rec_out
        if f.len() < 8 || !f[0].chars().all(|c| c.is_ascii_digit()) || f[3] != "C" {
            continue;
        }
        if !f[2].contains('V') && f[2] != "B" {
            continue;
        }
        let name = lines
            .peek()
            .and_then(|n| n.strip_prefix("* FROM CLIP NAME:"))
            .map(str::trim)
            .unwrap_or("");
        if !name.is_empty() && !same(name) {
            return Err(format!("a clip comes from another file: {name}"));
        }
        let (s, e) = (timecode(f[4], fps), timecode(f[5], fps));
        let (Some(s), Some(e)) = (s, e) else {
            return Err(format!("not a timecode: {l}"));
        };
        out.push((s, e));
    }
    Ok(out)
}

/// The parts in seconds as an `edit --keep` value, touching parts joined. Err when the timeline puts a later part
/// first or two parts overlap: `edit` keeps time order.
pub fn keep_value(parts: &[(f64, f64)]) -> Result<String, String> {
    let mut joined: Vec<(f64, f64)> = Vec::new();
    for &(s, e) in parts {
        match joined.last_mut() {
            Some(last) if (s - last.1).abs() < 0.02 => last.1 = e,
            Some(last) if s < last.1 => {
                return Err(format!("the timeline puts the part at {s:.2} s after the part that ends at {:.2} s: edit keeps the video's own order", last.1))
            }
            _ => joined.push((s, e)),
        }
    }
    Ok(joined
        .iter()
        .map(|(s, e)| format!("{s:.3}-{e:.3}"))
        .collect::<Vec<_>>()
        .join(","))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shots_cover_the_video_once() {
        assert_eq!(
            shots(&[1.0, 2.5, 2.5, 0.0, 9.0], 30, 120),
            vec![(0, 30), (30, 45), (75, 45)]
        );
        assert_eq!(shots(&[], 25, 50), vec![(0, 50)]);
    }

    /// Parse-back: the OTIO tracks add up to the video, and the FCPXML spine does too.
    #[test]
    fn timelines_read_back() {
        let v = Path::new("/tmp/a b&c.mp4");
        let n = Path::new("/tmp/narration.wav");
        let sh = shots(&[2.0, 5.0], 30, 300);
        let sounds = [Sound {
            name: "narration",
            file: n,
            frames: 300,
        }];
        let o = otio("x", v, 30, &sh, &sounds, &[]);
        let back: Value = serde_json::from_str(&o.to_string()).unwrap();
        let tr = back["tracks"]["children"].as_array().unwrap();
        assert_eq!(tr.len(), 2);
        let sum: f64 = tr[0]["children"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| c["source_range"]["duration"]["value"].as_f64().unwrap())
            .sum();
        assert_eq!(sum, 300.0);
        assert_eq!(
            tr[0]["children"][0]["media_references"]["DEFAULT_MEDIA"]["target_url"],
            "file:///tmp/a%20b%26c.mp4"
        );
        let x = fcpxml("x", v, (1080, 1920), 30, &sh, &sounds, &[]);
        let durs: u64 = x
            .lines()
            .filter(|l| l.contains("name=\"shot "))
            .map(|l| {
                let d = l.split("duration=\"").nth(1).unwrap();
                d.split('/').next().unwrap().parse::<u64>().unwrap()
            })
            .sum();
        assert_eq!(durs, 300);
        assert_eq!(
            x.matches("<asset-clip").count(),
            x.matches("</asset-clip>").count() + 1
        );
        assert!(x.contains("lane=\"-1\""));
    }

    /// G192: a chapter is a marker in the shot that holds it, in all three files; the EDL events add up.
    #[test]
    fn chapters_are_markers_and_the_edl_adds_up() {
        let v = Path::new("/tmp/v.mp4");
        let n = Path::new("/tmp/narration.wav");
        let sh = shots(&[2.0, 5.0], 30, 300);
        let sounds = [Sound {
            name: "narration",
            file: n,
            frames: 300,
        }];
        let marks = [
            (0.0, "Intro".to_string()),
            (5.5, "The <second>\npart".to_string()),
        ];
        let x = fcpxml("x", v, (1080, 1920), 30, &sh, &sounds, &marks);
        assert_eq!(x.matches("<marker ").count(), 2);
        assert!(
            x.contains(
                "<marker start=\"165/30s\" duration=\"1/30s\" value=\"The &lt;second&gt; part\"/>"
            ),
            "{x}"
        );
        let third = x.split("name=\"shot 3\"").nth(1).unwrap();
        assert!(
            third.contains("165/30s"),
            "the marker is in the shot that holds it"
        );
        let o = otio("x", v, 30, &sh, &sounds, &marks);
        let m = &o["tracks"]["children"][0]["markers"];
        assert_eq!(m.as_array().unwrap().len(), 2);
        assert_eq!(m[1]["marked_range"]["start_time"]["value"], 165.0);
        let e = edl("x", v, 30, &sh, &sounds, &marks);
        assert!(e.starts_with("TITLE: x\nFCM: NON-DROP FRAME\n"));
        assert!(
            e.contains(
                "001  AX       V     C        00:00:00:00 00:00:02:00 00:00:00:00 00:00:02:00"
            ),
            "{e}"
        );
        assert!(
            e.contains("003  AX       V     C        00:00:05:00 00:00:10:00"),
            "{e}"
        );
        assert!(
            e.contains("* LOC: 00:00:05:15 RED     The <second> part"),
            "{e}"
        );
        assert!(
            e.contains("004  AX       AA    C        00:00:00:00 00:00:10:00"),
            "{e}"
        );
        assert!(edl("x", v, 30, &sh, &[], &[]).contains("AA/V"));
        assert_eq!(tc(3600 * 25 + 24, 25), "01:00:00:24");
    }

    /// CapCut draft: segment counts, microseconds that add up to the video, ids that hold and repeat, UTF-16 ranges.
    #[test]
    fn capcut_draft_adds_up() {
        // 9.467 s at 30 fps in 3 shots: 284 frames.
        let sh = shots(&[3.333, 6.033], 30, 284);
        let sounds = [("narration", "narration.wav"), ("music", "music.wav")];
        let cues = vec![
            (0.0, 1.5, "Hello there".to_string()),
            (1.5, 3.0, "مرحبا 👋".to_string()),
            (9.0, 12.0, "past the end".to_string()),
            (2.0, 2.0, "empty".to_string()),
        ];
        let (c, meta) = capcut(
            "r_1",
            (1080, 1920),
            30,
            "video.mp4",
            &sh,
            &sounds,
            &cues,
            "/x/capcut-r_1",
            7,
        );
        let c: Value = serde_json::from_str(&c.to_string()).unwrap();
        let total = (284.0_f64 * 1e6 / 30.0).round() as i64;
        assert_eq!(c["duration"], total);
        assert_eq!(meta["tm_duration"], total);
        let tr = c["tracks"].as_array().unwrap();
        let kinds: Vec<&str> = tr.iter().map(|t| t["type"].as_str().unwrap()).collect();
        assert_eq!(kinds, ["video", "audio", "audio", "text"]);
        let segs = |i: usize| tr[i]["segments"].as_array().unwrap().clone();
        assert_eq!(segs(0).len(), 3);
        let mut at = 0;
        for s in segs(0) {
            assert_eq!(s["target_timerange"]["start"], at, "the shots touch");
            at += s["target_timerange"]["duration"].as_i64().unwrap();
            assert_eq!(s["volume"], 0.0, "the stems carry the sound");
        }
        assert_eq!(at, total);
        for i in [1, 2] {
            assert_eq!(segs(i).len(), 1);
            assert_eq!(segs(i)[0]["target_timerange"]["duration"], total);
        }
        let texts = segs(3);
        assert_eq!(texts.len(), 3, "an empty cue goes");
        assert_eq!(texts[2]["target_timerange"]["start"], 9_000_000);
        assert_eq!(
            texts[2]["target_timerange"]["duration"],
            total - 9_000_000,
            "clamped to the end"
        );
        // Every id is unique and every reference points at a material.
        let mats = c["materials"].as_object().unwrap();
        let ids: Vec<&str> = mats
            .values()
            .flat_map(|v| v.as_array().unwrap())
            .map(|m| m["id"].as_str().unwrap())
            .collect();
        let set: std::collections::HashSet<_> = ids.iter().collect();
        assert_eq!(set.len(), ids.len());
        for t in tr {
            for s in t["segments"].as_array().unwrap() {
                assert!(set.contains(&s["material_id"].as_str().unwrap()));
                for r in s["extra_material_refs"].as_array().unwrap() {
                    assert!(set.contains(&r.as_str().unwrap()));
                }
            }
        }
        // The Arabic and emoji cue: 5 + 1 + 2 UTF-16 units.
        let t1: Value =
            serde_json::from_str(mats["texts"][1]["content"].as_str().unwrap()).unwrap();
        assert_eq!(t1["styles"][0]["range"], json!([0, 8]));
        assert!(mats["videos"][0]["path"]
            .as_str()
            .unwrap()
            .starts_with(CAPCUT_DRAFT_DIR));
        assert_eq!(meta["draft_root_path"], "/x");
        assert_eq!(meta["draft_name"], "capcut-r_1");
        // The same run gives the same draft; another run another.
        let again = capcut(
            "r_1",
            (1080, 1920),
            30,
            "video.mp4",
            &sh,
            &sounds,
            &cues,
            "/x/capcut-r_1",
            7,
        );
        assert_eq!(again.0, c);
        let other = capcut(
            "r_2",
            (1080, 1920),
            30,
            "video.mp4",
            &sh,
            &sounds,
            &cues,
            "/x/capcut-r_1",
            7,
        );
        assert_ne!(other.0["id"], c["id"]);
        // No stems: the picture keeps its own sound.
        let (plain, _) = capcut(
            "r_1",
            (1080, 1920),
            30,
            "video.mp4",
            &sh,
            &[],
            &[],
            "/x/d",
            7,
        );
        assert_eq!(plain["tracks"].as_array().unwrap().len(), 1);
        assert_eq!(plain["tracks"][0]["segments"][0]["volume"], 1.0);
    }

    /// G203: each timeline ScriptVox writes reads back as the same shots, and an editor's cut becomes `--keep`.
    #[test]
    fn timelines_read_back_as_keep_parts() {
        let v = Path::new("/tmp/a b/video.mp4");
        let sh = shots(&[2.0, 5.0], 30, 300);
        let want: Vec<(f64, f64)> = sh
            .iter()
            .map(|(s, l)| (*s as f64 / 30.0, (s + l) as f64 / 30.0))
            .collect();
        let near = |a: &[(f64, f64)]| {
            a.len() == want.len()
                && a.iter()
                    .zip(&want)
                    .all(|(x, y)| (x.0 - y.0).abs() < 0.01 && (x.1 - y.1).abs() < 0.01)
        };
        let o = otio("x", v, 30, &sh, &[], &[]).to_string();
        assert!(near(&keep_from(&o, Path::new("t.otio"), v, 30.0).unwrap()));
        let x = fcpxml("x", v, (1080, 1920), 30, &sh, &[], &[]);
        assert!(near(
            &keep_from(&x, Path::new("t.fcpxml"), v, 30.0).unwrap()
        ));
        let e = edl("x", v, 30, &sh, &[], &[]);
        assert!(near(&keep_from(&e, Path::new("t.edl"), v, 30.0).unwrap()));
        assert_eq!(keep_value(&want).unwrap(), "0.000-10.000");
        // An editor removed the middle shot: two parts.
        assert_eq!(
            keep_value(&[want[0], want[2]]).unwrap(),
            "0.000-2.000,5.000-10.000"
        );
        assert!(
            keep_value(&[want[2], want[0]]).is_err(),
            "a later part first"
        );
        assert!(keep_from(&o, Path::new("t.otio"), Path::new("other.mp4"), 30.0).is_err());
        assert!(keep_from("x", Path::new("t.mov"), v, 30.0).is_err());
    }
}
