mod pci;

use super::{Environment, LEFT, PROMPT, WIDTH};
use crate::{keyboard::scan, Screen};
use arrayvec::{ArrayString, ArrayVec};
use core::fmt::{self, Write};

const TOP: usize = 4;
const ROWS: usize = super::INPUT_ROW - TOP - 1;
const CAPACITY: usize = 4 * ROWS;

#[derive(Default)]
struct Line {
    text: ArrayString<WIDTH>,
    command: bool,
}

#[derive(Default)]
pub(super) struct Transcript {
    lines: ArrayVec<Line, CAPACITY>,
    oldest: usize,
    rows_above_bottom: usize,
}

impl Transcript {
    pub(super) fn execute(&mut self, input: &str, environment: Environment<'_>) {
        let Environment {
            system,
            display,
            uptime,
            pci,
        } = environment;
        let input = input.trim();
        self.rows_above_bottom = 0;
        self.new_line().command = true;
        self.write_str(input).expect("input fits after the prompt");
        let (command, args) = input.split_once(' ').unwrap_or((input, ""));
        match (command, args.trim_start()) {
            ("help", "") => {
                self.line(format_args!(
                    "cpu    Processor name       mem    Usable RAM at boot"
                ));
                self.line(format_args!(
                    "echo   Print text           video  Framebuffer details"
                ));
                self.line(format_args!(
                    "clear  Clear the console    help   Show commands"
                ));
                self.line(format_args!(
                    "uptime Elapsed kernel time  pci    List PCI devices"
                ));
            }
            ("clear", "") => {
                self.lines.clear();
                self.oldest = 0;
            }
            ("pci", args) => self.pci(args, pci),
            ("echo", text) => self.line(format_args!("{text}")),
            ("cpu", "") => self.line(format_args!(
                "{}",
                system.processor.unwrap_or("No CPU brand string")
            )),
            ("uptime", "") => self.line(format_args!("{uptime}")),
            ("mem", "") => {
                let memory = system.usable_memory();
                self.line(format_args!(
                    "{} KiB usable, {} KiB in the largest region",
                    memory.total_bytes / 1024,
                    memory.largest_bytes / 1024
                ));
            }
            ("video", "") => self.line(format_args!(
                "{} x {} pixels, {:?}, {} bits per pixel",
                display.width,
                display.height,
                display.pixel_format,
                display.bytes_per_pixel * 8
            )),
            ("help" | "clear" | "cpu" | "mem" | "video" | "uptime", _) => {
                self.line(format_args!("{command} takes no arguments"))
            }
            _ => self.line(format_args!("Unknown command. Type help to list commands.")),
        }
    }

    fn line(&mut self, text: fmt::Arguments<'_>) {
        self.new_line();
        self.write_fmt(text).expect("transcript wraps long lines");
    }

    fn new_line(&mut self) -> &mut Line {
        if self.lines.is_full() {
            let slot = self.oldest;
            self.oldest = (slot + 1) % CAPACITY;
            self.lines[slot] = Line::default();
            &mut self.lines[slot]
        } else {
            self.lines.push(Line::default());
            self.lines.last_mut().expect("just started a line")
        }
    }

    pub(super) fn scroll(&mut self, screen: &mut Screen<'_>, scancode: u32) {
        let before = self.rows_above_bottom;
        self.rows_above_bottom = match scancode {
            scan::PAGE_UP => (before + ROWS).min(self.lines.len().saturating_sub(ROWS)),
            scan::PAGE_DOWN => before.saturating_sub(ROWS),
            _ => return,
        };
        if self.rows_above_bottom != before {
            self.draw(screen, ROWS);
        }
    }

    fn first_visible(&self) -> usize {
        self.lines.len().saturating_sub(ROWS) - self.rows_above_bottom
    }

    fn visible_line(&self, row: usize) -> Option<&Line> {
        let index = self.first_visible() + row;
        if index >= self.lines.len() {
            return None;
        }
        Some(&self.lines[(self.oldest + index) % CAPACITY])
    }

    pub(super) fn draw(&self, screen: &mut Screen<'_>, previous_rows: usize) {
        if self.lines.len() > ROWS {
            let first = self.first_visible() + 1;
            let last = first + ROWS - 1;
            screen.print(
                23,
                2,
                format_args!("PgUp / PgDn   {first:>2}-{last} of {}", self.lines.len()),
            );
        } else if previous_rows == ROWS {
            screen.print(23, 2, format_args!("{:25}", ""));
        }
        let start = if self.lines.len() > ROWS || self.lines.is_empty() {
            0
        } else {
            previous_rows
        };
        for row in start..previous_rows.max(self.visible_rows()) {
            let line = self.visible_line(row);
            let text = line.map_or("", |line| line.text.as_str());
            let mut column = LEFT;
            if line.is_some_and(|line| line.command) {
                screen.prompt(TOP + row);
                column += PROMPT.len();
            }
            let width = if row < previous_rows {
                LEFT + WIDTH - column
            } else {
                0
            };
            screen.print(column, TOP + row, format_args!("{text:<width$}"));
        }
    }

    pub(super) fn visible_rows(&self) -> usize {
        self.lines.len().min(ROWS)
    }
}

impl Write for Transcript {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        let mut line = if self.lines.is_empty() {
            self.new_line()
        } else {
            let last = (self.oldest + self.lines.len() - 1) % CAPACITY;
            &mut self.lines[last]
        };
        for ch in text.chars() {
            if line.text.try_push(ch).is_err() {
                line = self.new_line();
                line.text.push(ch);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
