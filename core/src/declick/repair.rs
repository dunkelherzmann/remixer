//! Finding and repairing clicks in one channel, block by block (the method of Godsill and Rayner's "Digital Audio
//! Restoration", chapter 5, which ffmpeg's adeclick follows too).
//!
//! Music is predictable from the samples just before it (an autoregressive model fitted to each block); a click is
//! not. Where the prediction error, run forwards or backwards, stands far out from the block's usual error, a click
//! is marked; nearby marks are joined into one region, and the region's samples are replaced by the values that make
//! the model's error over it smallest (least-squares AR interpolation), so the music on both sides carries through.
//!
//! Regions longer than a click can be, and blocks where too much stands out, are left alone: those are music (a
//! drum hit, a sudden note), and leaving them is safer than smoothing them over.

/// What one channel's stream holds, around the block it works on.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Params {
    /// Samples per block (about 46 ms).
    block: usize,
    /// The model's order: how many past samples predict the next.
    order: usize,
    /// Known samples kept on each side of the block (history and lookahead).
    margin: usize,
    /// The longest click repaired (2 ms).
    max_len: usize,
    /// How far out a prediction error must stand to start a click, in robust standard deviations.
    threshold: f64,
    /// How far out it must stand to carry a click on.
    weak: f64,
    /// How far apart weak marks can be and still carry a click on.
    reach: usize,
    /// The smallest error that counts, whatever the block's spread (quiet passages, digital silence).
    floor: f64,
    /// Marks this close together are one click.
    gap: usize,
    /// Samples added on each side of a marked run (a click's soft edges).
    widen: usize,
    /// A block with more than this share of its samples marked is left alone.
    busy: f64,
    /// A block with more clicks than this is left alone (a record doesn't click 80 times a second).
    most: usize,
    /// The longest pitch period looked for (20 ms), and how far an edge can stray from its period.
    period: usize,
    jitter: usize,
    /// How much more prediction error a repair must remove than the model's own uncertainty would, per sample.
    evidence: f64,
    /// And this much more in all.
    evidence_base: f64,
}

impl Params {
    pub(crate) fn for_rate(rate: u32) -> Params {
        let scale = rate as f64 / 44_100.0;
        let order = ((32.0 * scale).round() as usize).clamp(16, 64);
        let max_len = ((rate as f64 * 2.0 / 1000.0) as usize).max(8);
        let widen = 2;
        Params {
            block: ((2048.0 * scale).round() as usize).max(256),
            order,
            margin: max_len + 2 * order + 2 * widen + 16,
            max_len,
            threshold: 9.0,
            weak: 2.0,
            reach: 4,
            floor: 2e-3,
            gap: order / 2,
            widen,
            busy: 0.1,
            most: 4,
            period: rate as usize / 50,
            jitter: 4,
            evidence: 50.0,
            evidence_base: 200.0,
        }
    }
}

/// One click region, in samples from the stream's start: `start..end`.
pub(crate) type Region = (u64, u64);

/// One channel's click remover. Push samples in, take repaired samples out a block later.
pub(crate) struct Channel {
    p: Params,
    buf: Vec<f32>,
    /// Where in `buf` the next block starts; everything before it is final.
    pos: usize,
    /// The stream position of `buf[0]`.
    offset: u64,
    /// Every region repaired so far.
    pub regions: Vec<Region>,
    /// Fraction of recent blocks with a persistent surface-noise floor.
    noise_fraction: f64,
}

impl Channel {
    pub(crate) fn new(p: Params) -> Channel {
        Channel {
            p,
            buf: Vec::new(),
            pos: 0,
            offset: 0,
            regions: Vec::new(),
            noise_fraction: 0.0,
        }
    }

    /// Takes in samples; appends to `out` those now final.
    pub(crate) fn push(&mut self, samples: &[f32], out: &mut Vec<f32>) {
        self.buf.extend_from_slice(samples);
        while self.buf.len() >= self.pos + self.p.block + self.p.margin {
            let end = self.pos + self.p.block;
            self.repair(self.pos, end);
            self.emit(end, out);
        }
    }

    /// Repairs and hands out the rest at the end of the stream.
    pub(crate) fn finish(&mut self, out: &mut Vec<f32>) {
        while self.pos < self.buf.len() {
            let end = (self.pos + self.p.block).min(self.buf.len());
            self.repair(self.pos, end);
            self.emit(end, out);
        }
    }

    fn emit(&mut self, end: usize, out: &mut Vec<f32>) {
        out.extend_from_slice(&self.buf[self.pos..end]);
        let drop = end.saturating_sub(self.p.margin);
        self.buf.drain(..drop);
        self.offset += drop as u64;
        self.pos = end - drop;
    }

    /// Finds and repairs the clicks that start in `buf[from..to]`.
    fn repair(&mut self, from: usize, to: usize) {
        let p = self.p;
        let a = from.saturating_sub(p.margin);
        let b = (to + p.margin).min(self.buf.len());
        let seg: Vec<f64> = self.buf[a..b].iter().map(|&x| x as f64).collect();
        let (from, to) = (from - a, to - a);
        let n = seg.len();
        if n < 4 * p.order {
            return;
        }
        let Some(coef) = fit(&seg, p.order) else {
            return;
        };
        // Quiet beds of surface noise have many short ticks below the threshold
        // for an isolated pop. Make shorter repairs here, keeping the conservative
        // settings on loud passages and where a single large impulse dominates.
        let mut p = p;
        let rms = (seg.iter().map(|x| x * x).sum::<f64>() / n as f64).sqrt();
        let peak = seg.iter().map(|x| x.abs()).fold(0.0, f64::max);
        // A persistent high-frequency floor across short windows distinguishes
        // surface noise from a drum hit or the start of a note.
        let noisy = || {
            seg.as_chunks::<128>().0.iter().all(|window| {
                window
                    .windows(3)
                    .filter(|w| (w[0] - 2.0 * w[1] + w[2]).abs() > 0.0012)
                    .count()
                    >= 63
            })
        };
        // Smooth over roughly half a second so a single noisy instrument
        // does not trigger a more aggressive repair.
        self.noise_fraction += (f64::from(noisy()) - self.noise_fraction) * 0.1;
        if rms < 0.08 && peak < 9.0 * rms && self.noise_fraction > 0.75 {
            p.threshold = 4.25;
            p.weak = 7.0;
            p.most = 24;
            p.evidence = 1.0;
            p.evidence_base = 10.0;
        }
        let marks = strength(&seg, &coef, &p);
        let sigma = marks.sigma;
        let runs = runs(&marks, &p);
        let in_block = |s: usize| s >= from && s < to;
        let marked: usize = runs
            .iter()
            .map(|&(s, e)| e.min(to).saturating_sub(s.max(from)))
            .sum();
        // Too much stands out, or too often: music, not clicks.
        if marked as f64 > p.busy * (to - from) as f64
            || runs.iter().filter(|r| in_block(r.0)).count() > p.most
        {
            return;
        }
        let starts: Vec<usize> = runs.iter().map(|r| r.0).collect();
        let fits = |(s, e): (usize, usize)| {
            in_block(s) && e - s <= p.max_len && s >= p.order && e + p.order <= n
        };
        let regions: Vec<(usize, usize)> = runs
            .iter()
            .filter(|r| !periodic(&starts, r.0, &p))
            .map(|&(s, e)| (s.saturating_sub(p.widen), (e + p.widen).min(n)))
            .filter(|&r| fits(r))
            .collect();
        if regions.is_empty() {
            return;
        }
        let (fixed, regions) = solve(&seg, &coef, sigma, regions, &p);
        for &(s, e) in &regions {
            let at = self.offset + (a + s) as u64;
            self.regions.push((at, at + (e - s) as u64));
        }
        for (dst, &v) in self.buf[a..b].iter_mut().zip(&fixed) {
            *dst = v as f32;
        }
    }
}

/// The clicks marked: a strong error (forward or backward) says a click is near; the samples around it where both
/// errors are raised, joined across gaps up to `reach`, are the click.
fn runs(marks: &Marks, p: &Params) -> Vec<(usize, usize)> {
    let n = marks.any.len();
    let order = p.order;
    let weak = |i: usize| marks.both[i] > p.weak;
    let mut runs: Vec<(usize, usize)> = Vec::new();
    for i in 0..n {
        if marks.any[i] <= p.threshold {
            continue;
        }
        let window = i.saturating_sub(order)..(i + order + 1).min(n);
        let seed = window.filter(|&k| weak(k)).min_by_key(|&k| k.abs_diff(i));
        let (start, end) = match seed {
            None => (i, i + 1),
            Some(k) => {
                let mut start = k;
                while let Some(j) = (start.saturating_sub(p.reach)..start).find(|&j| weak(j)) {
                    start = j;
                }
                let mut last = k;
                while let Some(j) = (last + 1..(last + 1 + p.reach).min(n))
                    .rev()
                    .find(|&j| weak(j))
                {
                    last = j;
                }
                (start, last + 1)
            }
        };
        match runs.last_mut() {
            Some(prev) if start <= prev.1 + p.gap => {
                prev.0 = prev.0.min(start);
                prev.1 = prev.1.max(end);
            }
            _ => runs.push((start, end)),
        }
    }
    runs
}

/// Interpolates each region from `seg`'s known samples (regions closer than the model's order are solved together)
/// and keeps those the evidence backs: the repaired samples and the regions kept.
fn solve(
    seg: &[f64],
    coef: &[f64],
    sigma: f64,
    regions: Vec<(usize, usize)>,
    p: &Params,
) -> (Vec<f64>, Vec<(usize, usize)>) {
    let mut clusters: Vec<Vec<(usize, usize)>> = Vec::new();
    for r in regions {
        match clusters.last_mut() {
            Some(c) if r.0 < c.last().unwrap().1 + p.order => c.push(r),
            _ => clusters.push(vec![r]),
        }
    }
    let mut fixed = seg.to_vec();
    let mut kept = Vec::new();
    for cluster in clusters {
        let unknown: Vec<usize> = cluster.iter().flat_map(|&(s, e)| s..e).collect();
        if unknown.len() > 2 * p.max_len {
            continue;
        }
        let Some((values, gain)) = interpolate(seg, coef, &unknown) else {
            continue;
        };
        // A click removes far more prediction error than the model's own uncertainty over the same samples would.
        if gain < (p.evidence_base + p.evidence * unknown.len() as f64) * sigma * sigma {
            continue;
        }
        for (&u, v) in unknown.iter().zip(values) {
            fixed[u] = v;
        }
        kept.extend(cluster);
    }
    (fixed, kept)
}

/// The AR model's coefficients `c` (the prediction of `x[n]` is `Σ c[k-1] x[n-k]`), by the autocorrelation method on
/// a Hann-windowed copy and Levinson-Durbin; `None` for silence or an unstable fit.
fn fit(seg: &[f64], order: usize) -> Option<Vec<f64>> {
    let n = seg.len();
    let w: Vec<f64> = seg
        .iter()
        .enumerate()
        .map(|(i, &x)| {
            let h = 0.5 - 0.5 * (2.0 * std::f64::consts::PI * i as f64 / (n - 1) as f64).cos();
            x * h
        })
        .collect();
    let mut r = vec![0.0; order + 1];
    for (k, rk) in r.iter_mut().enumerate() {
        *rk = w[k..].iter().zip(&w).map(|(a, b)| a * b).sum();
    }
    if r[0] < 1e-10 {
        return None;
    }
    // A little white noise keeps the fit well conditioned.
    r[0] *= 1.0 + 1e-6;
    let mut a = vec![0.0; order + 1];
    a[0] = 1.0;
    let mut err = r[0];
    for i in 1..=order {
        let acc: f64 = (1..i).map(|j| a[j] * r[i - j]).sum::<f64>() + r[i];
        let k = -acc / err;
        let prev = a.clone();
        for j in 1..i {
            a[j] = prev[j] + k * prev[i - j];
        }
        a[i] = k;
        err *= 1.0 - k * k;
        if err <= 0.0 {
            return None;
        }
    }
    Some(a[1..].iter().map(|&v| -v).collect())
}

/// Whether the run starting at `at` is one of three or more evenly spaced ones (a pitched sound's edge, every
/// period): clicks fall at random.
fn periodic(starts: &[usize], at: usize, p: &Params) -> bool {
    let near = |x: usize| starts.iter().any(|&s| s.abs_diff(x) <= p.jitter);
    starts.iter().any(|&other| {
        let d = other.abs_diff(at);
        if d < p.jitter * 4 || d > p.period {
            return false;
        }
        let (lo, hi) = (at.min(other), at.max(other));
        near(hi + d)
            || lo.checked_sub(d).is_some_and(near)
            || (d % 2 == 0 && near(lo + d / 2) && d / 2 >= p.jitter * 4)
    })
}

/// How far each sample's forward or backward prediction error stands out, in robust standard deviations (0 below
/// the floor).
fn strength(seg: &[f64], coef: &[f64], p: &Params) -> Marks {
    let n = seg.len();
    let order = coef.len();
    let fwd: Vec<f64> = (order..n)
        .map(|i| seg[i] - (1..=order).map(|k| coef[k - 1] * seg[i - k]).sum::<f64>())
        .collect();
    let bwd: Vec<f64> = (0..n - order)
        .map(|i| seg[i] - (1..=order).map(|k| coef[k - 1] * seg[i + k]).sum::<f64>())
        .collect();
    // The robust standard deviation: the median absolute error over 0.6745.
    let sigma = |e: &[f64]| -> f64 {
        let mut abs: Vec<f64> = e.iter().map(|v| v.abs()).collect();
        let mid = abs.len() / 2;
        let median = *abs.select_nth_unstable_by(mid, f64::total_cmp).1;
        (median / 0.6745).max(1e-12)
    };
    let (sf, sb) = (sigma(&fwd), sigma(&bwd));
    let mut f = vec![0.0f64; n];
    let mut b = vec![0.0f64; n];
    for (i, e) in fwd.iter().enumerate() {
        if e.abs() > p.floor {
            f[i + order] = e.abs() / sf;
        }
    }
    for (i, e) in bwd.iter().enumerate() {
        if e.abs() > p.floor {
            b[i] = e.abs() / sb;
        }
    }
    Marks {
        any: f.iter().zip(&b).map(|(x, y)| x.max(*y)).collect(),
        both: f.iter().zip(&b).map(|(x, y)| x.min(*y)).collect(),
        sigma: sf,
    }
}

/// How far each sample's prediction error stands out, in robust standard deviations: `any` the larger of the
/// forward and backward errors, `both` the smaller. A click raises the forward error from its first sample on (and
/// for the model's order after it) and the backward error up to its last (and the order before it): only on the
/// click's own samples are both raised.
struct Marks {
    any: Vec<f64>,
    both: Vec<f64>,
    sigma: f64,
}

/// Least-squares AR interpolation: the values for the `unknown` samples (sorted) that minimise the model's
/// prediction error over every equation they enter. `None` if the system can't be solved.
fn interpolate(x: &[f64], coef: &[f64], unknown: &[usize]) -> Option<(Vec<f64>, f64)> {
    let order = coef.len();
    // The prediction-error filter b: e[n] = Σ b[k] x[n-k], b[0] = 1.
    let mut b = vec![1.0];
    b.extend(coef.iter().map(|c| -c));
    let rb: Vec<f64> = (0..=order)
        .map(|lag| (lag..=order).map(|k| b[k] * b[k - lag]).sum())
        .collect();
    let (first, last) = (unknown[0], *unknown.last().unwrap());
    // c[n]: each equation's error with the unknown samples set to zero.
    let mut z = x[first - order..=last + order].to_vec();
    let base = first - order;
    for &u in unknown {
        z[u - base] = 0.0;
    }
    let rows = first..=last + order;
    let c: Vec<f64> = rows
        .clone()
        .map(|n| (0..=order).map(|k| b[k] * z[n - k - base]).sum())
        .collect();
    let m = unknown.len();
    let mut mat = vec![0.0; m * m];
    let mut rhs = vec![0.0; m];
    for (i, &ui) in unknown.iter().enumerate() {
        for (j, &uj) in unknown.iter().enumerate() {
            let lag = ui.abs_diff(uj);
            if lag <= order {
                mat[i * m + j] = rb[lag];
            }
        }
        mat[i * m + i] *= 1.0 + 1e-9;
        rhs[i] = -(0..=order).map(|k| b[k] * c[ui + k - first]).sum::<f64>();
    }
    let full = mat.clone();
    cholesky_solve(&mut mat, &mut rhs, m)?;
    // The prediction error the repair removes: dᵀ M d, d the change.
    let d: Vec<f64> = unknown.iter().zip(&rhs).map(|(&u, v)| x[u] - v).collect();
    let gain = (0..m)
        .map(|i| d[i] * (0..m).map(|j| full[i * m + j] * d[j]).sum::<f64>())
        .sum();
    Some((rhs, gain))
}

/// Solves `mat · x = rhs` for a symmetric positive definite `mat` (row-major, `m`×`m`), in place; `rhs` becomes `x`.
fn cholesky_solve(mat: &mut [f64], rhs: &mut [f64], m: usize) -> Option<()> {
    for j in 0..m {
        let mut d = mat[j * m + j];
        for k in 0..j {
            d -= mat[j * m + k] * mat[j * m + k];
        }
        if d <= 0.0 || !d.is_finite() {
            return None;
        }
        let d = d.sqrt();
        mat[j * m + j] = d;
        for i in j + 1..m {
            let mut s = mat[i * m + j];
            for k in 0..j {
                s -= mat[i * m + k] * mat[j * m + k];
            }
            mat[i * m + j] = s / d;
        }
    }
    for i in 0..m {
        let mut s = rhs[i];
        for k in 0..i {
            s -= mat[i * m + k] * rhs[k];
        }
        rhs[i] = s / mat[i * m + i];
    }
    for i in (0..m).rev() {
        let mut s = rhs[i];
        for k in i + 1..m {
            s -= mat[k * m + i] * rhs[k];
        }
        rhs[i] = s / mat[i * m + i];
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(n: usize) -> Vec<f32> {
        (0..n)
            .map(|i| {
                let t = i as f32 / 44_100.0;
                0.3 * (2.0 * std::f32::consts::PI * 440.0 * t).sin()
                    + 0.2 * (2.0 * std::f32::consts::PI * 1234.5 * t).sin()
            })
            .collect()
    }

    fn run(input: &[f32]) -> (Vec<f32>, Vec<Region>) {
        let mut ch = Channel::new(Params::for_rate(44_100));
        let mut out = Vec::new();
        for chunk in input.chunks(1000) {
            ch.push(chunk, &mut out);
        }
        ch.finish(&mut out);
        (out, ch.regions)
    }

    #[test]
    fn a_click_in_a_tone_is_rebuilt() {
        let clean = tone(44_100);
        let mut clicked = clean.clone();
        for t in 0..12 {
            clicked[20_000 + t] += 0.6 * (-0.3 * t as f32).exp();
        }
        let (out, regions) = run(&clicked);
        assert_eq!(out.len(), clean.len());
        assert_eq!(regions.len(), 1, "{regions:?}");
        let worst = out
            .iter()
            .zip(&clean)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f32::max);
        assert!(worst < 0.01, "worst error {worst}");
    }

    #[test]
    fn a_tone_and_silence_pass_through_unchanged() {
        let clean = tone(30_000);
        assert_eq!(run(&clean).0, clean);
        let quiet = vec![0.0; 10_000];
        assert_eq!(run(&quiet).0, quiet);
        assert!(run(&[]).0.is_empty());
        assert_eq!(run(&[0.5; 7]).0, vec![0.5; 7]);
    }

    #[test]
    fn interpolation_recovers_a_gap_in_a_tone() {
        let x: Vec<f64> = tone(4000).iter().map(|&v| v as f64).collect();
        let coef = fit(&x, 32).unwrap();
        let unknown: Vec<usize> = (2000..2050).collect();
        let mut holed = x.clone();
        for &u in &unknown {
            holed[u] = 0.9;
        }
        let (got, _) = interpolate(&holed, &coef, &unknown).unwrap();
        for (g, &u) in got.iter().zip(&unknown) {
            assert!((g - x[u]).abs() < 1e-3, "at {u}: {g} vs {}", x[u]);
        }
    }
}
