use crate::{console::Console, demo::Demo, KeyPress, Keyboard, Screen, SystemInfo};

const F1: u32 = 0x3b;
const F2: u32 = 0x3c;
const F3: u32 = 0x3d;

/// An operation for the kernel to perform after releasing the screen.
#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    Continue,
    TriggerInterrupt,
}

enum View {
    Keyboard(Demo),
    System,
    Console,
}

/// Routes keyboard input to the selected screen.
pub struct Monitor<'a> {
    view: View,
    system: SystemInfo<'a>,
    console: Console,
    keyboard: Keyboard,
}

impl<'a> Monitor<'a> {
    /// Starts on the keyboard view with the interrupt test disarmed.
    pub fn start(screen: &mut Screen<'_>, system: SystemInfo<'a>) -> Self {
        let view = View::Keyboard(Demo::start(screen));
        Self::navigation(screen);
        Self {
            view,
            system,
            console: Console::default(),
            keyboard: Keyboard::default(),
        }
    }

    /// Keeps modifier state across views and applies it to console text only.
    pub fn decode(&mut self, byte: u8) -> Option<KeyPress> {
        match self.view {
            View::Console => self.keyboard.feed_text(byte),
            _ => self.keyboard.feed(byte),
        }
    }

    /// Sends a press to the active view or selects another view.
    pub fn press(&mut self, screen: &mut Screen<'_>, key: KeyPress) -> Action {
        match key.scancode {
            F1 => self.view = View::Keyboard(Demo::start(screen)),
            F2 => {
                self.system.draw(screen);
                self.view = View::System;
            }
            F3 => {
                self.console.draw(screen);
                self.view = View::Console;
            }
            _ => {
                return match &mut self.view {
                    View::Keyboard(demo) => demo.press(screen, key),
                    View::System => Action::Continue,
                    View::Console => {
                        self.console.press(screen, key, &self.system);
                        Action::Continue
                    }
                }
            }
        }
        Self::navigation(screen);
        Action::Continue
    }

    fn navigation(screen: &mut Screen<'_>) {
        screen.set_color(crate::screen::CYAN);
        screen.center(24, "F1  Keyboard     F2  System     F3  Console");
        screen.set_color(crate::screen::GREEN);
    }
}
