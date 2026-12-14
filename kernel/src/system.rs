use crate::screen::Screen;
use bootloader_api::info::{MemoryRegion, MemoryRegionKind};

/// Interrupts acknowledged since the kernel installed its interrupt table.
#[derive(Clone, Copy, Default)]
pub struct InterruptCounts {
    pub timer: u64,
    pub keyboard: u64,
}

impl InterruptCounts {
    pub(crate) fn draw(self, screen: &mut Screen<'_>) {
        screen.print(24, 20, format_args!("{}", self.timer));
        screen.print(24, 21, format_args!("{}", self.keyboard));
    }
}

/// Hardware and memory information supplied at startup.
pub struct SystemInfo<'a> {
    pub processor: Option<&'a str>,
    pub regions: &'a [MemoryRegion],
    pub kernel_bytes: u64,
}

#[derive(Default)]
pub(crate) struct UsableMemory {
    pub(crate) total_bytes: u64,
    pub(crate) largest_bytes: u64,
}

impl UsableMemory {
    fn from_regions(regions: &[MemoryRegion]) -> Self {
        let mut memory = Self::default();
        for region in regions {
            if region.kind == MemoryRegionKind::Usable {
                let bytes = region.end - region.start;
                memory.total_bytes += bytes;
                memory.largest_bytes = memory.largest_bytes.max(bytes);
            }
        }
        memory
    }
}

impl SystemInfo<'_> {
    pub(crate) fn usable_memory(&self) -> UsableMemory {
        UsableMemory::from_regions(self.regions)
    }

    pub(crate) fn draw(&self, screen: &mut Screen<'_>) {
        let memory = self.usable_memory();
        let display = screen.info;
        screen.clear();
        screen.center(3, "NUL-7 system");
        if let Some(name) = self.processor {
            screen.print(8, 6, format_args!("Processor       {name}"));
        }
        screen.print(8, 7, format_args!("Architecture    x86-64"));
        screen.print(8, 8, format_args!("Boot mode       BIOS"));
        screen.print(
            8,
            10,
            format_args!("Kernel image    {} KiB", self.kernel_bytes.div_ceil(1024)),
        );
        screen.print(
            8,
            11,
            format_args!("Usable RAM      {} KiB", memory.total_bytes / 1024),
        );
        screen.print(
            8,
            12,
            format_args!("Largest region  {} KiB", memory.largest_bytes / 1024),
        );
        screen.print(
            8,
            13,
            format_args!("Memory regions  {}", self.regions.len()),
        );
        screen.print(
            8,
            15,
            format_args!(
                "Display         {} x {} pixels",
                display.width, display.height
            ),
        );
        screen.print(
            8,
            16,
            format_args!(
                "Pixel format    {:?}, {} bits",
                display.pixel_format,
                display.bytes_per_pixel * 8
            ),
        );
        screen.print(
            8,
            17,
            format_args!(
                "Row stride      {} bytes",
                display.stride * display.bytes_per_pixel
            ),
        );
        screen.print(8, 19, format_args!("Uptime"));
        screen.print(8, 20, format_args!("Timer IRQs"));
        screen.print(8, 21, format_args!("Keyboard IRQs"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_summary_excludes_reserved_ranges() {
        let memory = UsableMemory::from_regions(&[
            MemoryRegion {
                start: 0,
                end: 4096,
                kind: MemoryRegionKind::Usable,
            },
            MemoryRegion {
                start: 4096,
                end: 65536,
                kind: MemoryRegionKind::Bootloader,
            },
            MemoryRegion {
                start: 65536,
                end: 73728,
                kind: MemoryRegionKind::Usable,
            },
        ]);
        assert_eq!(memory.total_bytes, 12288);
        assert_eq!(memory.largest_bytes, 8192);
        let empty = UsableMemory::from_regions(&[]);
        assert_eq!((empty.total_bytes, empty.largest_bytes), (0, 0));
    }
}
