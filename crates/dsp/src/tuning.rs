//! Bounded Scala .scl interval text parser. No filesystem or external scale catalog.
//! Supports positive, strictly ascending ratio/integer/cents intervals and an explicit period.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TuningError {
    TooLarge,
    MissingDescription,
    InvalidCount,
    InvalidInterval,
    InvalidOrder,
    ExtraInterval,
}
#[derive(Debug, Clone)]
pub struct Tuning {
    degrees: [f64; 128],
    count: usize,
    period: f64,
    reference_note: u8,
    reference_hz: f64,
    key_map: [Option<u8>; 128],
    key_map_len: usize,
}
impl Default for Tuning {
    fn default() -> Self {
        let mut degrees = [0.0; 128];
        for (i, v) in degrees[..12].iter_mut().enumerate() {
            *v = i as f64 / 12.0;
        }
        Self {
            degrees,
            count: 12,
            period: 1.0,
            reference_note: 69,
            reference_hz: 440.,
            key_map: [None; 128],
            key_map_len: 0,
        }
    }
}
impl Tuning {
    pub fn parse_scala(text: &str) -> Result<Self, TuningError> {
        if text.len() > 65536 {
            return Err(TuningError::TooLarge);
        }
        let mut lines = text
            .lines()
            .map(|line| line.split('!').next().unwrap_or("").trim())
            .filter(|line| !line.is_empty());
        lines.next().ok_or(TuningError::MissingDescription)?;
        let count = lines
            .next()
            .and_then(|line| line.parse::<usize>().ok())
            .filter(|n| (1..=128).contains(n))
            .ok_or(TuningError::InvalidCount)?;
        let mut degrees = [0.0; 128];
        let mut previous = 0.0;
        for slot in degrees[1..count]
            .iter_mut()
            .map(Some)
            .chain(std::iter::once(None))
        {
            let token = lines
                .next()
                .and_then(|line| line.split_whitespace().next())
                .ok_or(TuningError::InvalidInterval)?;
            let value = if token.contains('.') {
                token
                    .parse::<f64>()
                    .map_err(|_| TuningError::InvalidInterval)?
                    / 1200.0
            } else {
                let (a, b) = token.split_once('/').unwrap_or((token, "1"));
                let a = a
                    .parse::<u64>()
                    .ok()
                    .filter(|&v| v > 0)
                    .ok_or(TuningError::InvalidInterval)?;
                let b = b
                    .parse::<u64>()
                    .ok()
                    .filter(|&v| v > 0)
                    .ok_or(TuningError::InvalidInterval)?;
                (a as f64 / b as f64).log2()
            };
            if !value.is_finite() || !(0.0..=4.0).contains(&value) {
                return Err(TuningError::InvalidInterval);
            }
            if value <= previous {
                return Err(TuningError::InvalidOrder);
            }
            if let Some(slot) = slot {
                *slot = value;
            }
            previous = value;
        }
        if lines.next().is_some() {
            return Err(TuningError::ExtraInterval);
        }
        Ok(Self {
            degrees,
            count,
            period: previous,
            reference_note: 69,
            reference_hz: 440.,
            key_map: [None; 128],
            key_map_len: 0,
        })
    }
    /// An original equal division of the octave, with no external scale data.
    pub fn equal_divisions(count: usize) -> Option<Self> {
        if !(1..=128).contains(&count) {
            return None;
        }
        let mut degrees = [0.0; 128];
        for (i, v) in degrees[..count].iter_mut().enumerate() {
            *v = i as f64 / count as f64;
        }
        Some(Self {
            degrees,
            count,
            period: 1.0,
            reference_note: 69,
            reference_hz: 440.,
            key_map: [None; 128],
            key_map_len: 0,
        })
    }
    /// Interpolate adjacent scale degrees in log-frequency space.
    pub fn fractional_cv(&self, note: f64) -> Option<f64> {
        if !note.is_finite() || !(0.0..=127.0).contains(&note) {
            return None;
        }
        let low = note.floor() as u8;
        let a = self.octave_cv(low)?;
        if note.fract() == 0. {
            return Some(a);
        }
        let b = self.octave_cv(low.saturating_add(1).min(127))?;
        Some(a + (b - a) * note.fract())
    }
    pub fn degrees(&self) -> usize {
        self.count
    }
    /// Explicit reference degree and absolute frequency. Default retains A4 = 440 Hz.
    pub fn set_reference(&mut self, note: u8, hz: f64) -> bool {
        if note >= 128 || !(220.0..=880.0).contains(&hz) {
            return false;
        }
        self.reference_note = note;
        self.reference_hz = hz;
        true
    }
    pub fn reference(&self) -> (u8, f64) {
        (self.reference_note, self.reference_hz)
    }
    pub fn preserve_reference(&mut self, old: &Self) {
        self.reference_note = old.reference_note;
        self.reference_hz = old.reference_hz;
    }
    /// First-party compact mapping, not the Scala KBM file format.
    /// Tokens are scale degree indices or x (unmapped), repeating per period.
    /// Reference slot must be mapped to degree zero. Empty text restores sequential mapping.
    pub fn set_key_map(&mut self, text: &str) -> bool {
        if text.len() > 1024 {
            return false;
        }
        let mut map = [None; 128];
        let mut len = 0;
        for token in text.split_ascii_whitespace() {
            if len >= map.len() {
                return false;
            }
            map[len] = if token == "x" {
                None
            } else {
                let Ok(degree) = token.parse::<u8>() else {
                    return false;
                };
                if usize::from(degree) >= self.count {
                    return false;
                }
                Some(degree)
            };
            len += 1;
        }
        if len > 0 && map[0] != Some(0) {
            return false;
        }
        self.key_map = map;
        self.key_map_len = len;
        true
    }
    /// Integer periods repeat above and below the reference; CV remains relative to 440 Hz.
    pub fn octave_cv(&self, note: u8) -> Option<f64> {
        if note >= 128 {
            return None;
        }
        let offset = i32::from(note) - i32::from(self.reference_note);
        let count = self.count as i32;
        if self.key_map_len > 0 {
            let span = self.key_map_len as i32;
            let degree = self.key_map[offset.rem_euclid(span) as usize]?;
            return Some(
                (self.reference_hz / 440.).log2()
                    + f64::from(offset.div_euclid(span)) * self.period
                    + self.degrees[usize::from(degree)],
            );
        }
        Some(
            (self.reference_hz / 440.).log2()
                + f64::from(offset.div_euclid(count)) * self.period
                + self.degrees[offset.rem_euclid(count) as usize],
        )
    }
    pub fn frequency(&self, note: u8) -> Option<f64> {
        self.octave_cv(note)
            .map(|cv| 440.0 * cv.exp2())
            .filter(|x| x.is_finite())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mixed_ratio_cents_and_negative_degrees() {
        let text = "! original synthetic fixture\nTest three degrees\n3\n200.0 ! cents comment\n3/2 ratio\n2\n";
        let tuning = Tuning::parse_scala(text).unwrap();
        assert_eq!(tuning.degrees(), 3);
        assert_eq!(tuning.frequency(69), Some(440.0));
        assert!((tuning.frequency(70).unwrap() - 440.0 * 2.0_f64.powf(1.0 / 6.0)).abs() < 1e-10);
        assert!((tuning.frequency(71).unwrap() - 660.0).abs() < 1e-10);
        assert_eq!(tuning.frequency(72), Some(880.0));
        assert_eq!(tuning.frequency(66), Some(220.0));
        assert!((tuning.frequency(68).unwrap() - 330.0).abs() < 1e-10);
    }
    #[test]
    fn fractional_degrees_interpolate_actual_intervals_and_wrap() {
        let t = Tuning::parse_scala("Synthetic\n3\n200.0\n3/2\n2").unwrap();
        for x in [0.0_f64, 12.5, 68.5, 69.5, 70.5, 71.5, 127.] {
            let a = t.octave_cv(x.floor() as u8).unwrap();
            let b = t.octave_cv((x.ceil() as u8).min(127)).unwrap();
            assert!((t.fractional_cv(x).unwrap() - (a + b) * 0.5).abs() < 1e-12);
        }
        assert_eq!(t.fractional_cv(f64::NAN), None);
        assert_eq!(t.fractional_cv(-0.01), None);
        assert_eq!(t.fractional_cv(127.01), None);
        assert!(Tuning::equal_divisions(0).is_none());
        assert!(Tuning::equal_divisions(129).is_none());
        let t = Tuning::equal_divisions(19).unwrap();
        assert_eq!(t.degrees(), 19);
        assert!((t.fractional_cv(69.5).unwrap() - 0.5 / 19.).abs() < 1e-12);
    }
    #[test]
    fn invalid_scale_is_rejected_and_default_is_equal_temperament() {
        for input in [
            "",
            "desc\n0",
            "desc\n129",
            "desc\n2\n3/2\n",
            "desc\n1\n0/1",
            "desc\n1\n2/0",
            "desc\n2\n2\n3/2",
            "desc\n1\nNaN.0",
            "desc\n1\n2\n3/2",
        ] {
            assert!(Tuning::parse_scala(input).is_err());
        }
        let t = Tuning::default();
        assert_eq!(t.frequency(69), Some(440.0));
        assert_eq!(t.frequency(57), Some(220.0));
        assert_eq!(t.frequency(81), Some(880.0));
        assert_eq!(t.frequency(128), None);
    }
}

#[cfg(test)]
mod reference_tests {
    use super::*;
    #[test]
    fn explicit_reference_is_exact_and_invalid_edits_are_atomic() {
        let mut t = Tuning::parse_scala("Fixture\n2\n700.0\n2").unwrap();
        assert!(t.set_reference(60, 330.));
        assert!((t.frequency(60).unwrap() - 330.).abs() < 1e-10);
        assert!((t.frequency(62).unwrap() - 660.).abs() < 1e-10);
        assert!((t.frequency(58).unwrap() - 165.).abs() < 1e-10);
        assert!(!t.set_reference(128, 440.));
        assert!(!t.set_reference(60, 0.));
        assert!(!t.set_reference(60, f64::NAN));
        assert_eq!(t.reference(), (60, 330.));
        let mut equal = Tuning::equal_divisions(12).unwrap();
        equal.preserve_reference(&t);
        assert!((equal.frequency(72).unwrap() - 660.).abs() < 1e-10);
    }
}

#[cfg(test)]
mod key_map_tests {
    use super::*;
    #[test]
    fn sparse_periodic_key_mapping_never_falls_back_to_audible_reference() {
        let mut t = Tuning::parse_scala("Fixture\n3\n200.0\n700.0\n2").unwrap();
        assert!(t.set_key_map("0 x 2"));
        assert_eq!(t.octave_cv(69), Some(0.));
        assert_eq!(t.octave_cv(70), None);
        assert!((t.octave_cv(71).unwrap() - 7. / 12.).abs() < 1e-12);
        assert_eq!(t.octave_cv(72), Some(1.));
        assert_eq!(t.octave_cv(68).unwrap(), 7. / 12. - 1.);
        assert_eq!(t.fractional_cv(69.), Some(0.));
        assert_eq!(t.fractional_cv(69.5), None);
        assert_eq!(t.fractional_cv(70.), None);
        for bad in ["x 0", "0 3", "0 -1", "0 q", "0 X"] {
            assert!(!t.set_key_map(bad));
            assert_eq!(t.octave_cv(70), None);
        }
        assert!(!t.set_key_map(&"0 ".repeat(129)));
        assert!(!t.set_key_map(&" ".repeat(1025)));
        assert!(t.set_key_map(""));
        assert!(t.octave_cv(70).is_some());
    }
}
