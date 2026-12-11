//! `cargo run -p scriptvox-speakers --example prints -- <pytorch_model.bin> a.wav b.wav ...`: the cosine of every pair
//! of voice prints. The WAV files are 16 kHz mono 16-bit.
fn wav(p: &str) -> Vec<f32> {
    let b = std::fs::read(p).expect("read wav");
    let at = b.windows(4).position(|w| w == b"data").expect("data chunk") + 8;
    b[at..]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| i16::from_le_bytes(*c) as f32 / 32768.0)
        .collect()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let net =
        scriptvox_speakers::VoicePrint::load(std::path::Path::new(&args[0])).expect("weights");
    let names = &args[1..];
    let prints: Vec<Vec<f32>> = names
        .iter()
        .map(|n| net.embed(&wav(n)).expect("embed"))
        .collect();
    print!("{:>8}", "");
    names
        .iter()
        .for_each(|n| print!("{:>8}", &n[n.len().saturating_sub(6)..]));
    println!();
    for (i, a) in prints.iter().enumerate() {
        print!("{:>8}", &names[i][names[i].len().saturating_sub(6)..]);
        prints
            .iter()
            .for_each(|b| print!("{:>8.3}", scriptvox_speakers::cosine(a, b)));
        println!();
    }
}
