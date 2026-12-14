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
fn even_and_odd_length_titles_are_centered() {
    let info = layout(PixelFormat::Rgb, 4);
    let mut buffer = vec![0xff; info.byte_len];
    let mut screen = Screen::new(info, &mut buffer).unwrap();
    Demo::start(&mut screen);
    screen.assert_text(256, 12, "Welcome to NUL-7", GREEN);
    screen.assert_text(34 * 8, 14, "Scancode   0  ", GREEN);

    screen.center(13, "NUL-7");
    screen.assert_text(300, 13, "NUL-7", GREEN);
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

#[test]
fn memory_pages_clear_stale_regions_and_preserve_firmware_tags() {
    use crate::{keyboard::scan, memory_map::MemoryMap};
    use bootloader_api::info::{MemoryRegion, MemoryRegionKind};

    let info = layout(PixelFormat::Rgb, 3);
    let mut buffer = vec![0; info.byte_len];
    let mut screen = Screen::new(info, &mut buffer).unwrap();
    let mut regions = [MemoryRegion::empty(); 16];
    regions[0].kind = MemoryRegionKind::UnknownBios(u32::MAX);
    regions[15] = MemoryRegion {
        start: u64::MAX - 1,
        end: u64::MAX,
        kind: MemoryRegionKind::Usable,
    };
    let mut map = MemoryMap::start(&mut screen, &regions);
    screen.assert_text(60 * 8, 5, "BIOS 0xFFFFFFFF", GREEN);
    map.press(&mut screen, scan::PAGE_DOWN);
    screen.assert_text(2 * 8, 5, "FFFFFFFFFFFFFFFE  FFFFFFFFFFFFFFFF", GREEN);
    screen.assert_text(60 * 8, 5, "Usable         ", GREEN);
    screen.assert_text(2 * 8, 6, &" ".repeat(76), GREEN);
    screen.assert_text(2 * 8, 21, "Regions 16-16 of 16", GREEN);
    map.press(&mut screen, scan::HOME);
    screen.assert_text(2 * 8, 21, "Regions 1-15 of 16 ", GREEN);
}

#[test]
fn switching_views_matches_a_fresh_frame_even_with_half_cell_overlap() {
    for (format, bpp) in [(PixelFormat::Bgr, 3), (PixelFormat::Rgb, 4)] {
        let mut info = layout(format, bpp);
        info.width = 645;
        info.height = 209;
        info.byte_len = info.stride * info.height * bpp;
        let mut buffer = vec![0xac; info.byte_len + 13];
        let mut screen = Screen::new(info, &mut buffer).unwrap();
        screen.clear();
        assert!(screen.buffer.iter().all(|byte| *byte == 0));
        screen.center(0, "odd");
        screen.print(0, 0, format_args!("left"));
        screen.print(79, 0, format_args!("r"));
        screen.print(0, 24, format_args!("last"));
        screen.center(0, "    ");
        screen.cursor(79, 24, Some(b'a'));
        screen.clear();
        assert!(screen.buffer.iter().all(|byte| *byte == 0));
        screen.clear();
        screen.center(12, "second view");
        let mut fresh = vec![0; info.byte_len];
        Screen::new(info, &mut fresh)
            .unwrap()
            .center(12, "second view");
        assert_eq!(screen.buffer, fresh);
        assert_eq!(&buffer[info.byte_len..], &[0xac; 13]);
    }
}
