use x86_64::instructions::{interrupts, port::PortReadOnly};

pub(super) fn read() -> u8 {
    const OUTPUT_FULL: u8 = 1;
    let mut status = PortReadOnly::<u8>::new(0x64);
    let mut keyboard = PortReadOnly::<u8>::new(0x60);
    loop {
        interrupts::disable();
        // SAFETY: only this thread drains the PS/2 controller, IRQ1 just wakes it
        if unsafe { status.read() } & OUTPUT_FULL != 0 {
            // SAFETY: the controller has a pending byte and no other reader
            let byte = unsafe { keyboard.read() };
            interrupts::enable();
            return byte;
        }
        // no IRQ can slip between the empty check and the halt
        interrupts::enable_and_hlt();
    }
}
