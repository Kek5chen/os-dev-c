use super::*;
use crate::{demo::Demo, Action, Keyboard, PanicReport};

fn layout(pixel_format: PixelFormat, bytes_per_pixel: usize) -> FrameBufferInfo {
    FrameBufferInfo {
        width: 640,
        height: 200,
        stride: 648,
        byte_len: 648 * 200 * bytes_per_pixel,
        pixel_format,
        bytes_per_pixel,
    }
}

impl Screen<'_> {
    fn assert_text(&self, x_pixels: usize, row: usize, text: &str, color: [u8; 3]) {
        for (index, byte) in text.bytes().enumerate() {
            for (dy, bits) in BASIC_LEGACY[usize::from(byte)].iter().enumerate() {
                let start = (row * 8 + dy) * self.info.stride + x_pixels + index * 8;
                for dx in 0..8 {
                    let offset = (start + dx) * self.info.bytes_per_pixel;
                    let expected = if bits & (1 << dx) == 0 { [0; 3] } else { color };
                    assert_eq!(&self.buffer[offset..offset + 3], expected);
                }
            }
        }
    }
}

#[test]
fn title_is_centered_between_cells() {
    let info = layout(PixelFormat::Rgb, 4);
    let mut buffer = vec![0xff; info.byte_len];
    let mut screen = Screen::new(info, &mut buffer).unwrap();
    Demo::start(&mut screen);
    screen.assert_text(260, 12, "Welcome to KXOS", GREEN);
    screen.assert_text(34 * 8, 14, "Scancode   0  ", GREEN);
}

#[test]
fn shorter_values_erase_previous_digits() {
    let info = layout(PixelFormat::Rgb, 4);
    let mut buffer = vec![0xff; info.byte_len];
    let mut screen = Screen::new(info, &mut buffer).unwrap();
    let mut demo = Demo::start(&mut screen);
    let mut keyboard = Keyboard::default();
    demo.press(&mut screen, keyboard.feed(21).unwrap());
    screen.assert_text(45 * 8, 15, "121", GREEN);
    screen.assert_text(45 * 8, 16, "y", GREEN);
    demo.press(&mut screen, keyboard.feed(127).unwrap());
    screen.assert_text(45 * 8, 14, "127", GREEN);
    screen.assert_text(45 * 8, 15, "0  ", GREEN);
    screen.assert_text(45 * 8, 16, " ", GREEN);
    assert_eq!(keyboard.feed(0xe0), None);
    demo.press(&mut screen, keyboard.feed(0x35).unwrap());
    screen.assert_text(45 * 8, 14, "0xE035  ", GREEN);
    demo.press(&mut screen, keyboard.feed(2).unwrap());
    screen.assert_text(45 * 8, 14, "2       ", GREEN);
}

#[test]
fn interrupt_requires_arming() {
    let info = layout(PixelFormat::Bgr, 3);
    let mut buffer = vec![0; info.byte_len];
    let mut screen = Screen::new(info, &mut buffer).unwrap();
    let mut demo = Demo::start(&mut screen);
    let mut keyboard = Keyboard::default();
    for byte in [0x30, 0x1e, 0x1e] {
        assert_eq!(
            demo.press(&mut screen, keyboard.feed(byte).unwrap()),
            Action::Continue
        );
    }
    assert_eq!(
        demo.press(&mut screen, keyboard.feed(0x30).unwrap()),
        Action::TriggerInterrupt
    );
}

#[test]
fn panic_is_red_and_preserves_the_readout() {
    for (format, red) in [
        (PixelFormat::Bgr, [0x55, 0x55, 0xff]),
        (PixelFormat::Rgb, RED),
    ] {
        let info = layout(format, 3);
        let mut buffer = vec![0; info.byte_len];
        let mut screen = Screen::new(info, &mut buffer).unwrap();
        let mut demo = Demo::start(&mut screen);
        demo.press(&mut screen, Keyboard::default().feed(30).unwrap());
        PanicReport("Divide error").draw(&mut screen);
        screen.assert_text(0, 0, "Kernel panic: Divide error", red);
        screen.assert_text(0, 1, "System halted", red);
        screen.assert_text(5 * 8, 22, "Test armed", GREEN);
    }
}

#[test]
fn rejects_invalid_framebuffer_layouts() {
    let info = layout(PixelFormat::Bgr, 3);
    let mut buffer = vec![0; info.byte_len];
    assert_eq!(
        Screen::new(info, &mut buffer[1..]).err(),
        Some(ScreenError::InvalidLayout)
    );
    for invalid in [
        FrameBufferInfo {
            byte_len: info.byte_len - 1,
            ..info
        },
        FrameBufferInfo { width: 639, ..info },
        FrameBufferInfo {
            height: 199,
            ..info
        },
        FrameBufferInfo {
            stride: 639,
            ..info
        },
        FrameBufferInfo {
            stride: usize::MAX,
            ..info
        },
        FrameBufferInfo {
            bytes_per_pixel: 2,
            ..info
        },
        FrameBufferInfo {
            pixel_format: PixelFormat::U8,
            ..info
        },
    ] {
        assert!(Screen::new(invalid, &mut buffer).is_err());
    }
}
