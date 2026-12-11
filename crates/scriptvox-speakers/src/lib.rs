//! Who speaks when, on the CPU (licence backlog row 7, G020). Step 1: a voice print of a stretch of speech.
//!
//! The voice print is the WeSpeaker ResNet34 network (the `pyannote/wespeaker-voxceleb-resnet34-LM` weights,
//! CC-BY-4.0), run on candle. Its input is a Kaldi-style log mel filterbank. Written from the published architecture
//! (wespeaker `models/resnet.py`, Apache-2.0) and the Kaldi fbank definition, after reading how BaoCut runs it
//! (`docs/provenance/speakers.md`); no line of either was copied.

use candle_core::{D, DType, Device, Module, Tensor};
use candle_nn::{BatchNorm, Conv2d, Conv2dConfig, Linear, ModuleT, VarBuilder};
use std::path::Path;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Candle(#[from] candle_core::Error),
    #[error("{0}")]
    Input(String),
}

pub type Result<T> = std::result::Result<T, Error>;

/// 16 kHz mono, what the network was trained on.
pub const RATE: u32 = 16_000;
const FRAME: usize = 400; // 25 ms
const SHIFT: usize = 160; // 10 ms
const FFT: usize = 512; // the frame rounded up to a power of two
const MELS: usize = 80;

/// Log mel filterbank, as Kaldi computes it for this network: samples scaled to 16-bit range, frames of 25 ms every
/// 10 ms that fit whole (no padding), the mean of each frame taken out, pre-emphasis 0.97, a Hamming window, the power
/// spectrum, 80 triangular mel filters from 20 Hz to 8 kHz, the log. Then the mean of each mel band over the whole
/// clip is taken out, as the network expects. Rows are frames.
pub fn fbank(samples: &[f32]) -> Vec<[f32; MELS]> {
    if samples.len() < FRAME {
        return Vec::new();
    }
    let frames = 1 + (samples.len() - FRAME) / SHIFT;
    let window: Vec<f32> = (0..FRAME)
        .map(|i| 0.54 - 0.46 * (2.0 * std::f32::consts::PI * i as f32 / (FRAME - 1) as f32).cos())
        .collect();
    let filters = mel_filters();
    let mut out = Vec::with_capacity(frames);
    let (mut re, mut im) = (vec![0f32; FFT], vec![0f32; FFT]);
    for f in 0..frames {
        let x: Vec<f32> = samples[f * SHIFT..f * SHIFT + FRAME]
            .iter()
            .map(|s| s * 32768.0)
            .collect();
        let mean = x.iter().sum::<f32>() / FRAME as f32;
        re.iter_mut().for_each(|v| *v = 0.0);
        im.iter_mut().for_each(|v| *v = 0.0);
        for i in 0..FRAME {
            let prev = if i == 0 { x[0] - mean } else { x[i - 1] - mean };
            re[i] = ((x[i] - mean) - 0.97 * prev) * window[i];
        }
        fft(&mut re, &mut im);
        let power: Vec<f32> = (0..=FFT / 2)
            .map(|k| re[k] * re[k] + im[k] * im[k])
            .collect();
        let mut row = [0f32; MELS];
        for (m, (lo, weights)) in filters.iter().enumerate() {
            let e: f32 = weights
                .iter()
                .enumerate()
                .map(|(j, w)| w * power[lo + j])
                .sum();
            row[m] = e.max(f32::EPSILON).ln();
        }
        out.push(row);
    }
    for m in 0..MELS {
        let mean = out.iter().map(|r| r[m]).sum::<f32>() / out.len() as f32;
        out.iter_mut().for_each(|r| r[m] -= mean);
    }
    out
}

/// Each filter as (first FFT bin, weights from there): triangles on the mel scale 1127 ln(1 + f / 700).
fn mel_filters() -> Vec<(usize, Vec<f32>)> {
    let mel = |hz: f32| 1127.0 * (1.0 + hz / 700.0).ln();
    let (lo, hi) = (mel(20.0), mel(RATE as f32 / 2.0));
    let step = (hi - lo) / (MELS + 1) as f32;
    let bin_hz = RATE as f32 / FFT as f32;
    (0..MELS)
        .map(|m| {
            let (left, centre, right) = (
                lo + m as f32 * step,
                lo + (m + 1) as f32 * step,
                lo + (m + 2) as f32 * step,
            );
            let w: Vec<(usize, f32)> = (0..FFT / 2)
                .filter_map(|k| {
                    let z = mel(k as f32 * bin_hz);
                    let v = if z > left && z <= centre {
                        (z - left) / (centre - left)
                    } else if z > centre && z < right {
                        (right - z) / (right - centre)
                    } else {
                        0.0
                    };
                    (v > 0.0).then_some((k, v))
                })
                .collect();
            let first = w.first().map_or(0, |x| x.0);
            let last = w.last().map_or(0, |x| x.0);
            let mut dense = vec![0f32; last + 1 - first];
            w.iter().for_each(|(k, v)| dense[k - first] = *v);
            (first, dense)
        })
        .collect()
}

/// In-place radix-2 FFT of a power-of-two length.
// ponytail: a plain iterative FFT, 512 points per frame; a crate when frames are long or many.
fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let ang = -2.0 * std::f32::consts::PI / len as f32;
        for start in (0..n).step_by(len) {
            for k in 0..len / 2 {
                let (s, c) = (ang * k as f32).sin_cos();
                let (a, b) = (start + k, start + k + len / 2);
                let (tr, ti) = (re[b] * c - im[b] * s, re[b] * s + im[b] * c);
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
            }
        }
        len <<= 1;
    }
}

struct Block {
    conv1: Conv2d,
    bn1: BatchNorm,
    conv2: Conv2d,
    bn2: BatchNorm,
    short: Option<(Conv2d, BatchNorm)>,
}

impl Block {
    fn new(vb: VarBuilder, cin: usize, cout: usize, stride: usize) -> Result<Self> {
        let c3 = |s| Conv2dConfig {
            padding: 1,
            stride: s,
            ..Default::default()
        };
        let short = if stride != 1 || cin != cout {
            let c1 = Conv2dConfig {
                stride,
                ..Default::default()
            };
            Some((
                candle_nn::conv2d_no_bias(cin, cout, 1, c1, vb.pp("shortcut.0"))?,
                candle_nn::batch_norm(cout, 1e-5, vb.pp("shortcut.1"))?,
            ))
        } else {
            None
        };
        Ok(Block {
            conv1: candle_nn::conv2d_no_bias(cin, cout, 3, c3(stride), vb.pp("conv1"))?,
            bn1: candle_nn::batch_norm(cout, 1e-5, vb.pp("bn1"))?,
            conv2: candle_nn::conv2d_no_bias(cout, cout, 3, c3(1), vb.pp("conv2"))?,
            bn2: candle_nn::batch_norm(cout, 1e-5, vb.pp("bn2"))?,
            short,
        })
    }

    fn forward(&self, x: &Tensor) -> Result<Tensor> {
        let y = self.bn1.forward_t(&self.conv1.forward(x)?, false)?.relu()?;
        let y = self.bn2.forward_t(&self.conv2.forward(&y)?, false)?;
        let s = match &self.short {
            Some((c, b)) => b.forward_t(&c.forward(x)?, false)?,
            None => x.clone(),
        };
        Ok((y + s)?.relu()?)
    }
}

/// The voice print network.
pub struct VoicePrint {
    conv1: Conv2d,
    bn1: BatchNorm,
    layers: Vec<Block>,
    seg_1: Linear,
}

impl VoicePrint {
    /// From the published `pytorch_model.bin`. candle reads its pickle without running any code from it.
    pub fn load(weights: &Path) -> Result<Self> {
        let tensors: std::collections::HashMap<String, Tensor> =
            // A Lightning checkpoint: the weights sit under `state_dict`.
            candle_core::pickle::read_all_with_key(weights, Some("state_dict"))?
                .into_iter()
                .collect();
        let vb = VarBuilder::from_tensors(tensors, DType::F32, &Device::Cpu).pp("resnet");
        let m = 32;
        let mut layers = Vec::new();
        let mut cin = m;
        for (i, (n, mult, stride)) in [(3, 1, 1), (4, 2, 2), (6, 4, 2), (3, 8, 2)]
            .into_iter()
            .enumerate()
        {
            for b in 0..n {
                let cout = m * mult;
                layers.push(Block::new(
                    vb.pp(format!("layer{}.{b}", i + 1)),
                    cin,
                    cout,
                    if b == 0 { stride } else { 1 },
                )?);
                cin = cout;
            }
        }
        Ok(VoicePrint {
            conv1: candle_nn::conv2d_no_bias(
                1,
                m,
                3,
                Conv2dConfig {
                    padding: 1,
                    ..Default::default()
                },
                vb.pp("conv1"),
            )?,
            bn1: candle_nn::batch_norm(m, 1e-5, vb.pp("bn1"))?,
            layers,
            seg_1: candle_nn::linear(MELS / 8 * m * 8 * 2, 256, vb.pp("seg_1"))?,
        })
    }

    /// A 256-number voice print of 16 kHz mono samples (at least a second of speech is wise).
    pub fn embed(&self, samples: &[f32]) -> Result<Vec<f32>> {
        let fb = fbank(samples);
        if fb.len() < 8 {
            return Err(Error::Input("under 0.1 s of sound".into()));
        }
        let t = fb.len();
        let flat: Vec<f32> = fb.into_iter().flatten().collect();
        // (frames, mels) to (1, 1, mels, frames)
        let x = Tensor::from_vec(flat, (t, MELS), &Device::Cpu)?
            .t()?
            .reshape((1, 1, MELS, t))?;
        let mut y = self
            .bn1
            .forward_t(&self.conv1.forward(&x)?, false)?
            .relu()?;
        for b in &self.layers {
            y = b.forward(&y)?;
        }
        // (1, 256, 10, T/8): mean and standard deviation over time, channels and mel bands flattened in that order.
        let (_, c, f, tt) = y.dims4()?;
        let y = y.reshape((1, c * f, tt))?;
        let mean = y.mean_keepdim(D::Minus1)?;
        let var =
            (y.broadcast_sub(&mean)?.sqr()?.sum_keepdim(D::Minus1)? / ((tt.max(2) - 1) as f64))?;
        let std = (var + 1e-7)?.sqrt()?;
        let stats = Tensor::cat(&[mean.squeeze(D::Minus1)?, std.squeeze(D::Minus1)?], 1)?;
        Ok(self.seg_1.forward(&stats)?.squeeze(0)?.to_vec1::<f32>()?)
    }
}

/// Cosine similarity of two voice prints: near 1 for one voice.
pub fn cosine(a: &[f32], b: &[f32]) -> f32 {
    let dot: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    let n = |v: &[f32]| v.iter().map(|x| x * x).sum::<f32>().sqrt();
    dot / (n(a) * n(b)).max(f32::EPSILON)
}

/// Two stretches whose voice prints are at least this alike are one speaker. Measured 11 Dec on Edge voices: one
/// voice 0.80 to 0.82, two voices 0.12 to 0.24 (`speakers.md`).
// ponytail: one fixed threshold; a per-recording one when real recordings sit near it.
pub const SAME_SPEAKER: f32 = 0.5;

/// A stretch this short gives no reliable print: it takes the speaker of the nearest stretch in time.
pub const MIN_PRINT_S: f64 = 1.0;

/// Speakers of stretches, numbered 0, 1, ... in the order they are first heard. `prints[i]` is `None` for a stretch
/// too short to print. Average-linkage grouping: the two most alike groups join while their mean cosine is at least
/// `threshold`. A stretch with no print takes the speaker of the nearest printed stretch, in time (`spans`, seconds).
pub fn speakers(
    spans: &[(f64, f64)],
    prints: &[Option<Vec<f32>>],
    threshold: f32,
) -> Vec<Option<usize>> {
    let have: Vec<usize> = (0..prints.len()).filter(|&i| prints[i].is_some()).collect();
    let mut groups: Vec<Vec<usize>> = have.iter().map(|&i| vec![i]).collect();
    let sim = |a: &[usize], b: &[usize]| {
        let mut t = 0.0;
        for &i in a {
            for &j in b {
                t += cosine(
                    prints[i].as_deref().unwrap_or(&[]),
                    prints[j].as_deref().unwrap_or(&[]),
                );
            }
        }
        t / (a.len() * b.len()) as f32
    };
    loop {
        let mut best: Option<(f32, usize, usize)> = None;
        for a in 0..groups.len() {
            for b in a + 1..groups.len() {
                let s = sim(&groups[a], &groups[b]);
                if s >= threshold && best.is_none_or(|x| s > x.0) {
                    best = Some((s, a, b));
                }
            }
        }
        let Some((_, a, b)) = best else { break };
        let moved = groups.remove(b);
        groups[a].extend(moved);
    }
    let mut label = vec![None; prints.len()];
    for (g, members) in groups.iter().enumerate() {
        members.iter().for_each(|&i| label[i] = Some(g));
    }
    // Short stretches: the nearest printed stretch in time.
    let mid = |i: usize| (spans[i].0 + spans[i].1) / 2.0;
    for i in 0..prints.len() {
        if label[i].is_none() {
            label[i] = have
                .iter()
                .min_by(|&&a, &&b| (mid(a) - mid(i)).abs().total_cmp(&(mid(b) - mid(i)).abs()))
                .and_then(|&j| label[j]);
        }
    }
    // Numbered by first time heard.
    let mut order: Vec<usize> = Vec::new();
    let mut by_time: Vec<usize> = (0..prints.len()).collect();
    by_time.sort_by(|&a, &b| spans[a].0.total_cmp(&spans[b].0));
    for i in by_time {
        if let Some(g) = label[i].filter(|g| !order.contains(g)) {
            order.push(g);
        }
    }
    label
        .into_iter()
        .map(|g| g.and_then(|g| order.iter().position(|&o| o == g)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fft_finds_a_tone_and_fbank_has_80_bands() {
        let (mut re, mut im) = (vec![0f32; 512], vec![0f32; 512]);
        for (i, v) in re.iter_mut().enumerate() {
            *v = (2.0 * std::f32::consts::PI * 32.0 * i as f32 / 512.0).sin();
        }
        fft(&mut re, &mut im);
        let peak = (0..256)
            .max_by(|&a, &b| (re[a].hypot(im[a])).total_cmp(&re[b].hypot(im[b])))
            .unwrap();
        assert_eq!(peak, 32);
        let one_s: Vec<f32> = (0..16_000).map(|i| (i as f32 * 0.07).sin() * 0.1).collect();
        let fb = fbank(&one_s);
        assert_eq!((fb.len(), fb[0].len()), (98, 80));
    }

    #[test]
    fn prints_group_into_speakers_numbered_by_first_heard() {
        let v = |x: f32, y: f32| Some(vec![x, y, 0.1]);
        // B speaks first, then A, B, a short line, A.
        let spans = [(0.0, 3.0), (3.5, 6.0), (6.5, 9.0), (9.2, 9.6), (10.0, 13.0)];
        let prints = [v(0.0, 1.0), v(1.0, 0.0), v(0.1, 0.95), None, v(0.95, 0.1)];
        assert_eq!(
            speakers(&spans, &prints, SAME_SPEAKER),
            vec![Some(0), Some(1), Some(0), Some(0), Some(1)]
        );
        // One voice throughout is one speaker; nothing printed is no speaker.
        let one = [v(1.0, 0.0), v(0.9, 0.1), v(0.95, 0.05)];
        assert_eq!(speakers(&spans[..3], &one, SAME_SPEAKER), vec![Some(0); 3]);
        assert_eq!(
            speakers(&spans[..2], &[None, None], SAME_SPEAKER),
            vec![None, None]
        );
    }
}
