use super::Transcript;
use crate::{
    memory_map::{RegionRow, HEADER},
    SystemInfo,
};

impl Transcript {
    pub(super) fn memory(&mut self, system: &SystemInfo<'_>, address: &str) {
        if address.is_empty() {
            let memory = system.usable_memory();
            self.line(format_args!(
                "{} KiB usable, {} KiB in the largest region",
                memory.total_bytes / 1024,
                memory.largest_bytes / 1024
            ));
            return;
        }

        let Some(address) = physical_address(address) else {
            self.line(format_args!("Usage: mem [physical address in hex]"));
            return;
        };
        let region = system
            .regions
            .iter()
            .find(|region| (region.start..region.end).contains(&address));
        if let Some(region) = region {
            self.line(format_args!("{HEADER}"));
            self.line(format_args!("{}", RegionRow(region)));
        } else {
            self.line(format_args!("No boot memory region contains {address:#x}"));
        }
    }
}

fn physical_address(input: &str) -> Option<u64> {
    let digits = input
        .strip_prefix("0x")
        .or_else(|| input.strip_prefix("0X"))
        .unwrap_or(input);
    if !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    u64::from_str_radix(digits, 16).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use bootloader_api::info::{MemoryRegion, MemoryRegionKind};

    #[test]
    fn address_syntax_and_overflow() {
        for input in ["0x", "0X", "xyz", "0 1", "+1", "-1", "10000000000000000"] {
            assert_eq!(physical_address(input), None);
        }
        assert_eq!(physical_address("0"), Some(0));
        assert_eq!(physical_address("0Xabcdef"), Some(0xabcdef));
        assert_eq!(physical_address("0xffffffffffffffff"), Some(u64::MAX));
    }

    #[test]
    fn lookup_includes_start_excludes_end_and_reports_gaps() {
        let regions = [
            MemoryRegion {
                start: 0x10,
                end: 0x20,
                kind: MemoryRegionKind::Usable,
            },
            MemoryRegion {
                start: 0x20,
                end: 0x30,
                kind: MemoryRegionKind::Bootloader,
            },
        ];
        let system = SystemInfo {
            processor: None,
            kernel_bytes: 0,
            regions: &regions,
        };
        let mut output = Transcript::default();
        for address in ["0x10", "1f", "20", "30"] {
            output.memory(&system, address);
        }
        assert_eq!(output.visible_rows(), 7);
        for (row, index) in [(1, 0), (3, 0), (5, 1)] {
            assert_eq!(
                output.visible_line(row).unwrap().text.as_str(),
                RegionRow(&regions[index]).to_string()
            );
        }
        assert_eq!(
            output.visible_line(6).unwrap().text.as_str(),
            "No boot memory region contains 0x30"
        );
    }
}
