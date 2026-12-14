use core::{fmt, hint::spin_loop};
use uart_16550::{backend::PioBackend, Uart16550};
use x86_64::{registers::control::Cr2, structures::idt::InterruptStackFrame};

struct Serial(Uart16550<PioBackend>);

pub(super) fn exception(vector: u8, frame: &InterruptStackFrame) {
    const PAGE_FAULT: u8 = 14;
    let fault_address = (vector == PAGE_FAULT).then(Cr2::read_raw);
    write_line(format_args!(
        "NUL-7 interrupt {vector}: RIP={:#018x} RSP={:#018x} RFLAGS={:#018x}",
        frame.instruction_pointer.as_u64(),
        frame.stack_pointer.as_u64(),
        frame.cpu_flags.bits(),
    ));
    if let Some(address) = fault_address {
        write_line(format_args!("NUL-7 page fault: CR2={address:#018x}"));
    }
}

pub(super) fn write_line(message: fmt::Arguments<'_>) {
    use fmt::Write;
    const COM1: u16 = 0x3f8;
    // SAFETY: the BIOS bootloader initialized COM1 and handed the port to this CPU
    if let Ok(port) = unsafe { Uart16550::new_port(COM1) } {
        // a stalled UART must never prevent the CPU from halting
        let _ = writeln!(Serial(port), "{message}");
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
