use x86_64::instructions::port::PortReadOnly;

pub(super) fn read() -> Option<u8> {
    const OUTPUT_FULL: u8 = 1;
    let mut status = PortReadOnly::<u8>::new(0x64);
    let mut keyboard = PortReadOnly::<u8>::new(0x60);
    // SAFETY: only this thread drains the PS/2 controller, IRQ1 just wakes it
    if unsafe { status.read() } & OUTPUT_FULL == 0 {
        return None;
    }
    // SAFETY: the controller has a pending byte and no other reader
    Some(unsafe { keyboard.read() })
}
