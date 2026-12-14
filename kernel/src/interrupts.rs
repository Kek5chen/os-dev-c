use super::{ps2, segments, serial, timer};
use core::{
    arch::asm,
    sync::atomic::{AtomicU64, Ordering},
};
use osdev_kernel::{InterruptCounts, Uptime};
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

static KEYBOARD_INTERRUPTS: AtomicU64 = AtomicU64::new(0);

// SAFETY: the two PIC ranges start immediately after the CPU exception vectors
static PICS: Mutex<ChainedPics> = Mutex::new(unsafe { ChainedPics::new_contiguous(PIC_BASE) });

pub(super) fn install() {
    static IDT: Once<InterruptDescriptorTable> = Once::new();

    interrupts::disable();
    segments::install();
    IDT.call_once(|| {
        let mut table = InterruptDescriptorTable::new();
        x86_64::set_general_handler!(&mut table, handle_interrupt);
        let fault = table.double_fault.set_handler_fn(double_fault);
        // SAFETY: this gate alone owns the double fault stack in the loaded TSS
        unsafe { fault.set_stack_index(segments::DOUBLE_FAULT_STACK) };
        let nmi = table.non_maskable_interrupt.set_handler_fn(non_maskable);
        // SAFETY: the CPU masks nested NMIs and this stack is reserved for vector 2
        unsafe { nmi.set_stack_index(segments::NMI_STACK) };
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

pub(super) fn wait(last: Uptime) -> (Event, InterruptCounts) {
    loop {
        interrupts::disable();
        let ticks = timer::ticks();
        let now = Uptime::from_ticks(ticks);
        let event = if now != last {
            Event::Second(now)
        } else if let Some(byte) = ps2::read() {
            Event::Key(byte)
        } else {
            // no IRQ can slip between checking both sources and halting
            interrupts::enable_and_hlt();
            continue;
        };
        let counts = InterruptCounts {
            timer: ticks,
            keyboard: KEYBOARD_INTERRUPTS.load(Ordering::Relaxed),
        };
        interrupts::enable();
        return (event, counts);
    }
}

extern "x86-interrupt" fn timer_interrupt(_frame: InterruptStackFrame) {
    timer::tick();
    // SAFETY: IRQ0 is in service and the interrupted code never holds the PIC lock
    unsafe { PICS.lock().notify_end_of_interrupt(TIMER_VECTOR) };
}

extern "x86-interrupt" fn keyboard(_frame: InterruptStackFrame) {
    KEYBOARD_INTERRUPTS.fetch_add(1, Ordering::Relaxed);
    // SAFETY: IRQ1 is in service and the interrupted code never holds the PIC lock
    unsafe { PICS.lock().notify_end_of_interrupt(KEYBOARD_VECTOR) };
}

pub(super) fn trigger() -> ! {
    // SAFETY: this CPU has loaded the non-returning vector 0 gate and holds no screen lock
    unsafe { asm!("int 0", options(noreturn)) }
}

extern "x86-interrupt" fn double_fault(frame: InterruptStackFrame, error: u64) -> ! {
    serial::exception(8, &frame);
    panic!("Double fault, error code {error:#x}")
}

extern "x86-interrupt" fn non_maskable(frame: InterruptStackFrame) {
    serial::exception(2, &frame);
    panic!("Non-maskable interrupt")
}

fn handle_interrupt(frame: InterruptStackFrame, vector: u8, error_code: Option<u64>) {
    serial::exception(vector, &frame);
    match vector {
        0 => panic!("Divide error"),
        1 => panic!("Debug exception"),
        3 => panic!("Breakpoint"),
        4 => panic!("Overflow"),
        _ => match error_code {
            Some(code) => panic!("Interrupt {vector}, error code {code:#x}"),
            None => panic!("Interrupt {vector}"),
        },
    }
}
