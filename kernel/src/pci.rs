use x86_64::instructions::port::{PortReadOnly, PortWriteOnly};

pub(super) fn read_config(address: u32) -> u32 {
    // SAFETY: the boot CPU owns the PCI configuration ports. IRQ handlers
    // never select another register between the address write and data read.
    unsafe {
        PortWriteOnly::new(0xcf8).write(address);
        PortReadOnly::new(0xcfc).read()
    }
}
