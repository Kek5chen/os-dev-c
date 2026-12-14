use crate::{KeyPress, Screen};

/// The keyboard readout and its two-step interrupt test.
pub struct Demo {
    armed: bool,
}

/// An operation for the kernel to perform after releasing the screen.
#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    Continue,
    TriggerInterrupt,
}

impl Demo {
    /// Starts with the interrupt test disarmed and the keyboard fields cleared.
    pub fn start(screen: &mut Screen<'_>) -> Self {
        screen.clear();
        screen.center(12, "Welcome to KXOS");
        screen.print(5, 3, format_args!("a  Arm test"));
        screen.print(5, 4, format_args!("b  Trigger interrupt"));
        screen.print(34, 14, format_args!("Scancode   0"));
        screen.print(34, 15, format_args!("Keycode    0"));
        screen.print(34, 16, format_args!("Character"));
        Self { armed: false }
    }

    /// Updates the readout or requests the armed interrupt test.
    pub fn press(&mut self, screen: &mut Screen<'_>, key: KeyPress) -> Action {
        match key.keycode {
            b'a' => {
                self.armed = true;
                screen.print(5, 22, format_args!("Test armed"));
            }
            b'b' if self.armed => return Action::TriggerInterrupt,
            _ => {}
        }
        if key.scancode <= 0x7f {
            screen.print(45, 14, format_args!("{:<8}", key.scancode));
        } else {
            screen.print(45, 14, format_args!("{:<#8X}", key.scancode));
        }
        screen.print(45, 15, format_args!("{:<3}", key.keycode));
        screen.print(45, 16, format_args!("{}", char::from(key.keycode)));
        Action::Continue
    }
}
