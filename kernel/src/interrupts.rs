use super::{ps2, timer};
use core::arch::asm;
use osdev_kernel::Uptime;
use pic8259::ChainedPics;
use spin::{Mutex, Once};
use x86_64::{
    instructions::interrupts,
    structures::idt::{InterruptDescriptorTable, InterruptStackFrame},
};

const PIC_BASE: u8 = 32;
const TIMER_IRQ: u8 = 0;
const TIMER_VECTOR: u8 = PIC_BASE + TIMER_IRQ;
const KEYBOARD_IRQ: u8 = 1;
const KEYBOARD_VECTOR: u8 = PIC_BASE + KEYBOARD_IRQ;

// SAFETY: the two PIC ranges start immediately after the CPU exception vectors
static PICS: Mutex<ChainedPics> = Mutex::new(unsafe { ChainedPics::new_contiguous(PIC_BASE) });

pub(super) fn install() {
    static IDT: Once<InterruptDescriptorTable> = Once::new();

    interrupts::disable();
    IDT.call_once(|| {
        let mut table = InterruptDescriptorTable::new();
        x86_64::set_general_handler!(&mut table, handle_interrupt);
        table[TIMER_VECTOR].set_handler_fn(timer_interrupt);
        table[KEYBOARD_VECTOR].set_handler_fn(keyboard);
        table
    })
    .load();

    timer::start();
    {
        let mut pics = PICS.lock();
        // SAFETY: IRQs are disabled and the IDT contains a gate for each unmasked line
        unsafe {
            pics.initialize();
            pics.write_masks(!((1 << KEYBOARD_IRQ) | (1 << TIMER_IRQ)), u8::MAX);
        }
    }
    interrupts::enable();
}

pub(super) enum Event {
    Key(u8),
    Second(Uptime),
}

pub(super) fn wait(last: Uptime) -> Event {
    loop {
        interrupts::disable();
        let now = timer::uptime();
        if now != last {
            interrupts::enable();
            return Event::Second(now);
        }
        if let Some(byte) = ps2::read() {
            interrupts::enable();
            return Event::Key(byte);
        }
        // no IRQ can slip between checking both sources and halting
        interrupts::enable_and_hlt();
    }
}

extern "x86-interrupt" fn timer_interrupt(_frame: InterruptStackFrame) {
    timer::tick();
    // SAFETY: IRQ0 is in service and the interrupted code never holds the PIC lock
    unsafe { PICS.lock().notify_end_of_interrupt(TIMER_VECTOR) };
}

extern "x86-interrupt" fn keyboard(_frame: InterruptStackFrame) {
    // SAFETY: IRQ1 is in service and the interrupted code never holds the PIC lock
    unsafe { PICS.lock().notify_end_of_interrupt(KEYBOARD_VECTOR) };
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
