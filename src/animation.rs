//! Deterministic scalar keyframe tracks and easing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Easing {
    Linear,
    EaseIn,
    EaseOut,
    EaseInOut,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Keyframe {
    pub time: f64,
    pub value: f64,
    pub easing: Easing,
}
#[derive(Debug, Clone, PartialEq)]
pub struct ScalarTrack {
    pub keyframes: Vec<Keyframe>,
}
impl ScalarTrack {
    pub fn validate(&self) -> bool {
        !self.keyframes.is_empty()
            && self
                .keyframes
                .iter()
                .all(|k| k.time.is_finite() && k.value.is_finite())
            && self.keyframes.windows(2).all(|w| w[0].time < w[1].time)
    }
    pub fn sample(&self, t: f64) -> Option<f64> {
        if !t.is_finite() || !self.validate() {
            return None;
        }
        if t <= self.keyframes[0].time {
            return Some(self.keyframes[0].value);
        }
        let z = *self.keyframes.last()?;
        if t >= z.time {
            return Some(z.value);
        }
        let i = self.keyframes.partition_point(|k| k.time < t);
        let a = self.keyframes[i - 1];
        let b = self.keyframes[i];
        let u = (t - a.time) / (b.time - a.time);
        let e = match a.easing {
            Easing::Linear => u,
            Easing::EaseIn => u * u,
            Easing::EaseOut => 1. - (1. - u) * (1. - u),
            Easing::EaseInOut => {
                if u < 0.5 {
                    2. * u * u
                } else {
                    1. - (-2. * u + 2.).powi(2) / 2.
                }
            }
        };
        Some(a.value + (b.value - a.value) * e)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn interpolates_and_clamps() {
        let t = ScalarTrack {
            keyframes: vec![
                Keyframe {
                    time: 0.,
                    value: 0.,
                    easing: Easing::Linear,
                },
                Keyframe {
                    time: 2.,
                    value: 10.,
                    easing: Easing::Linear,
                },
            ],
        };
        assert_eq!(t.sample(1.), Some(5.));
        assert_eq!(t.sample(3.), Some(10.));
    }
    #[test]
    fn rejects_unsorted_frames() {
        let k = Keyframe {
            time: 1.,
            value: 0.,
            easing: Easing::Linear,
        };
        assert!(!ScalarTrack {
            keyframes: vec![k, k]
        }
        .validate());
    }
}
