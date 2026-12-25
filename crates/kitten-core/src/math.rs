pub(crate) fn limited_dr(value: f64, limit: f64) -> f64 {
    let magnitude = value.abs();
    let free = 0.75 * limit;
    if magnitude <= free {
        return value;
    }
    let delta = 0.25 * limit;
    (free + (1.0 - delta / (magnitude - free + delta)) * delta).copysign(value)
}

pub(crate) fn unlimited_dr(value: f64, stripe: f64) -> f64 {
    let result = ((1.0 + (value / stripe) * 8.0).sqrt() - 1.0) / 2.0;
    if result == f64::INFINITY {
        value.sqrt() / stripe.sqrt() * std::f64::consts::SQRT_2
    } else {
        result
    }
}

pub(crate) fn fix_float(value: f64) -> f64 {
    let adjusted = (value * 1e7).floor() / 1e7;
    if ((value - adjusted) * 1e7).round() != 0.0 {
        ((value + 1e-14) * 1e7).floor() / 1e7
    } else {
        adjusted
    }
}

enum SumDistribution {
    Uniform,
    Bernoulli(f64),
}

pub(crate) fn gaussian(random: &mut impl FnMut() -> f64) -> f64 {
    let mut nonzero = || loop {
        let value = random();
        if value != 0.0 {
            break value;
        }
    };
    let u = nonzero();
    let v = nonzero();
    (-2.0 * u.ln()).sqrt() * (2.0 * std::f64::consts::PI * v).cos()
}

fn sample_sum(trials: f64, distribution: SumDistribution, random: &mut impl FnMut() -> f64) -> f64 {
    let (mean, variance, discrete) = match distribution {
        SumDistribution::Uniform => (0.5, 1.0 / 12.0, false),
        SumDistribution::Bernoulli(p) => (p, p * (1.0 - p), true),
    };
    let mean = trials * mean;
    let deviation = (trials * variance).sqrt();
    if trials < 100.0 || mean - 5.0 * deviation < 0.0 || mean + 5.0 * deviation > trials {
        let mut sum = 0.0;
        let mut remaining = trials;
        while remaining > 0.0 {
            let draw = random();
            sum += match distribution {
                SumDistribution::Uniform => draw,
                SumDistribution::Bernoulli(p) => f64::from(draw < p),
            };
            remaining -= 1.0;
        }
        return sum;
    }
    loop {
        let mut sample = deviation * gaussian(random) + mean;
        if discrete {
            sample = sample.round();
        }
        if (0.0..=trials).contains(&sample) {
            return sample;
        }
    }
}

pub(crate) fn binomial(trials: f64, probability: f64, random: &mut impl FnMut() -> f64) -> f64 {
    if probability <= 0.0 {
        0.0
    } else if probability >= 1.0 {
        trials
    } else {
        sample_sum(trials, SumDistribution::Bernoulli(probability), random)
    }
}

pub(crate) fn irwin_hall(trials: f64, random: &mut impl FnMut() -> f64) -> f64 {
    sample_sum(trials, SumDistribution::Uniform, random)
}

pub(crate) fn geometric(probability: f64, random: &mut impl FnMut() -> f64) -> f64 {
    if probability >= 1.0 {
        return 1.0;
    }
    if probability <= 0.0 {
        return f64::INFINITY;
    }
    let u = loop {
        let value = random();
        if value != 0.0 {
            break value;
        }
    };
    let denominator = log1p(-probability);
    (u.ln() / denominator).ceil()
}

pub(crate) fn log1p(value: f64) -> f64 {
    if value == 0.0 {
        return value;
    }
    if value.abs() > 0.25 {
        return (1.0 + value).ln();
    }
    let n = 1 + (-52.0 * std::f64::consts::LN_2 / value.abs().ln()).ceil() as usize;
    let mut coefficients = vec![0.0; n + 1];
    coefficients[1] = value;
    let mut power = value;
    for (i, coefficient) in coefficients.iter_mut().enumerate().skip(2) {
        power *= -value;
        *coefficient = power / i as f64;
    }
    coefficients.into_iter().rev().sum()
}
