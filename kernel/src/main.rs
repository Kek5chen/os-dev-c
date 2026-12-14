#![no_std]
#![no_main]
#![feature(abi_x86_interrupt)]

mod interrupts;
mod panic;
mod pci;
mod ps2;
mod segments;
mod serial;
mod timer;

use bootloader_api::BootInfo;
use interrupts::Event;
use osdev_kernel::{Action, Monitor, Screen, SystemInfo};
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
    let processor = raw_cpuid::CpuId::new().get_processor_brand_string();
    let system = SystemInfo {
        processor: processor.as_ref().map(|name| name.as_str().trim()),
        regions: &boot_info.memory_regions,
        kernel_bytes: boot_info.kernel_len,
    };
    let mut monitor = Monitor::start(&mut screen.lock(), system);

    monitor.connect_pci(pci::read_config);

    loop {
        let (event, counts) = interrupts::wait(monitor.uptime());
        monitor.record_interrupts(counts);
        match event {
            Event::Second(now) => monitor.update_time(&mut screen.lock(), now),
            Event::Key(byte) => {
                let Some(key) = monitor.decode(byte) else {
                    continue;
                };
                let action = monitor.press(&mut screen.lock(), key);
                if action == Action::TriggerInterrupt {
                    interrupts::trigger();
                }
            }
        }
    }
}
