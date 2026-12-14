use crate::{demo::Demo, KeyPress, Screen, SystemInfo};

const F1: u32 = 0x3b;
const F2: u32 = 0x3c;

/// An operation for the kernel to perform after releasing the screen.
#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    Continue,
    TriggerInterrupt,
}

enum View {
    Keyboard(Demo),
    System,
}

/// Switches between the keyboard demo and system information.
pub struct Monitor<'a> {
    view: View,
    system: SystemInfo<'a>,
}

impl<'a> Monitor<'a> {
    /// Starts on the keyboard view with the interrupt test disarmed.
    pub fn start(screen: &mut Screen<'_>, system: SystemInfo<'a>) -> Self {
        let view = View::Keyboard(Demo::start(screen));
        Self::navigation(screen);
        Self { view, system }
    }

    /// Sends a press to the active view or selects another view.
    pub fn press(&mut self, screen: &mut Screen<'_>, key: KeyPress) -> Action {
        match key.scancode {
            F1 => self.view = View::Keyboard(Demo::start(screen)),
            F2 => {
                self.system.draw(screen);
                self.view = View::System;
            }
            _ => {
                return match &mut self.view {
                    View::Keyboard(demo) => demo.press(screen, key),
                    View::System => Action::Continue,
                }
            }
        }
        Self::navigation(screen);
        Action::Continue
    }

    fn navigation(screen: &mut Screen<'_>) {
        screen.set_color([0x7d, 0xc6, 0xeb]);
        screen.center(24, "F1  Keyboard     F2  System");
        screen.set_color(crate::screen::GREEN);
    }
}
