use crate::screen::{Screen, RED};
use core::fmt;

/// A kernel failure and its halt status.
pub struct PanicReport<T>(pub T);

impl<T: fmt::Display> PanicReport<T> {
    /// Shows the failure in the first two rows.
    pub fn draw(&self, screen: &mut Screen<'_>) {
        screen.set_color(RED);
        screen.print(0, 0, format_args!("Kernel panic: {}", self.0));
        screen.print(0, 1, format_args!("System halted"));
    }
}
