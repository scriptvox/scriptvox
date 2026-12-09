//! Brief `caption_outline` and `caption_box`: the outline and the box of the main captions. See
//! docs/specs/caption-style.md. The values go into the `Style: Cap,` line that `captions::to_ass` wrote; with
//! neither field the file is not touched.

/// The widest outline, in px on a 1080 px short side.
pub const MAX_OUTLINE: f64 = 12.0;

/// The three style fields of the main captions, as every command takes them: brief `caption_size`,
/// `caption_outline` and `caption_box` (`make`, `resume`), and the flags of `edit`, `dub` and `clips`.
#[derive(Debug, Clone, Default, clap::Args)]
pub struct Style {
    /// Caption size: small, normal, large or 50% to 200%. In `edit`, `large@top` or `@middle` also places them, and
    /// `@auto` moves each page off the faces (needs `setup face-restore`).
    #[arg(long = "caption-size", value_name = "SIZE")]
    pub size: Option<String>,
    /// Caption outline: 0 to 12 px.
    #[arg(long = "caption-outline", value_name = "PX")]
    pub outline: Option<f64>,
    /// Caption box: 0 (none) to 1 (black).
    #[arg(long = "caption-box", value_name = "0-1")]
    pub box_: Option<f64>,
    /// Caption colour: #RRGGBB (default white).
    #[arg(
        long = "caption-colour",
        alias = "caption-color",
        value_name = "#RRGGBB"
    )]
    pub colour: Option<String>,
}

impl Style {
    pub fn is_set(&self) -> bool {
        self.size.is_some()
            || self.outline.is_some()
            || self.box_.is_some()
            || self.colour.is_some()
    }

    /// A problem with the fields and its fix line: the one check of every command. `captions` is the caption style.
    pub fn check(&self, captions: Option<&str>) -> Option<(String, &'static str)> {
        if let Err(e) = crate::captions::size_scale(self.size.as_deref()) {
            return Some((
                e,
                "Use caption_size small, normal, large or a percent such as 115% (brief: \"caption_size\": \"115%\"; flag: --caption-size 115%).",
            ));
        }
        problem(self.outline, self.box_, self.colour.as_deref(), captions).map(|e| {
            (
                e.clone(),
                if e.starts_with("caption_colour") {
                    "Give a light colour as #RRGGBB, for example --caption-colour #FFD400 (brief: \"caption_colour\": \"#FFD400\")."
                } else {
                    "Example: \"caption_box\": 0, \"caption_outline\": 4 (flags: --caption-box 0 --caption-outline 4). See `scriptvox schema brief`."
                },
            )
        })
    }

    /// The size as a fraction, for `make::caption_pages`. A bad value is refused by `check` before this.
    pub fn scale(&self) -> (u32, u32) {
        crate::captions::size_scale(self.size.as_deref()).unwrap_or((1, 1))
    }

    /// The caption file with the outline and the box. `short` is the frame's short side in px.
    pub fn apply(&self, ass: &str, short: u32) -> String {
        apply(ass, self.outline, self.box_, short)
    }
}

/// A problem with the two fields, for the brief check. `captions` is the caption style (`karaoke`, `pop`, `reveal`).
pub fn problem(
    outline: Option<f64>,
    box_: Option<f64>,
    colour: Option<&str>,
    captions: Option<&str>,
) -> Option<String> {
    if let Some(c) = colour {
        let Some(k) = crate::captions::contrast_on_black(c)
            .filter(|_| crate::captions::ass_colour(c).is_some())
        else {
            return Some(format!(
                "caption_colour is a colour as #RRGGBB, such as #FFD400, not {c:?}"
            ));
        };
        // The letters sit on the black box or inside a black outline, so a dark colour cannot be read.
        if k < 3.0 {
            return Some(format!(
                "caption_colour {c} is too dark to read on the black caption box and outline (contrast {k:.1}, 3 or more): give a lighter colour"
            ));
        }
    }
    if outline.is_some_and(|o| !(0.0..=MAX_OUTLINE).contains(&o)) {
        return Some(format!(
            "caption_outline is 0 to {MAX_OUTLINE} (px on a 1080 px short side)"
        ));
    }
    if box_.is_some_and(|b| !(0.0..=1.0).contains(&b)) {
        return Some("caption_box is the box's opacity, 0 (no box) to 1 (solid black)".into());
    }
    if box_.is_some_and(|b| b > 0.0) && captions == Some("reveal") {
        return Some(
            "captions reveal has no box (a box would show the page's width before its words): remove caption_box, or use captions karaoke or pop"
                .into(),
        );
    }
    None
}

/// The caption file with the brief's text colour (`#RRGGBB`) in place of white: the `Cap` style's unsaid words, and
/// the turns back to white inside its lines (`reveal`, an emphasised word). Run it after the accent takes its place,
/// so a text colour equal to the default accent is not repainted. Hook, cards, labels and the second line keep theirs.
pub fn text_colour(ass: &str, colour: Option<&str>) -> String {
    let Some(c) = colour.and_then(crate::captions::ass_colour) else {
        return ass.to_string();
    };
    let tag = format!("&H{}&", &c[4..]);
    let mut out = String::with_capacity(ass.len());
    for l in ass.lines() {
        if l.starts_with("Style: Cap,") {
            let mut f: Vec<&str> = l.split(',').collect();
            if f.len() > 4 {
                f[4] = &c;
            }
            out.push_str(&f.join(","));
        } else if l.starts_with("Dialogue:") && l.split(',').nth(3) == Some("Cap") {
            out.push_str(&l.replace("&HFFFFFF&", &tag));
        } else {
            out.push_str(l);
        }
        out.push('\n');
    }
    out
}

/// True when the text colour is so near the spoken-word highlight (`accent`, default the yellow `ACCENT`) that the
/// highlight cannot be seen: every channel within 48.
pub fn highlight_lost(colour: Option<&str>, accent: Option<&str>) -> bool {
    let rgb = |h: &str| -> Option<[i32; 3]> {
        let h = h.strip_prefix('#').filter(|h| h.len() == 6)?;
        let ch = |i: usize| i32::from_str_radix(&h[i..i + 2], 16).ok();
        Some([ch(0)?, ch(2)?, ch(4)?])
    };
    let (Some(t), Some(a)) = (colour.and_then(rgb), rgb(accent.unwrap_or("#FFE500"))) else {
        return false;
    };
    (0..3).all(|i| (t[i] - a[i]).abs() <= 48)
}

/// The caption style with the brief's outline and box. `short` is the frame's short side in px.
///
/// Measured with libass (13 Nov 2026): with BorderStyle 4 the outline is drawn around the letters in OutlineColour,
/// and the box is padded by Outline plus Shadow. So a box and a real outline can stand together, and Shadow keeps the
/// padding the box had before.
pub fn apply(ass: &str, outline: Option<f64>, box_: Option<f64>, short: u32) -> String {
    if outline.is_none() && box_.is_none() {
        return ass.to_string();
    }
    let mut out = String::with_capacity(ass.len() + 16);
    for l in ass.lines() {
        let mut f: Vec<String> = l.split(',').map(String::from).collect();
        if l.starts_with("Style: Cap,") && f.len() > 17 {
            let size: f64 = f[2].parse().unwrap_or(84.0);
            // `reveal` writes BorderStyle 1: it has no box.
            let had_box = f[15] == "4";
            let boxed = had_box && box_ != Some(0.0);
            let pad = (size / 6.0).floor();
            // No box and no outline asked: the outline of `reveal`, a tenth of the size, so the text is not bare.
            let line = outline
                .map(|o| (o * short as f64 / 1080.0).round())
                .or((!boxed).then_some((size / 10.0).floor()));
            if let Some(b) = box_.filter(|_| boxed) {
                let alpha = ((1.0 - b) * 255.0).round() as u8;
                // With no outline asked the soft edge inside the box keeps the box's own colour, as before.
                f[5] = format!("&H{alpha:02X}000000");
                f[6] = f[5].clone();
            }
            if let Some(o) = line {
                f[5] = "&H00000000".into();
                f[16] = format!("{o}");
                f[17] = if boxed {
                    format!("{}", (pad - o).max(0.0))
                } else {
                    "0".into()
                };
            }
            f[15] = if boxed { "4" } else { "1" }.into();
        }
        out.push_str(&f.join(","));
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const CAP: &str = "Style: Cap,Noto Sans,84,&H0000E5FF,&H00FFFFFF,&H59000000,&H59000000,1,0,0,0,100,100,0,0,4,14,0,2,60,60,172,-1\nDialogue: 0,0:00:00.00,0:00:01.00,Cap,,0,0,0,,{\\k50}Hi, there\n";

    fn style(outline: Option<f64>, box_: Option<f64>) -> String {
        let s = apply(CAP, outline, box_, 1080);
        // Only the style line changes: a comma in the spoken text stays.
        assert!(s.ends_with("{\\k50}Hi, there\n"));
        s.lines().next().unwrap().to_string()
    }

    #[test]
    fn the_style_line_takes_the_outline_and_the_box() {
        // Neither field: the same text, byte for byte.
        assert_eq!(apply(CAP, None, None, 1080), CAP);
        // A lighter box: only the two alphas change (0.4 is 60 percent clear, 0x99).
        assert!(
            style(None, Some(0.4)).contains(",&H99000000,&H99000000,1,0,0,0,100,100,0,0,4,14,0,2,")
        );
        // An outline inside the box: opaque black, and Shadow keeps the padding at 14.
        assert!(
            style(Some(4.0), None).contains(",&H00000000,&H59000000,1,0,0,0,100,100,0,0,4,4,10,2,")
        );
        // No box: an outline style. With no outline asked, a tenth of the size.
        assert!(
            style(None, Some(0.0)).contains(",&H00000000,&H59000000,1,0,0,0,100,100,0,0,1,8,0,2,")
        );
        assert!(style(Some(5.0), Some(0.0)).contains(",1,5,0,2,"));
        assert!(style(Some(0.0), Some(0.0)).contains(",1,0,0,2,"));
        // The outline follows the frame: 6 px on 1080 is 4 px on 720.
        assert!(apply(CAP, Some(6.0), None, 720).contains(",4,4,10,2,"));
    }

    #[test]
    fn values_out_of_range_and_a_box_on_reveal_are_refused() {
        assert!(problem(None, None, None, Some("reveal")).is_none());
        assert!(problem(Some(3.0), Some(0.0), None, Some("reveal")).is_none());
        assert!(problem(Some(13.0), None, None, None)
            .unwrap()
            .contains("caption_outline"));
        assert!(problem(Some(-1.0), None, None, None).is_some());
        assert!(problem(None, Some(1.5), None, None)
            .unwrap()
            .contains("caption_box"));
        assert!(problem(None, Some(0.5), None, Some("reveal"))
            .unwrap()
            .contains("reveal"));
    }

    #[test]
    fn the_text_colour_takes_the_place_of_white_in_the_captions_only() {
        let ass = "Style: Cap,Noto Sans,84,&H0000E5FF,&H00FFFFFF,&H59000000,&H59000000,1,0,0,0,100,100,0,0,4,14,0,2,60,60,172,-1\n\
Style: Hook,Noto Sans,84,&H00FFFFFF,&H00FFFFFF,&H59000000,&H59000000,1,0,0,0,100,100,0,0,4,14,0,5,80,80,0,-1\n\
Dialogue: 0,0:00:00.00,0:00:01.00,Cap,,0,0,0,,{\\alpha&HFF&\\1c&H0000E5FF&\\t(0,60,\\alpha&H00&)\\t(500,580,\\1c&HFFFFFF&)}Hi\n\
Dialogue: 0,0:00:00.00,0:00:01.00,Hook,,0,0,0,,{\\1c&HFFFFFF&}Hook\n";
        // None: the same text.
        assert_eq!(text_colour(ass, None), ass);
        let s = text_colour(ass, Some("#FFD400"));
        // The unsaid words (karaoke, pop) and the turn back after a said word (reveal, emphasis).
        assert!(
            s.contains("Style: Cap,Noto Sans,84,&H0000E5FF,&H0000D4FF,"),
            "{s}"
        );
        assert!(s.contains("\\1c&H00D4FF&)}Hi"), "{s}");
        // The hook keeps its white.
        assert!(
            s.contains("Style: Hook,Noto Sans,84,&H00FFFFFF,&H00FFFFFF,"),
            "{s}"
        );
        assert!(s.contains("{\\1c&HFFFFFF&}Hook"), "{s}");
        // A colour that is the default accent is kept as the text colour.
        assert!(text_colour(ass, Some("#FFE500"))
            .contains("Style: Cap,Noto Sans,84,&H0000E5FF,&H0000E5FF,"));
    }

    #[test]
    fn a_text_colour_must_be_a_colour_that_reads_on_black() {
        assert_eq!(problem(None, None, Some("#FFD400"), None), None);
        assert!(problem(None, None, Some("yellow"), None)
            .unwrap()
            .contains("#RRGGBB"));
        assert!(problem(None, None, Some("#202020"), None)
            .unwrap()
            .contains("too dark"));
        // Yellow words with the default yellow highlight: the highlight is lost; with a white accent it is not.
        assert!(highlight_lost(Some("#FFD400"), None));
        assert!(!highlight_lost(Some("#FFD400"), Some("#FFFFFF")));
        assert!(!highlight_lost(None, None));
    }
}
