use core::arch::asm;
use spin::Once;
use x86_64::{
    instructions::interrupts,
    structures::idt::{InterruptDescriptorTable, InterruptStackFrame},
};

pub(super) fn install() {
    static IDT: Once<InterruptDescriptorTable> = Once::new();

    interrupts::disable();
    IDT.call_once(|| {
        let mut table = InterruptDescriptorTable::new();
        x86_64::set_general_handler!(&mut table, handle_interrupt);
        table
    })
    .load();
}

pub(super) fn trigger() -> ! {
    // SAFETY: this CPU has loaded the non-returning vector 0 gate and holds no screen lock
    unsafe { asm!("int 0", options(noreturn)) }
}

fn handle_interrupt(_frame: InterruptStackFrame, vector: u8, error_code: Option<u64>) {
    match vector {
        0 => panic!("Divide error"),
        1 => panic!("Debug exception"),
        2 => panic!("Non-maskable interrupt"),
        3 => panic!("Breakpoint"),
        4 => panic!("Overflow"),
        _ => match error_code {
            Some(code) => panic!("Interrupt {vector}, error code {code:#x}"),
            None => panic!("Interrupt {vector}"),
        },
    }
}
