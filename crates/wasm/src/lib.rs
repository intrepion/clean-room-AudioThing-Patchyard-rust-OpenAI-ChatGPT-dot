use signalweft_dsp::Voice;
use std::cell::RefCell;

thread_local! {
    static VOICE: RefCell<Option<Voice>> = const { RefCell::new(None) };
}
#[unsafe(no_mangle)]
pub extern "C" fn initialize(rate: u32) -> u32 {
    VOICE.with(|v| {
        *v.borrow_mut() = Voice::new(rate);
        u32::from(v.borrow().is_some())
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn frequency(hz: f64) -> u32 {
    VOICE.with(|v| u32::from(v.borrow_mut().as_mut().is_some_and(|v| v.set_frequency(hz))))
}
#[unsafe(no_mangle)]
pub extern "C" fn level(gain: f64) -> u32 {
    VOICE.with(|v| u32::from(v.borrow_mut().as_mut().is_some_and(|v| v.set_gain(gain))))
}
#[unsafe(no_mangle)]
pub extern "C" fn sample() -> f32 {
    VOICE.with(|v| v.borrow_mut().as_mut().map_or(0.0, Voice::sample))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lifecycle() {
        assert_eq!(sample(), 0.0);
        assert_eq!(frequency(440.0), 0);
        assert_eq!(level(0.1), 0);
        assert_eq!(initialize(1), 0);
        assert_eq!(initialize(48000), 1);
        assert_eq!(frequency(440.0), 1);
        assert_eq!(level(0.1), 1);
        assert_eq!(level(1.0), 0);
        assert!((0..256).any(|_| sample() > 0.001));
        assert_eq!(initialize(1), 0);
        assert_eq!(sample(), 0.0);
    }
}
