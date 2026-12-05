//! Pieces every FFmpeg template shares: embedded fonts, the fontconfig file and
//! the animated gradient background (PLAN-R1 §5).

use crate::filterpath::fontconfig;
use std::path::{Path, PathBuf};

/// Fonts embedded in the binary: (file name, family, bytes).
pub const FONTS: [(&str, &str, &[u8]); 2] = [
    (
        "NotoSans-Bold.ttf",
        "Noto Sans",
        include_bytes!("../../../assets/fonts/NotoSans-Bold.ttf"),
    ),
    (
        "NotoSansArabic-Bold.ttf",
        "Noto Sans Arabic",
        include_bytes!("../../../assets/fonts/NotoSansArabic-Bold.ttf"),
    ),
];

/// The math font of the formula card (Noto Sans Math, OFL); written next to the others so libass finds it.
pub const MATH_FONT: &[u8] = include_bytes!("../../../assets/fonts/NotoSansMath-Regular.ttf");

/// The code card's font (Noto Sans Mono, OFL).
pub const MONO_FONT: &[u8] = include_bytes!("../../../assets/fonts/NotoSansMono-Regular.ttf");

/// Symbols Noto Sans lacks (arrows, "≤", "≈", "√"), cut from Noto Sans Math with Noto Sans's metrics
/// (`scripts/make_symbols_font.py`). Without it libass fell back to Noto Sans Math and drew them at a quarter size.
pub const SYMBOLS_FONT: &[u8] = include_bytes!("../../../assets/fonts/RawivoxSymbols-Regular.ttf");

/// Caption fonts for the scripts the embedded fonts lack: (language, pin in `toolchain.lock`, family). They are
/// downloaded on the first video that needs one, or by `scriptvox setup fonts` (docs/specs/languages-cjk.md,
/// docs/specs/languages-more.md); never in the binary or in git (the Chinese one is 8.5 MB). Marathi and Nepali share
/// the Devanagari font of Hindi.
pub const SCRIPT_FONTS: &[(&str, &str, &str)] = &[
    ("zh", "font-sc", "Noto Sans SC"),
    ("ja", "font-jp", "Noto Sans JP"),
    ("ko", "font-kr", "Noto Sans KR"),
    ("hi", "font-deva", "Noto Sans Devanagari"),
    ("mr", "font-deva", "Noto Sans Devanagari"),
    ("ne", "font-deva", "Noto Sans Devanagari"),
    // Rows of one pin stay together (`setup fonts` drops a repeat next to it). Maithili, Magahi, Awadhi, Assamese and Tigrinya: the
    // MMS voices (docs/specs/voice-mms.md).
    ("mai", "font-deva", "Noto Sans Devanagari"),
    ("mag", "font-deva", "Noto Sans Devanagari"),
    ("awa", "font-deva", "Noto Sans Devanagari"),
    ("bn", "font-beng", "Noto Sans Bengali"),
    ("as", "font-beng", "Noto Sans Bengali"),
    ("gu", "font-gujr", "Noto Sans Gujarati"),
    ("ta", "font-taml", "Noto Sans Tamil"),
    ("te", "font-telu", "Noto Sans Telugu"),
    ("kn", "font-knda", "Noto Sans Kannada"),
    ("ml", "font-mlym", "Noto Sans Malayalam"),
    ("si", "font-sinh", "Noto Sans Sinhala"),
    ("he", "font-hebr", "Noto Sans Hebrew"),
    ("am", "font-ethi", "Noto Sans Ethiopic"),
    ("ti", "font-ethi", "Noto Sans Ethiopic"),
    ("ka", "font-geor", "Noto Sans Georgian"),
];

/// The script font a character needs (its pin), when the embedded fonts lack it. Han goes with the language: Chinese,
/// Japanese and Korean draw some of it in other shapes.
pub fn script_pin(c: char, lang: &str) -> Option<&'static str> {
    let own = SCRIPT_FONTS
        .iter()
        .find(|f| f.0 == lang && matches!(lang, "zh" | "ja" | "ko"))
        .map(|f| f.1);
    match c {
        // Bengali writes the danda of the Devanagari block, and its font has it.
        '\u{0964}' | '\u{0965}' if lang == "bn" => Some("font-beng"),
        '\u{3040}'..='\u{30FF}' | '\u{31F0}'..='\u{31FF}' | '\u{FF66}'..='\u{FF9F}' => {
            Some("font-jp")
        }
        '\u{AC00}'..='\u{D7AF}' | '\u{1100}'..='\u{11FF}' | '\u{3130}'..='\u{318F}' => {
            Some("font-kr")
        }
        '\u{0900}'..='\u{097F}' | '\u{A8E0}'..='\u{A8FF}' => Some("font-deva"),
        '\u{0980}'..='\u{09FF}' => Some("font-beng"),
        '\u{0A80}'..='\u{0AFF}' => Some("font-gujr"),
        '\u{0B80}'..='\u{0BFF}' => Some("font-taml"),
        '\u{0C00}'..='\u{0C7F}' => Some("font-telu"),
        '\u{0C80}'..='\u{0CFF}' => Some("font-knda"),
        '\u{0D00}'..='\u{0D7F}' => Some("font-mlym"),
        '\u{0D80}'..='\u{0DFF}' => Some("font-sinh"),
        '\u{0591}'..='\u{05FF}' | '\u{FB1D}'..='\u{FB4F}' => Some("font-hebr"),
        '\u{1200}'..='\u{139F}' | '\u{2D80}'..='\u{2DDF}' | '\u{AB00}'..='\u{AB2F}' => {
            Some("font-ethi")
        }
        '\u{10A0}'..='\u{10FF}' | '\u{1C90}'..='\u{1CBF}' | '\u{2D00}'..='\u{2D2F}' => {
            Some("font-geor")
        }
        c if crate::captions::cjk(c)
            || ('\u{3000}'..='\u{303F}').contains(&c)
            || ('\u{FF01}'..='\u{FF65}').contains(&c) =>
        {
            Some(own.unwrap_or("font-sc"))
        }
        _ => None,
    }
}

/// The script fonts a video in `lang` with this text needs: the language's own, and one for each other script in it.
pub fn script_pins(lang: &str, text: &str) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = SCRIPT_FONTS
        .iter()
        .filter(|f| f.0 == lang)
        .map(|f| f.1)
        .collect();
    for c in text.chars() {
        if let Some(p) = script_pin(c, lang).filter(|p| !out.contains(p)) {
            out.push(p);
        }
    }
    out
}

/// The pins of [`script_pins`] that are not installed yet: the plan lists them as downloads.
pub fn script_fonts_missing(lang: &str, text: &str) -> Vec<crate::provision::Pin> {
    script_pins(lang, text)
        .into_iter()
        .filter_map(crate::provision::pin)
        .filter(|p| crate::provision::installed(p).is_none())
        .collect()
}

/// `scriptvox setup fonts`: every caption font of [`SCRIPT_FONTS`] now (about 20 MB), each checked by its sha256,
/// instead of on the first video in the language.
pub fn setup_fonts(dry_run: bool) -> crate::envelope::Envelope {
    use crate::envelope::Envelope;
    use serde_json::json;
    let mut pins: Vec<crate::provision::Pin> = SCRIPT_FONTS
        .iter()
        .filter_map(|f| crate::provision::pin(f.1))
        .collect();
    pins.dedup_by(|a, b| a.name == b.name);
    if dry_run {
        return crate::doctor::setup_dry_run(&pins);
    }
    let mut rows: Vec<serde_json::Value> = vec![];
    for &(lang, pin, family) in SCRIPT_FONTS {
        let Some(p) = pins.iter().find(|p| p.name == pin) else {
            continue;
        };
        if rows.iter().any(|r| r["pin"] == pin) {
            continue;
        }
        match crate::provision::install(p, &|m| eprintln!("scriptvox: {m}")) {
            Ok(files) => rows.push(json!({"lang": lang, "family": family, "pin": pin, "file": files[0], "licence": p.licence})),
            Err(e) => {
                return Envelope::fail(
                    "setup",
                    crate::exit::Exit::ProviderRetryable,
                    format!("the caption font {pin} did not download: {e}"),
                    Some("Check the network and run `scriptvox setup fonts` again; the files already there are kept.".into()),
                )
            }
        }
    }
    Envelope::ok("setup").with("fonts", json!(rows))
}

/// The bytes of an installed script font, read once per process. None: not installed.
fn script_font(pin: &str) -> Option<&'static [u8]> {
    use std::collections::HashMap;
    use std::sync::Mutex;
    static LOADED: std::sync::OnceLock<Mutex<HashMap<String, &'static [u8]>>> =
        std::sync::OnceLock::new();
    let mut m = LOADED.get_or_init(Default::default).lock().ok()?;
    if let Some(b) = m.get(pin) {
        return Some(b);
    }
    let bytes: &'static [u8] = std::fs::read(crate::provision::pin_file(pin)?).ok()?.leak();
    m.insert(pin.to_string(), bytes);
    Some(bytes)
}

/// The installed script fonts: (file name, family, bytes).
fn installed_script_fonts() -> Vec<(String, &'static str, &'static [u8])> {
    SCRIPT_FONTS
        .iter()
        .filter_map(|(_, pin, family)| {
            let name = crate::provision::pin(pin)?.bins.first()?.clone();
            Some((name, *family, script_font(pin)?))
        })
        .collect()
}

/// A brief's own font for this run: (file name, family, bytes). One run is one process.
static BRAND_FONT: std::sync::OnceLock<(String, String, Vec<u8>)> = std::sync::OnceLock::new();

/// Read a brand font file: (family, bytes). The family is the name libass looks for.
pub fn read_font(path: &Path) -> Result<(String, Vec<u8>), String> {
    use read_fonts::{FontRef, TableProvider};
    let bytes = std::fs::read(path).map_err(|e| format!("font {}: {e}", path.display()))?;
    let bad = || {
        format!(
            "font {} is not a TTF or OTF file with a family name",
            path.display()
        )
    };
    let family = {
        let f = FontRef::new(&bytes).map_err(|_| bad())?;
        let names = f.name().map_err(|_| bad())?;
        let data = names.string_data();
        let found = names
            .name_record()
            .iter()
            .filter(|r| r.name_id().to_u16() == 1)
            .find_map(|r| r.string(data).ok().map(|s| s.to_string()));
        found.filter(|n| !n.is_empty()).ok_or_else(bad)?
    };
    // The caption layout needs more tables than the family name: a font it cannot measure stops here, not after TTS.
    if crate::captions::Measurer::new(bytes.clone(), 84.0).is_none() {
        return Err(bad());
    }
    Ok((family, bytes))
}

/// The letters of `text` a font cannot draw. Other marks fall back to the built-in fonts.
pub fn missing_letters(font: &[u8], text: &str) -> Vec<char> {
    use read_fonts::{FontRef, TableProvider};
    let Some(map) = FontRef::new(font).ok().and_then(|f| f.cmap().ok()) else {
        return vec![];
    };
    let mut out: Vec<char> = text
        .chars()
        .filter(|c| c.is_alphabetic() && map.map_codepoint(*c).is_none_or(|g| g.to_u32() == 0))
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// Use this font for captions, cards and hooks in this run.
pub fn set_brand_font(path: &Path) -> Result<(), String> {
    let (family, bytes) = read_font(path)?;
    let name = format!(
        "brand-{}",
        path.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("font.ttf")
    );
    let _ = BRAND_FONT.set((name, family, bytes));
    Ok(())
}

/// The caption font for a language: (family, bytes).
pub fn font_for(lang: &str) -> (&'static str, &'static [u8]) {
    if let Some((_, family, bytes)) = BRAND_FONT.get() {
        return (family, bytes);
    }
    if let Some(f) = SCRIPT_FONTS
        .iter()
        .find(|f| f.0 == lang)
        .and_then(|(_, pin, family)| Some((*family, script_font(pin)?)))
    {
        return f;
    }
    let (_, family, bytes) = if crate::captions::arabic_script_lang(lang) {
        FONTS[1]
    } else {
        FONTS[0]
    };
    (family, bytes)
}

/// The bytes of a family libass can find in this run: the embedded fonts and the brief's own.
pub fn font_bytes(family: &str) -> Option<&'static [u8]> {
    if let Some((_, _, bytes)) = BRAND_FONT.get().filter(|(_, f, _)| f == family) {
        return Some(bytes);
    }
    match family {
        crate::formula::FAMILY => Some(MATH_FONT),
        crate::code_card::FAMILY => Some(MONO_FONT),
        _ => FONTS
            .iter()
            .find(|f| f.1 == family)
            .map(|f| f.2)
            .or_else(|| {
                let pin = SCRIPT_FONTS.iter().find(|f| f.2 == family)?.1;
                script_font(pin)
            }),
    }
}

/// Writes `fonts/` and `fonts.conf` into `work`. Returns the fontconfig path.
pub fn write_fonts(work: &Path) -> std::io::Result<PathBuf> {
    let fonts = work.join("fonts");
    std::fs::create_dir_all(&fonts)?;
    for (name, _, bytes) in FONTS {
        std::fs::write(fonts.join(name), bytes)?;
    }
    if let Some((name, _, bytes)) = BRAND_FONT.get() {
        std::fs::write(fonts.join(name), bytes)?;
    }
    // Every installed script font, so a Chinese word in a Japanese line still finds its letters.
    for (name, _, bytes) in installed_script_fonts() {
        std::fs::write(fonts.join(name), bytes)?;
    }
    std::fs::write(fonts.join("NotoSansMath-Regular.ttf"), MATH_FONT)?;
    std::fs::write(fonts.join("NotoSansMono-Regular.ttf"), MONO_FONT)?;
    std::fs::write(fonts.join("RawivoxSymbols-Regular.ttf"), SYMBOLS_FONT)?;
    let fc = work.join("fonts.conf");
    std::fs::write(&fc, fontconfig(&fonts, &work.join("fc-cache")))?;
    Ok(fc)
}

/// The default gradient's colours.
const DUSK: [&str; 3] = ["1d2b64", "6a3093", "f8b500"];

/// This run's gradient colours from a brief `background`. One run is one process.
static BACKGROUND: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();

pub const BACKGROUNDS: &str = "dusk, night, ocean, forest, sand, slate";

/// A brief `background` as gradient colours: a name, or 2 or 3 `#RRGGBB` joined by commas.
pub fn background_colours(spec: &str) -> Result<Vec<String>, String> {
    let named: Option<&[&str]> = match spec {
        "dusk" => Some(&DUSK),
        "night" => Some(&["0b1020", "1b2a4a", "2d1b4e"]),
        "ocean" => Some(&["03263f", "0b5c7a", "0f7f8a"]),
        "forest" => Some(&["0e2a1c", "1d4a33", "3a5a2a"]),
        "sand" => Some(&["5a4632", "8a6a48", "a98a60"]),
        "slate" => Some(&["15181d", "2a3038", "3e4650"]),
        _ => None,
    };
    if let Some(n) = named {
        return Ok(n.iter().map(|c| c.to_string()).collect());
    }
    let parts: Vec<&str> = spec.split(',').map(str::trim).collect();
    let hex = |c: &str| {
        c.strip_prefix('#')
            .filter(|h| h.len() == 6 && h.chars().all(|x| x.is_ascii_hexdigit()))
            .map(str::to_lowercase)
    };
    match parts.iter().map(|c| hex(c)).collect::<Option<Vec<_>>>() {
        Some(v) if (2..=3).contains(&v.len()) => Ok(v),
        _ => Err(format!(
            "background {spec}: use a name ({BACKGROUNDS}) or 2 or 3 colours like #0b1020,#1b2a4a"
        )),
    }
}

/// Use these colours for the gradient in this run.
pub fn set_background(spec: &str) -> Result<(), String> {
    let _ = BACKGROUND.set(background_colours(spec)?);
    Ok(())
}

/// Animated gradient as a lavfi source (fixed seed, so renders repeat exactly).
pub fn gradient(w: u32, h: u32, fps: u32, secs: f64) -> String {
    let dusk = DUSK.map(String::from).to_vec();
    let c = BACKGROUND.get().unwrap_or(&dusk);
    let colours: String = c
        .iter()
        .enumerate()
        .map(|(i, x)| format!(":c{i}=0x{x}"))
        .collect();
    // Brief `size` over 1080: the source gives YUV, not RGBA. FFmpeg holds some frames of every scene's source at
    // once, and at 3840x2160 an RGBA frame is 33 MB against 25 (measured, docs/specs/output-size.md).
    let yuv = if crate::size::large((w, h)) {
        ",format=yuv444p"
    } else {
        ""
    };
    format!("gradients=s={w}x{h}:r={fps}:d={secs}{colours}:nb_colors={}:x0=0:y0=0:x1={w}:y1={h}:seed=7:speed=0.012{yuv}", c.len())
}

#[cfg(test)]
mod brand_font_tests {
    use super::*;

    #[test]
    fn backgrounds_take_names_and_colours() {
        assert_eq!(background_colours("night").unwrap().len(), 3);
        assert_eq!(
            background_colours("#0B1020, #1b2a4a").unwrap(),
            vec!["0b1020", "1b2a4a"]
        );
        assert!(background_colours("#fff").is_err());
        assert!(background_colours("pink").unwrap_err().contains("slate"));
    }

    #[test]
    fn a_font_file_gives_its_family_and_names_the_letters_it_lacks() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("f.ttf");
        std::fs::write(&p, FONTS[0].2).unwrap();
        let (family, bytes) = read_font(&p).unwrap();
        assert_eq!(family, FONTS[0].1);
        assert_eq!(missing_letters(&bytes, "Hello 12 !"), Vec::<char>::new());
        assert_eq!(missing_letters(&bytes, "aب"), vec!['ب']);
        std::fs::write(&p, b"not a font").unwrap();
        assert!(read_font(&p).unwrap_err().contains("not a TTF"));
    }
}
