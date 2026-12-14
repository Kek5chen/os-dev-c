use core::{fmt, hint::spin_loop};
use uart_16550::{backend::PioBackend, Uart16550};

struct Serial(Uart16550<PioBackend>);

pub(super) fn report(message: impl fmt::Display) {
    use fmt::Write;
    const COM1: u16 = 0x3f8;
    // SAFETY: the BIOS bootloader initialized COM1 and handed the port to this CPU
    if let Ok(port) = unsafe { Uart16550::new_port(COM1) } {
        // a stalled UART must never prevent the CPU from halting
        let _ = writeln!(Serial(port), "KXOS halted: {message}");
    }
}

impl fmt::Write for Serial {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        const MAX_POLLS_PER_BYTE: usize = 4096;
        for byte in text.bytes() {
            let mut polls = 0;
            while self.0.try_send_byte(byte).is_err() {
                polls += 1;
                if polls == MAX_POLLS_PER_BYTE {
                    return Err(fmt::Error);
                }
                spin_loop();
            }
        }
        Ok(())
    }
}
