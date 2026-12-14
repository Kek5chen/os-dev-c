use spin::Once;
use x86_64::{
    instructions::{
        segmentation::{Segment, CS, DS, ES, SS},
        tables::load_tss,
    },
    structures::{
        gdt::{Descriptor, GlobalDescriptorTable, SegmentSelector},
        tss::TaskStateSegment,
    },
    VirtAddr,
};

pub(super) const DOUBLE_FAULT_STACK: u16 = 0;
pub(super) const NMI_STACK: u16 = 1;

const STACK_BYTES: usize = 16 * 1024;

#[repr(C, align(16))]
struct Stack {
    bytes: [u8; STACK_BYTES],
}

impl Stack {
    const EMPTY: Self = Self {
        bytes: [0; STACK_BYTES],
    };

    fn top(stack: *mut Self) -> VirtAddr {
        VirtAddr::from_ptr(stack.wrapping_add(1))
    }
}

struct Segments {
    table: GlobalDescriptorTable,
    code: SegmentSelector,
    data: SegmentSelector,
    task: SegmentSelector,
}

impl Segments {
    fn new() -> Self {
        static TASK: Once<TaskStateSegment> = Once::new();
        static mut DOUBLE_FAULT: Stack = Stack::EMPTY;
        static mut NMI: Stack = Stack::EMPTY;

        let task = TASK.call_once(|| {
            let mut task = TaskStateSegment::new();
            task.interrupt_stack_table[usize::from(DOUBLE_FAULT_STACK)] =
                Stack::top(&raw mut DOUBLE_FAULT);
            task.interrupt_stack_table[usize::from(NMI_STACK)] = Stack::top(&raw mut NMI);
            task
        });
        let mut table = GlobalDescriptorTable::new();
        let code = table.append(Descriptor::kernel_code_segment());
        let data = table.append(Descriptor::kernel_data_segment());
        let task = table.append(Descriptor::tss_segment(task));
        Self {
            table,
            code,
            data,
            task,
        }
    }
}

pub(super) fn install() {
    static SEGMENTS: Once<Segments> = Once::new();
    let segments = SEGMENTS.call_once(Segments::new);
    segments.table.load();
    // SAFETY: the boot CPU loads these selectors once from its permanent GDT
    unsafe {
        CS::set_reg(segments.code);
        SS::set_reg(segments.data);
        DS::set_reg(segments.data);
        ES::set_reg(segments.data);
        load_tss(segments.task);
    }
}
