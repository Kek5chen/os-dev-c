use super::{serial, SCREEN};
use core::{fmt, panic::PanicInfo};
use osdev_kernel::PanicReport;
use spin::Mutex;
use x86_64::instructions::{hlt, interrupts};

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    halt(info.message())
}

pub(super) fn halt(message: impl fmt::Display) -> ! {
    interrupts::disable();
    // a fault can interrupt the renderer while it holds this lock
    if let Some(mut screen) = SCREEN.get().and_then(Mutex::try_lock) {
        PanicReport(&message).draw(&mut screen);
    }
    serial::write_line(format_args!("NUL-7 halted: {message}"));
    loop {
        hlt();
    }
}
