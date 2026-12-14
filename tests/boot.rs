mod qemu;

use bootloader_api::info::{FrameBufferInfo, PixelFormat};
use osdev_kernel::{Action, Demo, KeyPress, PanicReport, Screen};
use qemu::Machine;
use serde_json::json;

fn frame(keys: &[(u32, u8)], failure: Option<&str>) -> Vec<u8> {
    let info = FrameBufferInfo {
        width: 1280,
        height: 720,
        stride: 1280,
        pixel_format: PixelFormat::Rgb,
        bytes_per_pixel: 3,
        byte_len: 1280 * 720 * 3,
    };
    let mut ppm = format!("P6\n{} {}\n255\n", info.width, info.height).into_bytes();
    let offset = ppm.len();
    ppm.resize(offset + info.byte_len, 0);
    let mut screen = Screen::new(info, &mut ppm[offset..]).unwrap();
    let mut demo = Demo::start(&mut screen);
    for &(scancode, keycode) in keys {
        assert_eq!(
            demo.press(&mut screen, KeyPress { scancode, keycode }),
            Action::Continue
        );
    }
    if let Some(reason) = failure {
        PanicReport(reason).draw(&mut screen);
    }
    ppm
}

#[test]
#[ignore = "requires qemu-system-x86_64, run make boot-test"]
fn nmi_before_keyboard_input() {
    let mut machine = Machine::boot();
    machine.expect_frame(&frame(&[], None));
    machine.command("inject-nmi", json!({}));
    let reason = "Non-maskable interrupt";
    machine.expect_frame(&frame(&[], Some(reason)));
    machine.expect_halt(reason);
}

#[test]
#[ignore = "requires qemu-system-x86_64, run make boot-test"]
fn keyboard_and_armed_interrupt() {
    let mut machine = Machine::boot();
    let mut keys = Vec::new();
    machine.expect_frame(&frame(&keys, None));
    machine.expect_sleep(true);
    for (name, scancode, keycode) in [
        ("b", 48, b'b'),
        ("y", 21, b'y'),
        ("z", 44, b'z'),
        ("slash", 0x35, b'/'),
        ("kp_divide", 0xe035, b'/'),
        ("a", 30, b'a'),
    ] {
        machine.press(name);
        keys.push((scancode, keycode));
        machine.expect_frame(&frame(&keys, None));
        machine.expect_sleep(true);
    }
    machine.press("b");
    let reason = "Divide error";
    machine.expect_frame(&frame(&keys, Some(reason)));
    machine.expect_halt(reason);
}
