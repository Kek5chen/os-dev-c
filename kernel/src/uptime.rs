use crate::Screen;
use core::fmt;

const PIT_HZ: u64 = 1_193_182;
const TICKS_PER_SECOND: u64 = 20;

/// Whole seconds measured by the programmable interval timer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Uptime(u64);

impl Uptime {
    /// Channel zero reload value for roughly 20 interrupts per second.
    pub const DIVISOR: u16 = (PIT_HZ / TICKS_PER_SECOND) as u16;

    /// Converts interrupt counts using the actual programmed period.
    pub fn from_ticks(ticks: u64) -> Self {
        let cycles = u128::from(ticks) * u128::from(Self::DIVISOR);
        Self((cycles / u128::from(PIT_HZ)) as u64)
    }

    pub(crate) fn draw(self, screen: &mut Screen<'_>) {
        screen.print(24, 19, format_args!("{self}"));
    }
}

impl fmt::Display for Uptime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let hours = self.0 / 3600;
        let minutes = self.0 / 60 % 60;
        let seconds = self.0 % 60;
        write!(f, "{hours:02}:{minutes:02}:{seconds:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uses_actual_pit_period_without_overflow() {
        let ticks = PIT_HZ.div_ceil(u64::from(Uptime::DIVISOR));
        assert_eq!(Uptime::from_ticks(ticks - 1), Uptime(0));
        assert_eq!(Uptime::from_ticks(ticks), Uptime(1));
        assert_eq!(
            Uptime::from_ticks(PIT_HZ),
            Uptime(u64::from(Uptime::DIVISOR))
        );
        assert_eq!(
            Uptime::from_ticks(u64::MAX).0,
            (u128::from(u64::MAX) * 59659 / 1193182) as u64
        );
    }

    #[test]
    fn hours_do_not_wrap_at_midnight() {
        assert_eq!(Uptime(0).to_string(), "00:00:00");
        assert_eq!(Uptime(3599).to_string(), "00:59:59");
        assert_eq!(Uptime(3600).to_string(), "01:00:00");
        assert_eq!(Uptime(90061).to_string(), "25:01:01");
    }
}
