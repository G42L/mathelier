//! Least-squares curves whose parameters are not linear: sine and logistic.
//!
//! Both search the whole range for a good start, so the result doesn't depend
//! on a guess, and then improve it with the Levenberg-Marquardt method.

pub fn unclear() -> String {
    tr!("The data doesn't determine this curve")
}

/// Solves `a*x = b` for a small symmetric matrix; `None` if it is singular.
fn solve<const N: usize>(mut a: [[f64; N]; N], mut b: [f64; N]) -> Option<[f64; N]> {
    for c in 0..N {
        let p = (c..N).max_by(|i, j| a[*i][c].abs().total_cmp(&a[*j][c].abs()))?;
        if a[p][c].abs() < 1e-14 || a[p][c].is_nan() {
            return None;
        }
        (a.swap(p, c), b.swap(p, c));
        for r in c + 1..N {
            let f = a[r][c] / a[c][c];
            for k in c..N {
                a[r][k] -= f * a[c][k];
            }
            b[r] -= f * b[c];
        }
    }
    for c in (0..N).rev() {
        let known: f64 = (c + 1..N).map(|k| a[c][k] * b[k]).sum();
        b[c] = (b[c] - known) / a[c][c];
    }
    Some(b)
}

/// Improves the parameters until nothing changes any more. `f` gives the value
/// and its derivative by each parameter.
fn improve<const N: usize>(x: &[f64], y: &[f64], mut p: [f64; N], f: impl Fn(&[f64; N], f64) -> (f64, [f64; N])) -> ([f64; N], f64) {
    let error = |p: &[f64; N]| x.iter().zip(y).map(|(x, y)| (y - f(p, *x).0).powi(2)).sum::<f64>();
    let mut best = error(&p);
    let mut damping = 1e-3;
    for _ in 0..200 {
        let (mut a, mut b) = ([[0.0; N]; N], [0.0; N]);
        for (x, y) in x.iter().zip(y) {
            let (v, d) = f(&p, *x);
            for i in 0..N {
                b[i] += d[i] * (y - v);
                for j in 0..N {
                    a[i][j] += d[i] * d[j];
                }
            }
        }
        // Every parameter on its own scale.
        let scale: [f64; N] = std::array::from_fn(|i| a[i][i].sqrt().max(1e-150));
        for i in 0..N {
            b[i] /= scale[i];
            for j in 0..N {
                a[i][j] /= scale[i] * scale[j];
            }
        }
        let mut better = false;
        while damping < 1e12 {
            let mut damped = a;
            for (i, row) in damped.iter_mut().enumerate() {
                row[i] += damping;
            }
            if let Some(step) = solve(damped, b) {
                let next: [f64; N] = std::array::from_fn(|i| p[i] + step[i] / scale[i]);
                let e = error(&next);
                if e < best {
                    (p, best, better) = (next, e, true);
                    damping = (damping / 10.0).max(1e-15);
                    break;
                }
            }
            damping *= 10.0;
        }
        if !better {
            break;
        }
    }
    (p, best)
}

/// Middle and half width of the numbers.
fn extent(v: &[f64]) -> (f64, f64) {
    let (low, high) = v.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), v| (l.min(*v), h.max(*v)));
    (low + (high - low) / 2.0, (high - low) / 2.0)
}

/// `a, b, c, d` of `a*sin(b*x+c)+d`, with `a` and `b` above 0. `different` is
/// how many different x values there are, four at least.
///
/// Values taken at regular times also fit faster waves, which nobody can tell
/// apart. The slowest one is taken: at least two values per wave.
pub fn sine(x: &[f64], y: &[f64], different: usize) -> Result<[f64; 4], String> {
    let ((mx, hx), (my, hy)) = (extent(x), extent(y));
    if hy <= 1e-12 * my.abs() || hy == 0.0 {
        return Err(unclear());
    }
    let t: Vec<f64> = x.iter().map(|x| (x - mx) / hx).collect();
    let u: Vec<f64> = y.iter().map(|y| (y - my) / hy).collect();
    // In these units the data is 2 wide and 2 high. From a quarter of a wave
    // to half a wave between two values.
    let (slow, fast) = (std::f64::consts::FRAC_PI_4, std::f64::consts::FRAC_PI_2 * (different - 1) as f64);
    let steps = 8 * different.max(8);
    let step = (fast - slow) / steps as f64;
    // The best wave of each speed is linear in its two parts and its middle.
    // Adding the step to the angle is a rotation, which needs no new sine.
    let mut turns: Vec<(f64, f64)> = t.iter().map(|t| (slow * t).sin_cos()).collect();
    let small: Vec<(f64, f64)> = t.iter().map(|t| (step * t).sin_cos()).collect();
    let mut tried = Vec::with_capacity(steps + 1);
    for _ in 0..=steps {
        let (mut a, mut b) = ([[0.0; 3]; 3], [0.0; 3]);
        for ((s, c), u) in turns.iter().zip(&u) {
            let row = [*s, *c, 1.0];
            for i in 0..3 {
                b[i] += row[i] * u;
                for j in 0..3 {
                    a[i][j] += row[i] * row[j];
                }
            }
        }
        let wave = solve(a, b).filter(|w| w[0].hypot(w[1]) < 10.0);
        let left = wave.map_or(f64::INFINITY, |w| {
            turns.iter().zip(&u).map(|((s, c), u)| (u - w[0] * s - w[1] * c - w[2]).powi(2)).sum()
        });
        tried.push((left, wave));
        for ((s, c), (ds, dc)) in turns.iter_mut().zip(&small) {
            (*s, *c) = (*s * dc + *c * ds, *c * dc - *s * ds);
        }
    }
    // Only where a faster and a slower wave are both worse; otherwise the best
    // one would not be a wave that the data shows.
    let lowest = tried.iter().map(|t| t.0).fold(f64::INFINITY, f64::min);
    let mut valleys: Vec<usize> = (1..steps).filter(|k| tried[*k].0 <= tried[k - 1].0 && tried[*k].0 <= tried[k + 1].0).collect();
    valleys.retain(|k| tried[*k].0.is_finite());
    valleys.sort_by(|i, j| tried[*i].0.total_cmp(&tried[*j].0));
    let wave = |p: &[f64; 4], t: f64| {
        let (s, c) = (p[2] * t).sin_cos();
        (p[0] * s + p[1] * c + p[3], [s, c, t * (p[0] * c - p[1] * s), 1.0])
    };
    let (best, left) = valleys
        .into_iter()
        .take(5)
        .filter_map(|k| {
            let w = tried[k].1?;
            Some(improve(&t, &u, [w[0], w[1], slow + step * k as f64, w[2]], wave))
        })
        .filter(|(p, _)| p[2] >= slow && p[2] <= fast * (1.0 + 1e-9) && p[0].hypot(p[1]) < 10.0)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .ok_or_else(unclear)?;
    if left > lowest * (1.0 + 1e-9) {
        return Err(unclear());
    }
    let b = best[2] / hx;
    let turn = std::f64::consts::TAU;
    // From -pi to pi.
    let c = best[1].atan2(best[0]) - b * mx;
    let c = c - turn * (c / turn).round();
    Ok([best[0].hypot(best[1]) * hy, b, c, best[3] * hy + my])
}

/// `c, b, m` of `c/(1+e^(-b*(x-m)))`: the limit, how steep, and the middle.
pub fn logistic(x: &[f64], y: &[f64]) -> Result<[f64; 3], String> {
    let ((mx, hx), (my, hy)) = (extent(x), extent(y));
    if hy <= 1e-12 * my.abs() || hy == 0.0 {
        return Err(unclear());
    }
    let size = hy + my.abs();
    let t: Vec<f64> = x.iter().map(|x| (x - mx) / hx).collect();
    let u: Vec<f64> = y.iter().map(|y| y / size).collect();
    // 1/(1+e^-z) without overflow.
    let share = |z: f64| if z >= 0.0 { 1.0 / (1.0 + (-z).exp()) } else { z.exp() / (1.0 + z.exp()) };
    let mut starts: Vec<(f64, [f64; 3])> = Vec::new();
    for k in 0..10 {
        for sign in [1.0, -1.0] {
            let b = sign * 0.5 * 1.8f64.powi(k);
            for j in -12..=12 {
                let m = f64::from(j) / 6.0;
                let g: Vec<f64> = t.iter().map(|t| share(b * (t - m))).collect();
                let c = g.iter().zip(&u).map(|(g, u)| g * u).sum::<f64>() / g.iter().map(|g| g * g).sum::<f64>();
                let left: f64 = g.iter().zip(&u).map(|(g, u)| (u - c * g).powi(2)).sum();
                if left.is_finite() {
                    starts.push((left, [c, b, m]));
                }
            }
        }
    }
    starts.sort_by(|a, b| a.0.total_cmp(&b.0));
    let curve = |p: &[f64; 3], t: f64| {
        let g = share(p[1] * (t - p[2]));
        let d = p[0] * g * (1.0 - g);
        (p[0] * g, [g, d * (t - p[2]), -d * p[1]])
    };
    let (p, _) = starts
        .into_iter()
        .take(6)
        .map(|(_, p)| improve(&t, &u, p, curve))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .ok_or_else(unclear)?;
    // Far below its limit it is an exponential curve, and a wall is a step:
    // many others would fit as well.
    let steep = p[1].abs();
    if !p.iter().all(|v| v.is_finite()) || p[0].abs() > 20.0 || p[2].abs() > 5.0 || !(1e-2..=300.0).contains(&steep) {
        return Err(unclear());
    }
    Ok([p[0] * size, p[1] / hx, p[2] * hx + mx])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stats::Shape;

    fn left(shape: &Shape, x: &[f64], y: &[f64]) -> f64 {
        x.iter().zip(y).map(|(x, y)| (y - shape.value(*x)).powi(2)).sum()
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() <= 1e-7 * (1.0 + b.abs())
    }

    fn random() -> impl FnMut(f64, f64) -> f64 {
        let mut seed = 7u64;
        move |from, to| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            from + (to - from) * ((seed >> 20) as f64 / (1u64 << 44) as f64)
        }
    }

    /// Compared with scipy's `least_squares` from many starting points.
    #[test]
    fn known_data() {
        // Average temperature of each month.
        let months: Vec<f64> = (1..=12).map(f64::from).collect();
        let y = [-1.1, -0.9, 2.3, 7.1, 12.2, 15.6, 17.9, 17.0, 13.2, 8.4, 4.1, 0.8];
        let p = sine(&months, &y, 12).unwrap();
        assert!(close(p[0], 9.434011208514) && close(p[1], 0.535658293987) && close(p[3], 8.250913357170), "{p:?}");
        assert!(close(p[2], 16.577453981923 - 6.0 * std::f64::consts::PI), "{p:?}");
        assert!(close(left(&Shape::Sine(p), &months, &y), 0.997090230704));
        // Height of sunflowers, in days.
        let days: Vec<f64> = (0..13).map(|k| 7.0 * f64::from(k)).collect();
        let y = [17.93, 36.36, 67.76, 98.1, 131.0, 169.5, 205.5, 228.3, 247.1, 250.5, 253.8, 254.5, 255.0];
        let p = logistic(&days, &y).unwrap();
        assert!(close(p[0], 259.743155013687) && close(p[1], 0.088553204663) && close(p[2], 27.113383366773), "{p:?}");
        assert!(close(left(&Shape::Logistic(p), &days, &y), 140.088494656771));
    }

    /// Never worse than the curve that the points were made from.
    #[test]
    fn finds_the_best_wave() {
        let mut random = random();
        for round in 0..3_000 {
            let n = random(6.0, 60.0) as usize;
            let (start, gap) = (random(-3000.0, 3000.0), random(0.01, 5.0));
            let uneven = round % 2 == 1;
            let x: Vec<f64> = (0..n).map(|k| start + gap * (k as f64 + if uneven { random(-0.3, 0.3) } else { 0.0 })).collect();
            let (low, high) = (x[0], x[n - 1]);
            let b = random(0.7, 0.85 * (n - 1) as f64) * std::f64::consts::PI / (high - low);
            let size = 10f64.powf(random(-4.0, 6.0));
            let shape = Shape::Sine([size, b, random(-3.0, 3.0), size * random(-5.0, 5.0)]);
            let noise = if round % 3 == 0 { 0.0 } else { 0.1 * size };
            let y: Vec<f64> = x.iter().map(|x| shape.value(*x) + noise * random(-1.0, 1.0)).collect();
            let p = match sine(&x, &y, n) {
                Ok(p) => p,
                // A few points or half a wave, with noise, can look like
                // something else.
                Err(_) if noise > 0.0 && (n < 9 || b * (high - low) < 3.5) => continue,
                Err(e) => panic!("{round}: {shape:?} {n} {e}"),
            };
            assert!(p[0] > 0.0 && p[1] > 0.0 && p[2].abs() < 3.15);
            let (ours, truth) = (left(&Shape::Sine(p), &x, &y), left(&shape, &x, &y));
            assert!(ours <= truth * (1.0 + 1e-9) + 1e-15 * n as f64 * size * size, "{round}: {ours} {truth} {shape:?} {p:?}");
        }
    }

    #[test]
    fn finds_the_best_growth() {
        let mut random = random();
        for round in 0..3_000 {
            let n = random(5.0, 60.0) as usize;
            let (start, gap) = (random(-3000.0, 3000.0), random(0.01, 5.0));
            let x: Vec<f64> = (0..n).map(|k| start + gap * k as f64).collect();
            let wide = x[n - 1] - x[0];
            let size = 10f64.powf(random(-4.0, 6.0)) * if round % 5 == 0 { -1.0 } else { 1.0 };
            let b = random(3.0, 15.0) / wide * if round % 4 == 0 { -1.0 } else { 1.0 };
            let shape = Shape::Logistic([size, b, x[0] + wide * random(0.1, 0.9)]);
            let noise = if round % 3 == 0 { 0.0 } else { 0.05 * size };
            let y: Vec<f64> = x.iter().map(|x| shape.value(*x) + noise * random(-1.0, 1.0)).collect();
            let truth = left(&shape, &x, &y);
            match logistic(&x, &y) {
                Ok(p) => {
                    let ours = left(&Shape::Logistic(p), &x, &y);
                    assert!(ours <= truth * (1.0 + 1e-9) + 1e-15 * n as f64 * size * size, "{round}: {ours} {truth} {shape:?} {p:?}");
                }
                // A few noisy points can look like a step.
                Err(e) => assert!(noise != 0.0 && n < 12, "{round}: {shape:?} {n} {e}"),
            }
        }
    }

    #[test]
    fn says_when_there_is_no_such_curve() {
        let x: Vec<f64> = (0..20).map(f64::from).collect();
        let of = |f: fn(f64) -> f64| x.iter().map(|x| f(*x)).collect::<Vec<_>>();
        assert!(sine(&x, &of(|_| 5.0), 20).is_err());
        assert!(sine(&x, &of(|x| 2.0 * x + 1.0), 20).is_err(), "a line");
        let fast = of(|x| if x % 2.0 == 0.0 { 1.0 } else { -1.0 });
        assert!(left(&Shape::Sine(sine(&x, &fast, 20).unwrap()), &x, &fast) < 1e-12);
        assert!(logistic(&x, &of(|_| 5.0)).is_err());
        assert!(logistic(&x, &of(|x| 1.5f64.powf(x))).is_err(), "only the start of it");
        assert!(logistic(&x, &of(|x| if x < 9.5 { 0.0 } else { 1.0 })).is_err(), "a step");
    }
}
