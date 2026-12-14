use super::{LEFT, PROMPT, WIDTH};
use crate::{Screen, SystemInfo, Uptime};
use arrayvec::{ArrayString, ArrayVec};
use bootloader_api::info::FrameBufferInfo;
use core::fmt::{self, Write};

const TOP: usize = 4;
const ROWS: usize = super::INPUT_ROW - TOP - 1;
#[derive(Default)]
struct Line {
    text: ArrayString<WIDTH>,
    command: bool,
}

#[derive(Default)]
pub(super) struct Transcript {
    lines: ArrayVec<Line, ROWS>,
}

impl Transcript {
    pub(super) fn execute(
        &mut self,
        input: &str,
        system: &SystemInfo<'_>,
        display: FrameBufferInfo,
        uptime: Uptime,
    ) {
        let input = input.trim();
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
                self.line(format_args!("uptime Elapsed kernel time"));
            }
            ("clear", "") => self.lines.clear(),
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
            self.lines.remove(0);
        }
        self.lines.push(Line::default());
        self.lines.last_mut().expect("just started a line")
    }

    pub(super) fn draw(&self, screen: &mut Screen<'_>, previous_rows: usize) {
        let start = if self.lines.is_full() || self.lines.is_empty() {
            0
        } else {
            previous_rows
        };
        for row in start..previous_rows.max(self.lines.len()) {
            let line = self.lines.get(row);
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

    pub(super) fn len(&self) -> usize {
        self.lines.len()
    }
}

impl Write for Transcript {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        for ch in text.chars() {
            if self
                .lines
                .last_mut()
                .is_some_and(|line| line.text.try_push(ch).is_ok())
            {
                continue;
            }
            self.new_line().text.push(ch);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bootloader_api::info::PixelFormat;

    fn run(output: &mut Transcript, command: &str) {
        let system = SystemInfo {
            processor: Some("Test CPU"),
            regions: &[],
            kernel_bytes: 0,
        };
        let display = FrameBufferInfo {
            width: 640,
            height: 200,
            stride: 640,
            byte_len: 640 * 200 * 3,
            bytes_per_pixel: 3,
            pixel_format: PixelFormat::Bgr,
        };
        output.execute(command, &system, display, Uptime::from_ticks(21));
    }

    #[test]
    fn commands_read_the_boot_environment() {
        let mut output = Transcript::default();
        run(&mut output, "cpu");
        run(&mut output, "mem");
        run(&mut output, "video");
        run(&mut output, "uptime");
        assert_eq!(output.lines[7].text.as_str(), "00:00:01");
        assert_eq!(output.lines[1].text.as_str(), "Test CPU");
        assert_eq!(
            output.lines[3].text.as_str(),
            "0 KiB usable, 0 KiB in the largest region"
        );
        assert_eq!(
            output.lines[5].text.as_str(),
            "640 x 200 pixels, Bgr, 24 bits per pixel"
        );
    }

    #[test]
    fn wrapping_and_scrolling_keep_the_newest_complete_rows() {
        let mut output = Transcript::default();
        output.line(format_args!("{:>width$}", "x", width = WIDTH + 1));
        assert_eq!(output.lines[0].text.len(), WIDTH);
        assert_eq!(output.lines[1].text.as_str(), "x");
        for index in 0..=ROWS {
            output.line(format_args!("{index}"));
        }
        assert_eq!(output.len(), ROWS);
        assert_eq!(output.lines[0].text.as_str(), "1");
        assert_eq!(output.lines[ROWS - 1].text.as_str(), ROWS.to_string());
    }

    #[test]
    fn clear_requires_an_exact_command() {
        let mut output = Transcript::default();
        run(&mut output, "   echo  a   b  ");
        run(&mut output, "clear all");
        run(&mut output, "clearer");
        assert_eq!(output.lines[1].text.as_str(), "a   b");
        assert_eq!(output.lines[3].text.as_str(), "clear takes no arguments");
        assert!(output.lines[5].text.starts_with("Unknown command"));
        run(&mut output, "  clear ");
        assert!(output.lines.is_empty());
    }
}
