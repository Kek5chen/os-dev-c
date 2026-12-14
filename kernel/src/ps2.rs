use x86_64::instructions::port::PortReadOnly;

pub(super) fn poll() -> Option<u8> {
    const OUTPUT_FULL: u8 = 1;
    let mut status = PortReadOnly::<u8>::new(0x64);
    let mut keyboard = PortReadOnly::<u8>::new(0x60);
    // SAFETY: the kernel owns the PS/2 controller and polls it with IRQs disabled.
    unsafe { (status.read() & OUTPUT_FULL != 0).then(|| keyboard.read()) }
}
