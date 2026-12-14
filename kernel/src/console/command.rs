#[derive(Clone, Copy)]
pub(super) enum Command {
    Cpu,
    Mem,
    Echo,
    Video,
    Clear,
    Help,
    Uptime,
    Pci,
    Irqs,
}

pub(super) const COMMANDS: &[(&str, Command, &str)] = &[
    ("cpu", Command::Cpu, "Processor name"),
    ("mem", Command::Mem, "RAM or region by hex address"),
    ("echo", Command::Echo, "Print text"),
    ("video", Command::Video, "Framebuffer details"),
    ("clear", Command::Clear, "Clear the console"),
    ("help", Command::Help, "Show commands"),
    ("uptime", Command::Uptime, "Elapsed kernel time"),
    ("pci", Command::Pci, "List PCI devices"),
    ("irqs", Command::Irqs, "Hardware interrupts"),
];

#[derive(Default)]
pub(super) struct Completion {
    prefix_len: usize,
    next: usize,
}

impl Completion {
    pub(super) fn cycle(&mut self, input: &[u8]) -> Option<&'static str> {
        if self.next == 0 {
            self.prefix_len = input.len();
        }
        let prefix = &input[..self.prefix_len];
        let (index, &(name, _, _)) = COMMANDS
            .iter()
            .enumerate()
            .cycle()
            .skip(self.next)
            .take(COMMANDS.len())
            .find(|(_, (name, _, _))| name.as_bytes().starts_with(prefix))?;
        self.next = index + 1;
        Some(name)
    }
}
