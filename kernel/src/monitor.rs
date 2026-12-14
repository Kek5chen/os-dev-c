use crate::{
    console::{Console, Environment},
    demo::Demo,
    memory_map::MemoryMap,
    InterruptCounts, KeyPress, Keyboard, Screen, SystemInfo, Uptime,
};

const F1: u32 = 0x3b;
const F2: u32 = 0x3c;
const F3: u32 = 0x3d;
const F4: u32 = 0x3e;

/// An operation for the kernel to perform after releasing the screen.
#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    Continue,
    TriggerInterrupt,
}

enum View<'a> {
    Keyboard(Demo),
    System,
    Console,
    MemoryMap(MemoryMap<'a>),
}

/// Routes keyboard input to the selected screen.
pub struct Monitor<'a> {
    view: View<'a>,
    system: SystemInfo<'a>,
    console: Console,
    keyboard: Keyboard,
    uptime: Uptime,
    counts: InterruptCounts,
    pci: Option<fn(u32) -> u32>,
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
            uptime: Uptime::default(),
            counts: InterruptCounts::default(),
            pci: None,
        }
    }

    /// Supplies a reader for PCI configuration mechanism 1 addresses.
    pub fn connect_pci(&mut self, read: fn(u32) -> u32) {
        self.pci = Some(read);
    }

    /// Records a snapshot for the next system view refresh.
    pub fn record_interrupts(&mut self, counts: InterruptCounts) {
        self.counts = counts;
    }

    /// Returns the last elapsed second delivered to the monitor.
    pub fn uptime(&self) -> Uptime {
        self.uptime
    }

    /// Refreshes the time without repainting the rest of the system view.
    pub fn update_time(&mut self, screen: &mut Screen<'_>, now: Uptime) {
        self.uptime = now;
        if matches!(self.view, View::System) {
            self.draw_counters(screen);
        }
    }

    fn draw_counters(&self, screen: &mut Screen<'_>) {
        self.uptime.draw(screen);
        self.counts.draw(screen);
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
                self.draw_counters(screen);
                self.view = View::System;
            }
            F3 => {
                self.console.draw(screen);
                self.view = View::Console;
            }
            F4 => self.view = View::MemoryMap(MemoryMap::start(screen, self.system.regions)),
            _ => {
                match &mut self.view {
                    View::Keyboard(demo) => return demo.press(screen, key),
                    View::System => {}
                    View::Console => self.console.press(
                        screen,
                        key,
                        Environment {
                            system: &self.system,
                            display: screen.info,
                            uptime: self.uptime,
                            counts: self.counts,
                            pci: self.pci,
                        },
                    ),
                    View::MemoryMap(map) => map.press(screen, key.scancode),
                }
                return Action::Continue;
            }
        }
        Self::navigation(screen);
        Action::Continue
    }

    fn navigation(screen: &mut Screen<'_>) {
        screen.set_color(crate::screen::CYAN);
        screen.center(
            24,
            "F1  Keyboard     F2  System     F3  Console     F4  Memory",
        );
        screen.set_color(crate::screen::GREEN);
    }
}
