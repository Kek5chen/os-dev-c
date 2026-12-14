#![no_std]
#![no_main]
#![feature(abi_x86_interrupt)]

mod interrupts;
mod panic;
mod ps2;
mod serial;

use bootloader_api::BootInfo;
use core::hint::spin_loop;
use osdev_kernel::{Action, Demo, Keyboard, Screen};
use spin::{Mutex, Once};

static SCREEN: Once<Mutex<Screen<'static>>> = Once::new();

bootloader_api::entry_point!(kernel_main);

fn kernel_main(boot_info: &'static mut BootInfo) -> ! {
    interrupts::install();
    let Some(framebuffer) = boot_info.framebuffer.as_mut() else {
        panic::halt("No framebuffer");
    };
    let screen = Screen::new(framebuffer.info(), framebuffer.buffer_mut())
        .unwrap_or_else(|error| panic::halt(error));
    let screen = SCREEN.call_once(|| Mutex::new(screen));
    let mut keyboard = Keyboard::default();
    let mut demo = Demo::start(&mut screen.lock());

    loop {
        let Some(key) = ps2::poll().and_then(|byte| keyboard.feed(byte)) else {
            spin_loop();
            continue;
        };
        let action = demo.press(&mut screen.lock(), key);
        if action == Action::TriggerInterrupt {
            interrupts::trigger();
        }
    }
}
