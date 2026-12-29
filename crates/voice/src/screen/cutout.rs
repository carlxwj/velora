// Velora: camera backgrounds (blur, or a picture), as Discord's "Video Background".
//! Tells you from what is behind you in a camera's picture, and blurs or replaces the
//! latter before anything else (preview, encoder) sees it. The network that does is
//! MediaPipe's selfie segmentation as Discord's own app installs it: read from there,
//! never shipped here. Without it the whole picture is blurred: what is behind you is
//! never shown by mistake.

use super::RawFrame;
use rayon::prelude::*;
use std::sync::{Arc, Mutex, PoisonError};

/// A picture for behind you: top-down BGRA rows of `width * 4` bytes.
pub struct Picture {
    pub width: usize,
    pub height: usize,
    pub data: Vec<u8>,
}

/// What others see behind you.
#[derive(Clone)]
pub enum CameraBackground {
    Blur,
    Picture(Arc<Picture>),
}

static BACKGROUND: Mutex<Option<CameraBackground>> = Mutex::new(None);

/// What cameras show behind you from now on, the running one included. `None`: the room.
pub fn set_camera_background(background: Option<CameraBackground>) {
    *BACKGROUND.lock().unwrap_or_else(PoisonError::into_inner) = background;
}

/// Whether the network is on this computer (Discord's own app is installed).
pub fn camera_backgrounds_available() -> bool {
    model_path().is_some()
}

fn model_path() -> Option<std::path::PathBuf> {
    let below = |dir: std::path::PathBuf, prefix: &'static str| {
        let mut found: Vec<_> = std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.file_name().is_some_and(|name| name.to_string_lossy().starts_with(prefix)))
            .collect();
        found.sort_by_key(|path| std::cmp::Reverse(path.metadata().and_then(|m| m.modified()).ok()));
        found
    };
    let discord = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Discord");
    below(discord, "app-")
        .into_iter()
        .flat_map(|app| below(app.join("modules"), "discord_voice-"))
        .map(|module| module.join("discord_voice").join("selfie_segmentation_landscape.tflite"))
        .find(|path| path.is_file())
}

/// The camera worker's: the network and what it said last.
#[derive(Default)]
pub(crate) struct Cutout {
    /// `Some(None)`: it couldn't be read.
    network: Option<Option<Network>>,
    /// How much of each point is you (0 to 1), eased from picture to picture.
    mask: Vec<f32>,
    /// The picture chosen, at the camera's size.
    fitted: Option<(Arc<Picture>, usize, usize, Vec<u8>)>,
}

impl Cutout {
    pub(crate) fn apply(&mut self, frame: &mut RawFrame) {
        let background = BACKGROUND.lock().unwrap_or_else(PoisonError::into_inner).clone();
        let Some(background) = background else {
            *self = Self::default();
            return;
        };
        let (w, h) = (frame.width as usize, frame.height as usize);
        if w < 32 || h < 32 || frame.stride < w * 4 || frame.data.len() < frame.stride * h {
            return;
        }
        let network = self.network.get_or_insert_with(|| {
            let read = model_path().and_then(|path| std::fs::read(path).ok()).and_then(|bytes| Network::read(&bytes));
            if read.is_none() {
                log::warn!("voice camera: no usable segmentation network; the whole picture is blurred");
            }
            read
        });
        let seen = network.as_ref().and_then(|network| {
            let mask = network.run(shrink(frame, network.width, network.height))?;
            Some((mask, network.width, network.height))
        });
        let Some((fresh, mw, mh)) = seen else {
            let everything = vec![0.0; 16 * 9];
            let blurred = blurred(frame, &everything, 16, 9);
            return blend(frame, &everything, 16, 9, &blurred);
        };
        if self.mask.len() == fresh.len() {
            for (old, new) in self.mask.iter_mut().zip(&fresh) {
                *old += (new - *old) * 0.7;
            }
        } else {
            self.mask = fresh;
        }
        // Decided: what is hardly you is behind, what is mostly you is you.
        let mask: Vec<f32> = self
            .mask
            .iter()
            .map(|m| {
                let x = ((m - 0.3) / 0.45).clamp(0.0, 1.0);
                x * x * (3.0 - 2.0 * x)
            })
            .collect();
        match background {
            CameraBackground::Blur => {
                let back = blurred(frame, &mask, mw, mh);
                blend(frame, &mask, mw, mh, &back);
            }
            CameraBackground::Picture(picture) => {
                if !self.fitted.as_ref().is_some_and(|(p, fw, fh, _)| Arc::ptr_eq(p, &picture) && (*fw, *fh) == (w, h)) {
                    let Some(data) = cover(&picture, w, h) else { return };
                    self.fitted = Some((picture, w, h, data));
                }
                if let Some((_, _, _, data)) = &self.fitted {
                    blend(frame, &mask, mw, mh, &Back { width: w, height: h, data });
                }
            }
        }
    }
}

/// What goes behind: BGRA (the fourth byte unused), at any size.
struct Back<D> {
    width: usize,
    height: usize,
    data: D,
}

/// `frame` averaged down to `w`x`h`, as the network takes it: RGB, 0 to 1.
fn shrink(frame: &RawFrame, w: usize, h: usize) -> Vec<f32> {
    let (fw, fh) = (frame.width as usize, frame.height as usize);
    let mut out = vec![0.0f32; w * h * 3];
    out.par_chunks_mut(w * 3).enumerate().for_each(|(y, row)| {
        let (y0, y1) = span(y, h, fh);
        for (x, out) in row.chunks_exact_mut(3).enumerate() {
            let (x0, x1) = span(x, w, fw);
            let mut sum = [0u32; 3];
            for line in y0..y1 {
                for p in frame.data[line * frame.stride + x0 * 4..][..(x1 - x0) * 4].chunks_exact(4) {
                    for (s, v) in sum.iter_mut().zip(p) {
                        *s += u32::from(*v);
                    }
                }
            }
            let scale = 1.0 / (255.0 * ((y1 - y0) * (x1 - x0)) as f32);
            for c in 0..3 {
                out[c] = sum[2 - c] as f32 * scale;
            }
        }
    });
    out
}

/// The pixels of `from` that point `i` of `to` stands for (at least one).
fn span(i: usize, to: usize, from: usize) -> (usize, usize) {
    let start = (i * from / to).min(from - 1);
    (start, ((i + 1) * from / to).clamp(start + 1, from))
}

/// What is behind you, blurred. You are left out of it: no glow around you.
fn blurred(frame: &RawFrame, mask: &[f32], mw: usize, mh: usize) -> Back<Vec<u8>> {
    let (w, h) = (160usize, (160 * frame.height as usize / frame.width as usize).clamp(16, 320));
    let small = shrink(frame, w, h);
    // Colours by how much they count, then that weight.
    let mut a: Vec<[f32; 4]> = (0..w * h)
        .map(|i| {
            let m = mask[(i / w * mh / h) * mw + i % w * mw / w];
            let k = (1.0 - m).max(0.002);
            [small[i * 3 + 2] * k, small[i * 3 + 1] * k, small[i * 3] * k, k]
        })
        .collect();
    let mut b = a.clone();
    // Three box blurs come close to a Gaussian one.
    for _ in 0..3 {
        box_blur(&a, &mut b, w, h, 1, w);
        box_blur(&b, &mut a, h, w, w, 1);
    }
    let data = a.iter().flat_map(|p| [0, 1, 2, 3].map(|c| if c == 3 { 255 } else { (p[c] / p[3] * 255.0).round().clamp(0.0, 255.0) as u8 })).collect();
    Back { width: w, height: h, data }
}

/// `lines` lines of `n` points, `step` apart, the lines `next` apart.
fn box_blur(from: &[[f32; 4]], to: &mut [[f32; 4]], n: usize, lines: usize, step: usize, next: usize) {
    const R: usize = 5;
    for line in 0..lines {
        let at = |i: usize| line * next + i.min(n - 1) * step;
        let mut sum = [0.0f32; 4];
        for i in 0..=2 * R {
            for c in 0..4 {
                sum[c] += from[at(i.saturating_sub(R))][c];
            }
        }
        for i in 0..n {
            to[at(i)] = sum.map(|s| s / (2 * R + 1) as f32);
            for c in 0..4 {
                sum[c] += from[at(i + R + 1)][c] - from[at(i.saturating_sub(R))][c];
            }
        }
    }
}

/// `picture` cut to the shape of `w`x`h` and scaled to it.
fn cover(picture: &Picture, w: usize, h: usize) -> Option<Vec<u8>> {
    let (pw, ph) = (picture.width, picture.height);
    if pw == 0 || ph == 0 || picture.data.len() < pw * ph * 4 {
        return None;
    }
    let scale = (pw as f32 / w as f32).min(ph as f32 / h as f32);
    let (left, top) = ((pw as f32 - w as f32 * scale) / 2.0, (ph as f32 - h as f32 * scale) / 2.0);
    let mut out = vec![0u8; w * h * 4];
    out.par_chunks_mut(w * 4).enumerate().for_each(|(y, row)| {
        let (y0, y1, fy) = between(top + (y as f32 + 0.5) * scale - 0.5, ph);
        for (x, out) in row.chunks_exact_mut(4).enumerate() {
            let (x0, x1, fx) = between(left + (x as f32 + 0.5) * scale - 0.5, pw);
            let at = |x: usize, y: usize, c: usize| f32::from(picture.data[(y * pw + x) * 4 + c]);
            for (c, out) in out.iter_mut().enumerate() {
                let above = at(x0, y0, c) + (at(x1, y0, c) - at(x0, y0, c)) * fx;
                let below = at(x0, y1, c) + (at(x1, y1, c) - at(x0, y1, c)) * fx;
                *out = (above + (below - above) * fy).round() as u8;
            }
        }
    });
    Some(out)
}

/// The two points around `at` among `n`, and how far it is towards the second.
fn between(at: f32, n: usize) -> (usize, usize, f32) {
    let at = at.clamp(0.0, (n - 1) as f32);
    let first = at as usize;
    (first, (first + 1).min(n - 1), at - first as f32)
}

/// `back` over `frame` wherever `mask` says it isn't you.
fn blend<D: AsRef<[u8]> + Sync>(frame: &mut RawFrame, mask: &[f32], mw: usize, mh: usize, back: &Back<D>) {
    let (w, h, stride) = (frame.width as usize, frame.height as usize, frame.stride);
    let along = |n: usize| -> Vec<(usize, usize, f32)> { (0..w).map(|x| between((x as f32 + 0.5) * n as f32 / w as f32 - 0.5, n)).collect() };
    let (mask_x, back_x) = (along(mw), along(back.width));
    let pixels = back.data.as_ref();
    let same = (back.width, back.height) == (w, h);
    frame.data.par_chunks_mut(stride).take(h).enumerate().for_each(|(y, row)| {
        let (m0, m1, mf) = between((y as f32 + 0.5) * mh as f32 / h as f32 - 0.5, mh);
        let line: Vec<f32> = (0..mw).map(|x| mask[m0 * mw + x] + (mask[m1 * mw + x] - mask[m0 * mw + x]) * mf).collect();
        let (b0, b1, bf) = between((y as f32 + 0.5) * back.height as f32 / h as f32 - 0.5, back.height);
        let row_of = |y: usize| &pixels[y * back.width * 4..][..back.width * 4];
        let (above, below) = (row_of(b0), row_of(b1));
        let behind: Vec<f32> = if same { Vec::new() } else { above.iter().zip(below).map(|(a, b)| f32::from(*a) + (f32::from(*b) - f32::from(*a)) * bf).collect() };
        for (x, pixel) in row.chunks_exact_mut(4).take(w).enumerate() {
            let (x0, x1, f) = mask_x[x];
            let you = line[x0] + (line[x1] - line[x0]) * f;
            if you >= 0.996 {
                continue;
            }
            let (x0, x1, f) = back_x[x];
            for c in 0..3 {
                let back = if same { f32::from(above[x * 4 + c]) } else { behind[x0 * 4 + c] + (behind[x1 * 4 + c] - behind[x0 * 4 + c]) * f };
                pixel[c] = (back + (f32::from(pixel[c]) - back) * you + 0.5) as u8;
            }
        }
    });
}

// ---- The network ------------------------------------------------------------------

/// Height, width, channels: one picture at a time.
type Shape = [usize; 3];

/// What a step works out, from values numbered as in the file.
enum Step {
    /// Weights by input channel, then output channel; `kernel` high and wide.
    Conv { input: usize, weights: Vec<f32>, bias: Vec<f32>, kernel: [usize; 2], stride: [usize; 2] },
    Depthwise { input: usize, weights: Vec<f32>, bias: Vec<f32>, kernel: [usize; 2], stride: [usize; 2] },
    /// Each point becomes `kernel` points, side by side.
    Spread { input: usize, weights: Vec<f32>, bias: f32, kernel: [usize; 2] },
    Each { input: usize, of: fn(f32) -> f32 },
    Add(usize, usize),
    Times(usize, usize),
    Mean(usize),
    Resize(usize),
}

struct Network {
    width: usize,
    height: usize,
    input: usize,
    output: usize,
    shapes: Vec<Shape>,
    steps: Vec<(Step, usize)>,
}

impl Network {
    /// The network in a TensorFlow Lite file, if it only does what this one is known to.
    fn read(bytes: &[u8]) -> Option<Self> {
        let file = Flat(bytes);
        let model = file.follow(0)?;
        let codes: Vec<i32> = file.tables(model, 1)?.into_iter().map(|c| Some(file.byte(c, 0).map_or(0, i32::from).max(file.int(c, 3).unwrap_or(0)))).collect::<Option<_>>()?;
        let graph = *file.tables(model, 2)?.first()?;
        let buffers = file.tables(model, 4)?;
        let tensors = file.tables(graph, 0)?;
        let mut shapes = Vec::new();
        let mut dims = Vec::new();
        // Constants: half floats, unpacked by steps of their own ("dequantize").
        let mut constants: Vec<Option<Vec<f32>>> = Vec::new();
        for &tensor in &tensors {
            let shape: Vec<usize> = file.ints(tensor, 0)?.into_iter().map(|d| usize::try_from(d).ok().filter(|d| (1..=4096).contains(d))).collect::<Option<_>>()?;
            shapes.push(match shape[..] {
                [1, h, w, c] => [h, w, c],
                _ => [1, 1, shape.iter().try_fold(1usize, |n, d| n.checked_mul(*d))?],
            });
            dims.push(shape);
            let data = usize::try_from(file.int(tensor, 2).unwrap_or(0)).ok().and_then(|b| buffers.get(b)).and_then(|b| file.bytes(*b, 0)).unwrap_or(&[]);
            constants.push((file.byte(tensor, 1) == Some(1) && !data.is_empty()).then(|| data.chunks_exact(2).map(|b| half(u16::from_le_bytes([b[0], b[1]]))).collect()));
        }
        let index = |list: Vec<i32>, i: usize| list.get(i).and_then(|v| usize::try_from(*v).ok()).filter(|v| *v < tensors.len());
        let mut steps = Vec::new();
        for op in file.tables(graph, 3)? {
            let code = *codes.get(usize::try_from(file.int(op, 0).unwrap_or(0)).ok()?)?;
            let input = |i: usize| index(file.ints(op, 1)?, i);
            let output = index(file.ints(op, 2)?, 0)?;
            let (from, [out_h, out_w, out_c]) = (input(0)?, shapes[output]);
            let [in_h, in_w, in_c] = shapes[from];
            let options = file.offset(op, 4).and_then(|at| file.follow(at));
            let option = |i: usize| options.and_then(|o| file.byte(o, i)).unwrap_or(0);
            let number = |i: usize| options.and_then(|o| file.int(o, i)).and_then(|v| usize::try_from(v).ok()).filter(|v| (1..=8).contains(v));
            let step = match code {
                // Dequantize: a constant gets its number.
                6 => {
                    constants[output] = Some(constants[from].take()?);
                    continue;
                }
                3 | 4 => {
                    let shape = &dims[input(1)?];
                    let (weights, bias) = (constants[input(1)?].clone()?, constants[input(2)?].clone()?);
                    let &[first, kh, kw, last] = &shape[..] else { return None };
                    let (kernel, stride) = ([kh, kw], [number(2)?, number(1)?]);
                    // ("Valid" is only ever said of 1x1 kernels, for which it changes nothing.)
                    let valid = option(0) == 1 && (kernel != [1, 1] || stride != [1, 1]);
                    let activation = option(if code == 3 { 3 } else { 4 });
                    if valid || activation != 0 || bias.len() != out_c || weights.len() != first * kh * kw * last || [out_h, out_w] != [in_h.div_ceil(stride[0]), in_w.div_ceil(stride[1])] {
                        return None;
                    }
                    if code == 4 {
                        if (first, last) != (1, in_c) || out_c != in_c {
                            return None;
                        }
                        Step::Depthwise { input: from, weights, bias, kernel, stride }
                    } else {
                        if (first, last) != (out_c, in_c) {
                            return None;
                        }
                        let each = kh * kw * in_c;
                        let turned = (0..each).flat_map(|i| (0..out_c).map(move |o| o * each + i)).map(|i| weights[i]).collect();
                        Step::Conv { input: from, weights: turned, bias, kernel, stride }
                    }
                }
                // The only custom step: "Convolution2DTransposeBias".
                32 => {
                    let (weights, bias) = (constants[input(1)?].clone()?, constants[input(2)?].clone()?);
                    let &[1, kh, kw, last] = &dims[input(1)?][..] else { return None };
                    if out_c != 1 || last != in_c || bias.len() != 1 || [out_h, out_w] != [in_h * kh, in_w * kw] {
                        return None;
                    }
                    Step::Spread { input: from, weights, bias: bias[0], kernel: [kh, kw] }
                }
                0 | 18 => {
                    let other = input(1)?;
                    let fits = shapes[other] == shapes[from] || (code == 18 && shapes[other] == [1, 1, in_c]);
                    if option(0) != 0 || !fits || shapes[output] != shapes[from] {
                        return None;
                    }
                    if code == 0 { Step::Add(from, other) } else { Step::Times(from, other) }
                }
                40 if shapes[output] == [1, 1, in_c] => Step::Mean(from),
                23 if option(2) == 0 && option(3) == 1 && out_c == in_c => Step::Resize(from),
                14 | 19 | 117 if shapes[output] == shapes[from] => Step::Each {
                    input: from,
                    of: match code {
                        14 => |x| 1.0 / (1.0 + (-x).exp()),
                        19 => |x| x.max(0.0),
                        _ => |x| x * (x + 3.0).clamp(0.0, 6.0) / 6.0,
                    },
                },
                _ => return None,
            };
            steps.push((step, output));
        }
        let (input, output) = (index(file.ints(graph, 1)?, 0)?, index(file.ints(graph, 2)?, 0)?);
        let [height, width, 3] = shapes[input] else { return None };
        (shapes[output] == [height, width, 1]).then_some(Self { width, height, input, output, shapes, steps })
    }

    /// How much of each point of `picture` (RGB, 0 to 1) is somebody.
    fn run(&self, picture: Vec<f32>) -> Option<Vec<f32>> {
        let mut values: Vec<Vec<f32>> = vec![Vec::new(); self.shapes.len()];
        values[self.input] = picture;
        for (step, output) in &self.steps {
            let [h, w, c] = self.shapes[*output];
            let mut out = vec![0.0f32; h * w * c];
            let value = |i: &usize| {
                let v = &values[*i];
                (!v.is_empty()).then_some((&v[..], self.shapes[*i]))
            };
            match step {
                Step::Conv { input, weights, bias, kernel, stride } => {
                    let (from, shape) = value(input)?;
                    out.par_chunks_mut(w * c).enumerate().for_each(|(y, row)| {
                        for (x, out) in row.chunks_exact_mut(c).enumerate() {
                            out.copy_from_slice(bias);
                            reach([y, x], shape, *kernel, *stride, |at, k| {
                                for (i, v) in from[at * shape[2]..][..shape[2]].iter().enumerate() {
                                    if *v != 0.0 {
                                        for (o, weight) in out.iter_mut().zip(&weights[(k * shape[2] + i) * c..][..c]) {
                                            *o += v * weight;
                                        }
                                    }
                                }
                            });
                        }
                    });
                }
                Step::Depthwise { input, weights, bias, kernel, stride } => {
                    let (from, shape) = value(input)?;
                    out.par_chunks_mut(w * c).enumerate().for_each(|(y, row)| {
                        for (x, out) in row.chunks_exact_mut(c).enumerate() {
                            out.copy_from_slice(bias);
                            reach([y, x], shape, *kernel, *stride, |at, k| {
                                for ((o, v), weight) in out.iter_mut().zip(&from[at * c..][..c]).zip(&weights[k * c..][..c]) {
                                    *o += v * weight;
                                }
                            });
                        }
                    });
                }
                Step::Spread { input, weights, bias, kernel: [kh, kw] } => {
                    let (from, [_, fw, fc]) = value(input)?;
                    for (i, out) in out.iter_mut().enumerate() {
                        let (y, x) = (i / w, i % w);
                        let point = &from[(y / kh * fw + x / kw) * fc..][..fc];
                        *out = bias + point.iter().zip(&weights[(y % kh * kw + x % kw) * fc..]).map(|(v, k)| v * k).sum::<f32>();
                    }
                }
                Step::Each { input, of } => {
                    let (from, _) = value(input)?;
                    out.iter_mut().zip(from).for_each(|(o, v)| *o = of(*v));
                }
                Step::Add(a, b) => {
                    let ((a, _), (b, _)) = (value(a)?, value(b)?);
                    out.iter_mut().zip(a).zip(b).for_each(|((o, a), b)| *o = a + b);
                }
                Step::Times(a, b) => {
                    let ((a, _), (b, _)) = (value(a)?, value(b)?);
                    out.iter_mut().zip(a).zip(b.iter().cycle()).for_each(|((o, a), b)| *o = a * b);
                }
                Step::Mean(input) => {
                    let (from, shape) = value(input)?;
                    for point in from.chunks_exact(c) {
                        out.iter_mut().zip(point).for_each(|(o, v)| *o += v);
                    }
                    out.iter_mut().for_each(|o| *o /= (shape[0] * shape[1]) as f32);
                }
                Step::Resize(input) => {
                    let (from, [fh, fw, _]) = value(input)?;
                    out.par_chunks_mut(w * c).enumerate().for_each(|(y, row)| {
                        let (y0, y1, fy) = between((y as f32 + 0.5) * fh as f32 / h as f32 - 0.5, fh);
                        for (x, out) in row.chunks_exact_mut(c).enumerate() {
                            let (x0, x1, fx) = between((x as f32 + 0.5) * fw as f32 / w as f32 - 0.5, fw);
                            let at = |x: usize, y: usize| &from[(y * fw + x) * c..][..c];
                            let (a, b, d, e) = (at(x0, y0), at(x1, y0), at(x0, y1), at(x1, y1));
                            for i in 0..c {
                                let (above, below) = (a[i] + (b[i] - a[i]) * fx, d[i] + (e[i] - d[i]) * fx);
                                out[i] = above + (below - above) * fy;
                            }
                        }
                    });
                }
            }
            values[*output] = out;
        }
        Some(std::mem::take(&mut values[self.output]))
    }
}

/// The points of a `shape` that a kernel over output point `[y, x]` touches ("same"
/// padding), each with its place in the kernel.
fn reach([y, x]: [usize; 2], shape: Shape, kernel: [usize; 2], stride: [usize; 2], mut each: impl FnMut(usize, usize)) {
    let first = |i: usize, axis: usize| {
        let (n, k, s) = (shape[axis], kernel[axis], stride[axis]);
        let padding = ((n.div_ceil(s) - 1) * s + k).saturating_sub(n);
        (i * s) as isize - (padding / 2) as isize
    };
    let (top, left) = (first(y, 0), first(x, 1));
    for ky in 0..kernel[0] {
        let Some(line) = usize::try_from(top + ky as isize).ok().filter(|l| *l < shape[0]) else { continue };
        for kx in 0..kernel[1] {
            let Some(column) = usize::try_from(left + kx as isize).ok().filter(|c| *c < shape[1]) else { continue };
            each(line * shape[1] + column, ky * kernel[1] + kx);
        }
    }
}

/// A half float.
fn half(bits: u16) -> f32 {
    let sign = if bits & 0x8000 != 0 { -1.0 } else { 1.0 };
    let (exponent, fraction) = (i32::from(bits >> 10 & 31), f32::from(bits & 1023) / 1024.0);
    sign * match exponent {
        0 => fraction * 2f32.powi(-14),
        31 => f32::INFINITY,
        e => (1.0 + fraction) * 2f32.powi(e - 15),
    }
}

/// Just enough of a FlatBuffers reader: a table is where it starts, a field its number.
/// Everything read is checked against the file's length.
struct Flat<'a>(&'a [u8]);

impl<'a> Flat<'a> {
    fn u32(&self, at: usize) -> Option<usize> {
        let bytes = self.0.get(at..at.checked_add(4)?)?;
        Some(u32::from_le_bytes(bytes.try_into().ok()?) as usize)
    }
    fn u16(&self, at: usize) -> Option<usize> {
        let bytes = self.0.get(at..at.checked_add(2)?)?;
        Some(u16::from_le_bytes(bytes.try_into().ok()?) as usize)
    }
    fn follow(&self, at: usize) -> Option<usize> {
        at.checked_add(self.u32(at)?)
    }
    fn offset(&self, table: usize, field: usize) -> Option<usize> {
        let back = self.u32(table)? as u32 as i32;
        let names = usize::try_from(i64::try_from(table).ok()? - i64::from(back)).ok()?;
        let slot = 4 + 2 * field;
        let offset = (slot < self.u16(names)?).then(|| self.u16(names + slot))??;
        (offset != 0).then_some(table + offset)
    }
    fn byte(&self, table: usize, field: usize) -> Option<u8> {
        self.0.get(self.offset(table, field)?).copied()
    }
    fn int(&self, table: usize, field: usize) -> Option<i32> {
        Some(self.u32(self.offset(table, field)?)? as u32 as i32)
    }
    /// Where a vector's items start, and how many there are.
    fn vector(&self, table: usize, field: usize, size: usize) -> Option<(usize, usize)> {
        let at = self.follow(self.offset(table, field)?)?;
        let count = self.u32(at)?;
        self.0.get(at + 4..)?.get(..count.checked_mul(size)?)?;
        Some((at + 4, count))
    }
    fn bytes(&self, table: usize, field: usize) -> Option<&'a [u8]> {
        let (at, count) = self.vector(table, field, 1)?;
        self.0.get(at..at + count)
    }
    fn ints(&self, table: usize, field: usize) -> Option<Vec<i32>> {
        let (at, count) = self.vector(table, field, 4)?;
        (0..count).map(|i| Some(self.u32(at + 4 * i)? as u32 as i32)).collect()
    }
    fn tables(&self, table: usize, field: usize) -> Option<Vec<usize>> {
        let (at, count) = self.vector(table, field, 4)?;
        (0..count).map(|i| self.follow(at + 4 * i)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn checkered(w: usize, h: usize) -> RawFrame {
        let data = (0..w * h).flat_map(|i| if (i % w / 2 + i / w / 2) % 2 == 0 { [0, 0, 0, 255] } else { [255; 4] }).collect();
        RawFrame { width: w as u32, height: h as u32, stride: w * 4, data }
    }

    #[test]
    fn half_floats() {
        assert_eq!([0x3c00, 0xc000, 0x3555, 0, 1].map(half), [1.0, -2.0, 0.333_251_95, 0.0, 2f32.powi(-24)]);
    }

    #[test]
    fn kernels_stay_inside_and_are_centred() {
        let touched = |at, stride| {
            let mut seen = Vec::new();
            reach(at, [4, 4, 1], [3, 3], [stride, stride], |p, k| seen.push((p, k)));
            seen
        };
        assert_eq!(touched([0, 0], 1), [(0, 4), (1, 5), (4, 7), (5, 8)]);
        // (Halving an even size pads after, not before.)
        assert_eq!(touched([0, 0], 2)[0], (0, 0));
        assert_eq!(touched([1, 1], 2), [(10, 0), (11, 1), (14, 3), (15, 4)]);
    }

    #[test]
    fn you_stay_and_the_rest_goes() {
        let before = checkered(64, 64);
        // You: the right half.
        let mask: Vec<f32> = (0..16 * 16).map(|i| if i % 16 >= 8 { 1.0 } else { 0.0 }).collect();
        let mut frame = checkered(64, 64);
        let back = blurred(&frame, &mask, 16, 16);
        blend(&mut frame, &mask, 16, 16, &back);
        let row = |f: &RawFrame, x: usize| f.data[(32 * 64 + x) * 4..][..32].to_vec();
        assert_eq!(row(&frame, 50), row(&before, 50));
        assert!(row(&frame, 8).chunks(4).all(|p| (60..200).contains(&p[0])), "{:?}", row(&frame, 8));

        let red = Picture { width: 3, height: 5, data: [0, 0, 255, 255].repeat(15) };
        let data = cover(&red, 64, 64).unwrap();
        let mut frame = checkered(64, 64);
        blend(&mut frame, &mask, 16, 16, &Back { width: 64, height: 64, data });
        assert_eq!(row(&frame, 8), [0, 0, 255, 255].repeat(8));
        assert_eq!(row(&frame, 50), row(&before, 50));
    }

    #[test]
    fn a_broken_network_is_refused() {
        for bytes in [&[][..], &[0; 64], &[255; 64], &[4, 0, 0, 0, 1, 0, 0, 0, 9, 9, 9, 9]] {
            assert!(Network::read(bytes).is_none());
        }
        // The real one, where Discord's app is installed: cut anywhere, it is refused
        // or still runs (its last bytes only describe it).
        let Some(real) = model_path().and_then(|p| std::fs::read(p).ok()) else { return };
        for n in (0..real.len()).step_by(4099) {
            if let Some(cut) = Network::read(&real[..n]) {
                assert!(cut.run(vec![0.5; cut.width * cut.height * 3]).is_some());
            }
        }
        let network = Network::read(&real).unwrap();
        let mask = network.run(vec![0.5; network.width * network.height * 3]).unwrap();
        assert!(mask.iter().all(|m| (0.0..=1.0).contains(m)));
    }

    /// `CUTOUT_IN` (raw BGRA, `CUTOUT_SIZE` "WxH") with a blurred background, to
    /// `CUTOUT_OUT`: to look at.
    #[test]
    #[ignore = "needs a picture"]
    fn blur_a_picture() {
        let env = |name| std::env::var(name).unwrap();
        let (w, h) = env("CUTOUT_SIZE").split_once('x').map(|(w, h)| (w.parse::<u32>().unwrap(), h.parse::<u32>().unwrap())).unwrap();
        let data = std::fs::read(env("CUTOUT_IN")).unwrap();
        set_camera_background(Some(CameraBackground::Blur));
        let mut cutout = Cutout::default();
        let mut frame = RawFrame { width: w, height: h, stride: w as usize * 4, data: data.clone() };
        cutout.apply(&mut frame);
        let start = std::time::Instant::now();
        for _ in 0..20 {
            frame.data.copy_from_slice(&data);
            cutout.apply(&mut frame);
        }
        println!("{:?} a picture", start.elapsed() / 20);
        std::fs::write(env("CUTOUT_OUT"), &frame.data).unwrap();
    }
}
