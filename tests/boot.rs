mod qemu;

use bootloader_api::info::{FrameBufferInfo, PixelFormat};
use osdev_kernel::{Action, KeyPress, Monitor, PanicReport, Screen, SystemInfo};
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
    let mut monitor = Monitor::start(
        &mut screen,
        SystemInfo {
            processor: None,
            regions: &[],
            kernel_bytes: 0,
        },
    );
    for &(scancode, keycode) in keys {
        assert_eq!(
            monitor.press(&mut screen, KeyPress { scancode, keycode }),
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
    machine.expect_sleep(true);
    let saved = machine.inject_nmi();
    let reason = "Non-maskable interrupt";
    machine.expect_frame(&frame(&[], Some(reason)));
    machine.expect_halt(reason);
    machine.expect_nmi_stack();
    machine.expect_exception(&saved);
}

#[test]
#[ignore = "requires qemu-system-x86_64, run make boot-test"]
fn system_view_and_disarmed_return() {
    let mut machine = Machine::boot();
    machine.expect_frame(&frame(&[], None));
    machine.press("a");
    machine.expect_text(5, 22, "Test armed");
    machine.press("f2");
    machine.expect_text(34, 3, "NUL-7 system");
    machine.expect_text(8, 15, "Display         1280 x 720 pixels");
    machine.expect_text(8, 11, "Usable RAM");
    machine.press("f4");
    machine.expect_text(7, 4, "Start (hex)   End excl. (hex)");
    machine.expect_text(2, 21, "Regions 1-");
    machine.press("f1");
    machine.expect_frame(&frame(&[], None));
    machine.press("b");
    machine.expect_frame(&frame(&[(48, b'b')], None));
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
    machine.expect_exception("NUL-7 interrupt 0: RIP=0x");
}

#[test]
#[ignore = "requires qemu-system-x86_64, run make boot-test"]
fn console_keeps_input_and_output_across_views() {
    let mut machine = Machine::boot();
    machine.expect_frame(&frame(&[], None));
    machine.press("f3");
    machine.expect_text(3, 2, "NUL-7 console");
    machine.expect_text(3, 21, "nul> _");
    for key in ["e", "c", "h", "o", "spc", "a", "b", "c", "backspace"] {
        machine.press(key);
    }
    machine.expect_text(3, 21, "nul> echo ab_ ");
    machine.press("ret");
    machine.expect_text(3, 5, "ab");
    machine.press("m");
    machine.expect_text(3, 21, "nul> m_ ");
    machine.press("f1");
    machine.expect_frame(&frame(&[], None));
    machine.press("f3");
    machine.expect_text(3, 21, "nul> m_");
    machine.expect_text(3, 4, "nul> echo ab");
    machine.expect_text(3, 5, "ab");
    machine.press("esc");
    machine.expect_text(3, 21, "nul> _ ");
    machine.command(
        "send-key",
        json!({"keys": [
            {"type":"qcode","data":"shift"}, {"type":"qcode","data":"1"}
        ]}),
    );
    machine.expect_text(3, 21, "nul> !_");
    machine.press("caps_lock");
    machine.press("z");
    machine.expect_text(3, 21, "nul> !Z_");
}

#[test]
#[ignore = "requires qemu-system-x86_64, run make boot-test"]
fn console_edits_and_recalls_commands() {
    let mut machine = Machine::boot();
    machine.expect_frame(&frame(&[], None));
    machine.press("f3");
    machine.expect_text(3, 21, "nul> _");
    for key in [
        "e", "c", "o", "spc", "x", "z", "home", "right", "right", "h", "end", "left", "delete",
    ] {
        machine.press(key);
    }
    machine.expect_text(3, 21, "nul> echo x_ ");
    machine.press("ret");
    machine.expect_text(3, 5, "x");
    for key in ["a", "c", "left", "up"] {
        machine.press(key);
    }
    machine.expect_text(3, 21, "nul> echo x_");
    for key in ["down", "b", "end"] {
        machine.press(key);
    }
    machine.expect_text(3, 21, "nul> abc_   ");
    for key in ["esc", "c", "tab"] {
        machine.press(key);
    }
    machine.expect_text(3, 21, "nul> cpu_");
    machine.press("tab");
    machine.expect_text(3, 21, "nul> clear_");
    machine.press("ret");
    machine.expect_text(3, 21, "nul> _     ");
    machine.expect_text(3, 4, "             ");
}

#[test]
#[ignore = "requires qemu-system-x86_64, run make boot-test"]
fn timer_advances_during_idle_and_across_views() {
    let mut machine = Machine::boot();
    machine.expect_frame(&frame(&[], None));
    machine.press("f2");
    machine.expect_text(8, 19, "Uptime");
    let start = machine.expect_uptime(24, 19, 0);
    machine.expect_text(8, 20, "Timer IRQs");
    machine.expect_text(8, 21, "Keyboard IRQs");
    let ticks = machine.expect_counter(24, 20, 1);
    machine.expect_sleep(true);
    let next = machine.expect_uptime(24, 19, start + 1);
    machine.expect_counter(24, 20, ticks + 1);
    let keyboard = machine.expect_counter(24, 21, 1);
    machine.press("x");
    machine.expect_counter(24, 21, keyboard + 1);
    machine.press("f3");
    machine.expect_text(3, 21, "nul> _");
    for key in ["u", "p", "t", "i", "m", "e", "ret"] {
        machine.press(key);
    }
    machine.expect_uptime(3, 5, next);
    for key in ["i", "r", "q", "s", "ret"] {
        machine.press(key);
    }
    machine.expect_text(3, 7, "Timer IRQs ");
    let snapshot = machine.expect_counter(14, 7, ticks + 1);
    let column = 14 + snapshot.to_string().len();
    machine.expect_text(column, 7, "   Keyboard IRQs ");
    machine.expect_counter(column + "   Keyboard IRQs ".len(), 7, keyboard + 1);
    machine.expect_sleep(true);
}

#[test]
#[ignore = "requires qemu-system-x86_64, run make boot-test"]
fn scrollback_leaves_the_prompt_intact() {
    let mut machine = Machine::boot();
    machine.expect_frame(&frame(&[], None));
    machine.press("f3");
    machine.expect_text(3, 21, "nul> _");
    for key in ["e", "c", "h", "o", "spc", "a", "ret", "c", "p", "u", "ret"] {
        machine.press(key);
    }
    machine.expect_text(3, 6, "nul> cpu");
    for _ in 0..7 {
        machine.press("up");
        machine.press("ret");
    }
    machine.expect_text(23, 2, "PgUp / PgDn    3-18 of 18");
    machine.press("x");
    machine.press("pgup");
    machine.expect_text(23, 2, "PgUp / PgDn    1-16 of 18");
    machine.expect_text(3, 4, "nul> echo a");
    machine.expect_text(3, 21, "nul> x_");
    machine.press("pgdn");
    machine.expect_text(3, 4, "nul> cpu   ");
    machine.expect_text(3, 21, "nul> x_");
    machine.command(
        "send-key",
        json!({"keys": [
            {"type":"qcode","data":"ctrl"}, {"type":"qcode","data":"l"}
        ]}),
    );
    machine.expect_text(3, 4, "            ");
    machine.expect_sleep(true);
    machine.expect_text(3, 21, "nul> x_");
    machine.expect_text(23, 2, "                         ");
}

#[test]
#[ignore = "requires qemu-system-x86_64, run make boot-test"]
fn pci_inventory_matches_the_emulated_bus() {
    let mut machine = Machine::boot();
    machine.expect_frame(&frame(&[], None));
    let buses = machine.command("query-pci", json!({}));
    let root = buses
        .as_array()
        .unwrap()
        .iter()
        .find(|bus| bus["bus"] == 0)
        .unwrap();
    let devices = root["devices"].as_array().unwrap();
    assert!(!devices.is_empty());
    machine.press("f3");
    machine.expect_text(3, 21, "nul> _");
    for key in ["p", "c", "i", "ret"] {
        machine.press(key);
    }
    machine.expect_text(3, 5, "Address  Vendor:ID  Class   Device");
    for (row, device) in devices.iter().enumerate() {
        let identity = format!(
            "00:{:02x}.{}  {:04x}:{:04x}  {:04x}",
            device["slot"].as_u64().unwrap(),
            device["function"].as_u64().unwrap(),
            device["id"]["vendor"].as_u64().unwrap(),
            device["id"]["device"].as_u64().unwrap(),
            device["class_info"]["class"].as_u64().unwrap(),
        );
        machine.expect_text(3, 6 + row, &identity);
    }
    machine.expect_sleep(true);
    machine.expect_text(3, 6 + devices.len(), "         ");
}
