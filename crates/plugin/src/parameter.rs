//! Stable first-party host parameter contract, independent of any plugin ABI.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParameterDescriptor {
    pub id: u32,
    pub name: &'static str,
    pub module: &'static str,
    pub min: f64,
    pub max: f64,
    pub default: f64,
    pub automatable: bool,
    pub requires_process: bool,
}
pub const PARAMETERS: &[ParameterDescriptor] = &[ParameterDescriptor {
    id: crate::GAIN_ID,
    name: "Output gain",
    module: "",
    min: 0.,
    max: crate::MAX_GAIN,
    default: 0.,
    automatable: true,
    requires_process: true,
}];
pub fn descriptor(id: u32) -> Option<&'static ParameterDescriptor> {
    PARAMETERS.iter().find(|p| p.id == id)
}
impl ParameterDescriptor {
    pub fn accepts(self, value: f64) -> bool {
        value.is_finite() && (self.min..=self.max).contains(&value)
    }
    /// A bounded, round-trip decimal representation; no units or locale dependency.
    pub fn format(self, value: f64) -> Option<String> {
        self.accepts(value).then(|| {
            if value != 0. && value.abs() < 1e-6 {
                format!("{value:e}")
            } else {
                value.to_string()
            }
        })
    }
    pub fn parse(self, text: &str) -> Option<f64> {
        if text.len() > 64 {
            return None;
        }
        let value = text.trim().parse::<f64>().ok()?;
        self.accepts(value).then_some(value)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stable_descriptor_and_round_trip_for_all_gain_magnitudes() {
        let p = descriptor(1).unwrap();
        assert_eq!(
            (
                p.name,
                p.module,
                p.min,
                p.max,
                p.default,
                p.automatable,
                p.requires_process
            ),
            ("Output gain", "", 0., 0.2, 0., true, true)
        );
        assert_eq!(PARAMETERS.len(), 1);
        assert!(descriptor(0).is_none());
        for value in [
            0.,
            -0.,
            0.12345678901234567,
            0.2,
            1e-7,
            f64::MIN_POSITIVE,
            f64::from_bits(1),
        ] {
            let text = p.format(value).unwrap();
            assert!(text.len() < 64);
            assert_eq!(p.parse(&text).unwrap().to_bits(), value.to_bits());
        }
        for value in [-0.0001, 0.200001, f64::NAN, f64::INFINITY] {
            assert!(!p.accepts(value));
            assert!(p.format(value).is_none());
        }
        for text in ["nan", "inf", "0.21", "-1", "1 dB", "", "0.1.0"] {
            assert!(p.parse(text).is_none());
        }
        assert!(p.parse(&"0".repeat(65)).is_none());
        assert_eq!(p.parse(" 0.125 "), Some(0.125));
    }
}
