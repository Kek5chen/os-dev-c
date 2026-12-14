use crate::{Action, KeyPress, Screen};

pub(crate) struct Demo {
    armed: bool,
}

impl Demo {
    pub(crate) fn start(screen: &mut Screen<'_>) -> Self {
        screen.clear();
        screen.center(12, "Welcome to NUL-7");
        screen.print(5, 3, format_args!("a  Arm test"));
        screen.print(5, 4, format_args!("b  Trigger interrupt"));
        screen.print(34, 14, format_args!("Scancode   0"));
        screen.print(34, 15, format_args!("Keycode    0"));
        screen.print(34, 16, format_args!("Character"));
        Self { armed: false }
    }

    pub(crate) fn press(&mut self, screen: &mut Screen<'_>, key: KeyPress) -> Action {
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
