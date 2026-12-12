//! First-order forward-mode automatic differentiation using dual numbers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Dual {
    pub value: f64,
    pub derivative: f64,
}
impl Dual {
    pub fn new(value: f64, derivative: f64) -> Option<Self> {
        (value.is_finite() && derivative.is_finite()).then_some(Self { value, derivative })
    }
    pub fn variable(value: f64) -> Option<Self> {
        Self::new(value, 1.0)
    }
    pub fn constant(value: f64) -> Option<Self> {
        Self::new(value, 0.0)
    }
    pub fn exp(self) -> Self {
        let v = self.value.exp();
        Self {
            value: v,
            derivative: v * self.derivative,
        }
    }
    pub fn ln(self) -> Option<Self> {
        if self.value <= 0.0 || !self.value.is_finite() {
            None
        } else {
            Some(Self {
                value: self.value.ln(),
                derivative: self.derivative / self.value,
            })
        }
    }
    pub fn sin(self) -> Self {
        Self {
            value: self.value.sin(),
            derivative: self.value.cos() * self.derivative,
        }
    }
    pub fn cos(self) -> Self {
        Self {
            value: self.value.cos(),
            derivative: -self.value.sin() * self.derivative,
        }
    }
    pub fn sqrt(self) -> Option<Self> {
        if self.value < 0.0 || !self.value.is_finite() {
            return None;
        }
        let v = self.value.sqrt();
        if v == 0.0 && self.derivative != 0.0 {
            return None;
        }
        Some(Self {
            value: v,
            derivative: if v == 0.0 {
                0.0
            } else {
                self.derivative / (2.0 * v)
            },
        })
    }
    pub fn powf(self, p: f64) -> Option<Self> {
        if !p.is_finite()
            || (self.value < 0.0 && p.fract() != 0.0)
            || (self.value == 0.0 && p < 1.0)
        {
            return None;
        }
        let v = self.value.powf(p);
        let d = if p == 0.0 {
            0.0
        } else {
            p * self.value.powf(p - 1.0) * self.derivative
        };
        Self::new(v, d)
    }
}
impl core::ops::Add for Dual {
    type Output = Self;
    fn add(self, r: Self) -> Self {
        Self {
            value: self.value + r.value,
            derivative: self.derivative + r.derivative,
        }
    }
}
impl core::ops::Sub for Dual {
    type Output = Self;
    fn sub(self, r: Self) -> Self {
        Self {
            value: self.value - r.value,
            derivative: self.derivative - r.derivative,
        }
    }
}
impl core::ops::Mul for Dual {
    type Output = Self;
    fn mul(self, r: Self) -> Self {
        Self {
            value: self.value * r.value,
            derivative: self.derivative * r.value + self.value * r.derivative,
        }
    }
}
impl core::ops::Div for Dual {
    type Output = Self;
    fn div(self, r: Self) -> Self {
        Self {
            value: self.value / r.value,
            derivative: (self.derivative * r.value - self.value * r.derivative)
                / (r.value * r.value),
        }
    }
}
impl core::ops::Neg for Dual {
    type Output = Self;
    fn neg(self) -> Self {
        Self {
            value: -self.value,
            derivative: -self.derivative,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn differentiates_composite_function() {
        let x = Dual::variable(2.0).unwrap();
        let y = (x * x + x).sin();
        let expected = (x.value * x.value + x.value).cos() * (2.0 * x.value + 1.0);
        assert!((y.derivative - expected).abs() < 1e-12);
    }
    #[test]
    fn rejects_invalid_log_domain() {
        assert!(Dual::variable(-1.0).unwrap().ln().is_none());
    }
}
