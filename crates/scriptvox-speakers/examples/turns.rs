//! `cargo run -p scriptvox-speakers --example turns -- <pytorch_model.bin> dialog.wav "0-3.2,3.6-6.8,..."`: the
//! speaker of each stretch. The WAV is 16 kHz mono 16-bit.
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let net =
        scriptvox_speakers::VoicePrint::load(std::path::Path::new(&args[0])).expect("weights");
    let b = std::fs::read(&args[1]).expect("read wav");
    let at = b.windows(4).position(|w| w == b"data").expect("data chunk") + 8;
    let pcm: Vec<f32> = b[at..]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| i16::from_le_bytes(*c) as f32 / 32768.0)
        .collect();
    let spans: Vec<(f64, f64)> = args[2]
        .split(',')
        .map(|s| {
            let (a, b) = s.split_once('-').expect("from-to");
            (a.parse().expect("from"), b.parse().expect("to"))
        })
        .collect();
    let rate = f64::from(scriptvox_speakers::RATE);
    let prints: Vec<Option<Vec<f32>>> = spans
        .iter()
        .map(|&(a, b)| {
            (b - a >= scriptvox_speakers::MIN_PRINT_S).then(|| {
                let (i, j) = ((a * rate) as usize, ((b * rate) as usize).min(pcm.len()));
                net.embed(&pcm[i..j]).expect("embed")
            })
        })
        .collect();
    let who = scriptvox_speakers::speakers(&spans, &prints, scriptvox_speakers::SAME_SPEAKER);
    println!("{who:?}");
}
