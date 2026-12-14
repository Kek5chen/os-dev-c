use core::sync::atomic::{AtomicU64, Ordering};
use osdev_kernel::Uptime;
use x86_64::instructions::port::PortWriteOnly;

static TICKS: AtomicU64 = AtomicU64::new(0);

pub(super) fn start() {
    const RATE_GENERATOR: u8 = 0b0011_0100;
    let [low, high] = Uptime::DIVISOR.to_le_bytes();
    let mut counter = PortWriteOnly::new(0x40);
    // SAFETY: the boot CPU owns PIT channel zero and IRQs are still disabled
    unsafe {
        PortWriteOnly::new(0x43).write(RATE_GENERATOR);
        counter.write(low);
        counter.write(high);
    }
}

pub(super) fn tick() {
    TICKS.fetch_add(1, Ordering::Relaxed);
}

pub(super) fn uptime() -> Uptime {
    Uptime::from_ticks(TICKS.load(Ordering::Relaxed))
}
