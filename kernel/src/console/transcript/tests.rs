use super::*;
use crate::{InterruptCounts, SystemInfo, Uptime};
use bootloader_api::info::{FrameBufferInfo, PixelFormat};

fn display_info() -> FrameBufferInfo {
    FrameBufferInfo {
        width: 640,
        height: 200,
        stride: 640,
        byte_len: 640 * 200 * 3,
        bytes_per_pixel: 3,
        pixel_format: PixelFormat::Bgr,
    }
}

fn run(output: &mut Transcript, command: &str) {
    let system = SystemInfo {
        processor: Some("Test CPU"),
        regions: &[],
        kernel_bytes: 0,
    };
    let display = display_info();
    output.execute(
        command,
        Environment {
            system: &system,
            display,
            uptime: Uptime::from_ticks(21),
            counts: InterruptCounts {
                timer: 21,
                keyboard: 37,
            },
            pci: None,
        },
    );
}

#[test]
fn commands_read_the_boot_environment() {
    let mut output = Transcript::default();
    run(&mut output, "cpu");
    run(&mut output, "mem");
    run(&mut output, "video");
    run(&mut output, "uptime");
    run(&mut output, "irqs");
    assert_eq!(
        output.visible_line(9).unwrap().text.as_str(),
        "Timer IRQs 21   Keyboard IRQs 37"
    );
    assert_eq!(output.visible_line(7).unwrap().text.as_str(), "00:00:01");
    assert_eq!(output.visible_line(1).unwrap().text.as_str(), "Test CPU");
    assert_eq!(
        output.visible_line(3).unwrap().text.as_str(),
        "0 KiB usable, 0 KiB in the largest region"
    );
    assert_eq!(
        output.visible_line(5).unwrap().text.as_str(),
        "640 x 200 pixels, Bgr, 24 bits per pixel"
    );
}

#[test]
fn wrapping_and_scrolling_keep_the_newest_complete_rows() {
    let mut output = Transcript::default();
    output.line(format_args!("{:>width$}", "x", width = WIDTH + 1));
    assert_eq!(output.visible_line(0).unwrap().text.len(), WIDTH);
    assert_eq!(output.visible_line(1).unwrap().text.as_str(), "x");
    for index in 0..=ROWS {
        output.line(format_args!("{index}"));
    }
    assert_eq!(output.visible_rows(), ROWS);
    assert_eq!(output.visible_line(0).unwrap().text.as_str(), "1");
    assert_eq!(
        output.visible_line(ROWS - 1).unwrap().text.as_str(),
        ROWS.to_string()
    );
}

#[test]
fn clear_requires_an_exact_command() {
    let mut output = Transcript::default();
    run(&mut output, "   echo  a   b  ");
    run(&mut output, "clear all");
    run(&mut output, "clearer");
    assert_eq!(output.visible_line(1).unwrap().text.as_str(), "a   b");
    assert_eq!(
        output.visible_line(3).unwrap().text.as_str(),
        "clear takes no arguments"
    );
    assert!(output
        .visible_line(5)
        .unwrap()
        .text
        .starts_with("Unknown command"));
    run(&mut output, "  clear ");
    assert!(output.lines.is_empty());
}

#[test]
fn scrollback_wraps_and_clear_restarts_the_buffer() {
    let mut output = Transcript::default();
    let display = display_info();
    let mut pixels = vec![0; display.byte_len];
    let mut screen = Screen::new(display, &mut pixels).unwrap();
    for index in 0..(2 * CAPACITY + 7) {
        output.line(format_args!("{index}"));
    }
    let first = CAPACITY + 7;
    for page in (0..CAPACITY / ROWS).rev() {
        for row in 0..ROWS {
            assert_eq!(
                output.visible_line(row).unwrap().text.as_str(),
                (first + page * ROWS + row).to_string()
            );
        }
        output.scroll(&mut screen, scan::PAGE_UP);
    }
    assert_eq!(output.first_visible(), 0);
    output.scroll(&mut screen, scan::PAGE_DOWN);
    assert_eq!(output.first_visible(), ROWS);
    run(&mut output, "echo newest");
    assert_eq!(
        output.visible_line(ROWS - 1).unwrap().text.as_str(),
        "newest"
    );
    run(&mut output, "clear");
    output.scroll(&mut screen, scan::PAGE_UP);
    assert_eq!(output.visible_rows(), 0);
    run(&mut output, "echo first");
    assert_eq!(output.visible_line(1).unwrap().text.as_str(), "first");
}
