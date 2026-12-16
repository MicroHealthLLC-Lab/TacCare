//! Snowflake arctic-embed-xs (Apache 2.0): a six-layer BERT, run in plain Rust. Weights are
//! eight-bit, read straight from the app's own file, so it needs no loading and no memory.
use std::collections::HashMap;
use std::sync::OnceLock;
use unicode_normalization::UnicodeNormalization;

pub const D: usize = 384;
const HEADS: usize = 12;
const LAYERS: usize = 6;
const FF: usize = 1536;
/// The model was trained with this in front of a question, and nothing in front of a passage.
const QUERY: &str = "Represent this sentence for searching relevant passages: ";

static WEIGHTS: &[u8] = include_bytes!("../data/embed.bin");
static VOCAB: &str = include_str!("../data/vocab.txt");

/// A matrix of signed bytes with one scale for each row.
#[derive(Clone, Copy)]
struct Mat {
    rows: usize,
    cols: usize,
    scale: &'static [u8],
    data: &'static [u8],
}
impl Mat {
    fn row(&self, r: usize, out: &mut [f32]) {
        let s = f32::from_le_bytes(self.scale[r * 4..r * 4 + 4].try_into().unwrap());
        for (o, b) in out.iter_mut().zip(&self.data[r * self.cols..(r + 1) * self.cols]) {
            *o = *b as i8 as f32 * s;
        }
    }
}

struct Layer {
    q: (Mat, Vec<f32>),
    k: (Mat, Vec<f32>),
    v: (Mat, Vec<f32>),
    o: (Mat, Vec<f32>),
    n1: (Vec<f32>, Vec<f32>),
    up: (Mat, Vec<f32>),
    down: (Mat, Vec<f32>),
    n2: (Vec<f32>, Vec<f32>),
}
struct Net {
    words: Mat,
    places: Mat,
    kind: Vec<f32>,
    norm: (Vec<f32>, Vec<f32>),
    layers: Vec<Layer>,
    vocab: HashMap<&'static str, usize>,
}

struct Cut(&'static [u8]);
impl Cut {
    fn take(&mut self, n: usize) -> &'static [u8] {
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        a
    }
    fn mat(&mut self, rows: usize, cols: usize) -> Mat {
        Mat { rows, cols, scale: self.take(rows * 4), data: self.take(rows * cols) }
    }
    fn vec(&mut self, n: usize) -> Vec<f32> {
        self.take(n * 4).chunks_exact(4).map(|b| f32::from_le_bytes(b.try_into().unwrap())).collect()
    }
}

/// The order of the weights in the file. `examples/pack.rs` writes the same order.
pub fn layout() -> Vec<(String, usize, usize)> {
    let mut v = vec![("embeddings.word_embeddings.weight".into(), 30522, D), ("embeddings.position_embeddings.weight".into(), 512, D), ("embeddings.token_type_embeddings.weight".into(), 0, D), ("embeddings.LayerNorm.weight".into(), 0, D), ("embeddings.LayerNorm.bias".into(), 0, D)];
    for l in 0..LAYERS {
        for (n, r, c) in [("attention.self.query", D, D), ("attention.self.key", D, D), ("attention.self.value", D, D), ("attention.output.dense", D, D), ("attention.output.LayerNorm", 0, D), ("intermediate.dense", FF, D), ("output.dense", D, FF), ("output.LayerNorm", 0, D)] {
            v.push((format!("encoder.layer.{l}.{n}.weight"), r, c));
            v.push((format!("encoder.layer.{l}.{n}.bias"), 0, if r == 0 { c } else { r }));
        }
    }
    v
}

fn net() -> &'static Net {
    static NET: OnceLock<Net> = OnceLock::new();
    NET.get_or_init(|| {
        let mut c = Cut(WEIGHTS);
        let words = c.mat(30522, D);
        let places = c.mat(512, D);
        // Two kinds in the file; a lone sentence is always the first.
        let kind = c.vec(2 * D)[..D].to_vec();
        let norm = (c.vec(D), c.vec(D));
        let layers = (0..LAYERS).map(|_| Layer { q: (c.mat(D, D), c.vec(D)), k: (c.mat(D, D), c.vec(D)), v: (c.mat(D, D), c.vec(D)), o: (c.mat(D, D), c.vec(D)), n1: (c.vec(D), c.vec(D)), up: (c.mat(FF, D), c.vec(FF)), down: (c.mat(D, FF), c.vec(D)), n2: (c.vec(D), c.vec(D)) }).collect();
        assert!(c.0.is_empty(), "weights do not match the layout");
        Net { words, places, kind, norm, layers, vocab: VOCAB.lines().enumerate().map(|(i, w)| (w, i)).collect() }
    })
}

/// WordPiece, lower case, accents removed.
fn tokens(text: &str) -> Vec<usize> {
    let n = net();
    let mut words: Vec<String> = vec![String::new()];
    for c in text.nfd().filter(|c| !('\u{300}'..='\u{36f}').contains(c)).flat_map(char::to_lowercase) {
        if c.is_whitespace() || c.is_control() {
            words.push(String::new());
        } else if c.is_alphanumeric() {
            words.last_mut().unwrap().push(c);
        } else {
            words.extend([c.to_string(), String::new()]);
        }
    }
    let mut out = vec![n.vocab["[CLS]"]];
    for w in words.iter().filter(|w| !w.is_empty()) {
        let ch: Vec<char> = w.chars().collect();
        let (mut i, start) = (0, out.len());
        while i < ch.len() {
            let hit = (i + 1..=ch.len()).rev().find_map(|j| {
                let p: String = ch[i..j].iter().collect();
                n.vocab.get(if i > 0 { format!("##{p}") } else { p }.as_str()).map(|id| (*id, j))
            });
            match hit {
                Some((id, j)) => {
                    out.push(id);
                    i = j;
                }
                None => {
                    out.truncate(start);
                    out.push(n.vocab["[UNK]"]);
                    break;
                }
            }
        }
    }
    out.truncate(255);
    out.push(n.vocab["[SEP]"]);
    out
}

fn dot(a: &[f32], b: &[f32]) -> f32 {
    let mut s = [0f32; 8];
    let (a, b) = (a.chunks_exact(8), b.chunks_exact(8));
    for (x, y) in a.zip(b) {
        for i in 0..8 {
            s[i] += x[i] * y[i];
        }
    }
    s.iter().sum()
}
/// Every width here is a multiple of eight.
fn linear(m: &(Mat, Vec<f32>), x: &[f32]) -> Vec<f32> {
    let (w, bias) = m;
    let n = x.len() / w.cols;
    let mut out = vec![0f32; n * w.rows];
    let mut row = vec![0f32; w.cols];
    for r in 0..w.rows {
        w.row(r, &mut row);
        for t in 0..n {
            out[t * w.rows + r] = dot(&row, &x[t * w.cols..(t + 1) * w.cols]) + bias[r];
        }
    }
    out
}
fn norm(n: &(Vec<f32>, Vec<f32>), x: &mut [f32]) {
    for v in x.chunks_exact_mut(D) {
        let mean = v.iter().sum::<f32>() / D as f32;
        let sd = (v.iter().map(|a| (a - mean).powi(2)).sum::<f32>() / D as f32 + 1e-12).sqrt();
        for i in 0..D {
            v[i] = (v[i] - mean) / sd * n.0[i] + n.1[i];
        }
    }
}
/// The exact GELU, with an error function good to seven digits.
fn gelu(x: f32) -> f32 {
    let z = (x / std::f32::consts::SQRT_2) as f64;
    let t = 1.0 / (1.0 + 0.3275911 * z.abs());
    let e = 1.0 - (((((1.061405429 * t - 1.453152027) * t) + 1.421413741) * t - 0.284496736) * t + 0.254829592) * t * (-z * z).exp();
    (x as f64 * 0.5 * (1.0 + if z < 0.0 { -e } else { e })) as f32
}

fn run(text: &str) -> [f32; D] {
    let n = net();
    let ids = tokens(text);
    let len = ids.len();
    let (mut x, mut row) = (vec![0f32; len * D], [0f32; D]);
    for (t, id) in ids.iter().enumerate() {
        n.words.row(*id, &mut row);
        x[t * D..(t + 1) * D].copy_from_slice(&row);
        n.places.row(t, &mut row);
        for i in 0..D {
            x[t * D + i] += row[i] + n.kind[i];
        }
    }
    norm(&n.norm, &mut x);
    let hd = D / HEADS;
    for l in &n.layers {
        let (q, k, v) = (linear(&l.q, &x), linear(&l.k, &x), linear(&l.v, &x));
        let mut mix = vec![0f32; len * D];
        for h in 0..HEADS {
            for a in 0..len {
                let qa = &q[a * D + h * hd..a * D + (h + 1) * hd];
                let mut w: Vec<f32> = (0..len).map(|b| dot(qa, &k[b * D + h * hd..b * D + (h + 1) * hd]) / (hd as f32).sqrt()).collect();
                let top = w.iter().copied().fold(f32::MIN, f32::max);
                w.iter_mut().for_each(|s| *s = (*s - top).exp());
                let sum: f32 = w.iter().sum();
                let out = &mut mix[a * D + h * hd..a * D + (h + 1) * hd];
                for (b, s) in w.iter().enumerate() {
                    for (o, y) in out.iter_mut().zip(&v[b * D + h * hd..b * D + (h + 1) * hd]) {
                        *o += s / sum * y;
                    }
                }
            }
        }
        let o = linear(&l.o, &mix);
        x.iter_mut().zip(&o).for_each(|(a, b)| *a += b);
        norm(&l.n1, &mut x);
        let mut up = linear(&l.up, &x);
        up.iter_mut().for_each(|a| *a = gelu(*a));
        let d = linear(&l.down, &up);
        x.iter_mut().zip(&d).for_each(|(a, b)| *a += b);
        norm(&l.n2, &mut x);
    }
    let mut out = [0f32; D];
    out.copy_from_slice(&x[..D]);
    let len = out.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-9);
    out.iter_mut().for_each(|v| *v /= len);
    out
}

pub fn question(text: &str) -> [f32; D] {
    run(&format!("{QUERY}{text}"))
}
pub fn passage(text: &str) -> [f32; D] {
    run(text)
}
