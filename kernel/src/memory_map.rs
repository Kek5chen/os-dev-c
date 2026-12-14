use crate::{
    keyboard::scan,
    screen::{CYAN, GREEN},
    Screen,
};
use bootloader_api::info::{MemoryRegion, MemoryRegionKind};

const PAGE_SIZE: usize = 15;
const TOP: usize = 5;
const LEFT: usize = 2;

pub(crate) struct MemoryMap<'a> {
    regions: &'a [MemoryRegion],
    page: usize,
}

impl<'a> MemoryMap<'a> {
    pub(crate) fn start(screen: &mut Screen<'_>, regions: &'a [MemoryRegion]) -> Self {
        let map = Self { regions, page: 0 };
        screen.clear();
        screen.center(2, "Physical memory map");
        if regions.is_empty() {
            screen.center(12, "No memory regions reported");
            return map;
        }
        screen.set_color(CYAN);
        screen.print(
            LEFT,
            4,
            format_args!(
                "{:>16}  {:>16}  {:>20}  Type",
                "Start (hex)", "End excl. (hex)", "Bytes"
            ),
        );
        if regions.len() > PAGE_SIZE {
            screen.print(40, 21, format_args!("PgUp / PgDn   Home / End"));
        }
        screen.set_color(GREEN);
        map.draw_page(screen, 0);
        map
    }

    pub(crate) fn press(&mut self, screen: &mut Screen<'_>, scancode: u32) {
        let old_page = self.page;
        let previous_rows = self.visible().len();
        self.navigate(scancode);
        if self.page != old_page {
            self.draw_page(screen, previous_rows);
        }
    }

    fn navigate(&mut self, scancode: u32) {
        let last = self.regions.len().saturating_sub(1) / PAGE_SIZE;
        self.page = match scancode {
            scan::PAGE_UP => self.page.saturating_sub(1),
            scan::PAGE_DOWN => (self.page + 1).min(last),
            scan::HOME => 0,
            scan::END => last,
            _ => self.page,
        };
    }

    fn visible(&self) -> &'a [MemoryRegion] {
        let start = self.page * PAGE_SIZE;
        &self.regions[start..self.regions.len().min(start + PAGE_SIZE)]
    }

    fn draw_page(&self, screen: &mut Screen<'_>, previous_rows: usize) {
        let visible = self.visible();
        for (index, region) in visible.iter().enumerate() {
            let row = TOP + index;
            screen.print(
                LEFT,
                row,
                format_args!(
                    "{:>16X}  {:>16X}  {:>20}",
                    region.start,
                    region.end,
                    region.end - region.start
                ),
            );
            draw_kind(screen, row, region.kind);
        }
        for index in visible.len()..previous_rows {
            screen.print(LEFT, TOP + index, format_args!("{:76}", ""));
        }
        let first = self.page * PAGE_SIZE + 1;
        let last = first + visible.len() - 1;
        if previous_rows != 0 {
            screen.print(LEFT, 21, format_args!("{:38}", ""));
        }
        screen.print(
            LEFT,
            21,
            format_args!("Regions {first}-{last} of {}", self.regions.len()),
        );
    }
}

fn draw_kind(screen: &mut Screen<'_>, row: usize, kind: MemoryRegionKind) {
    const COLUMN: usize = 60;
    match kind {
        MemoryRegionKind::Usable => screen.print(COLUMN, row, format_args!("{:<15}", "Usable")),
        MemoryRegionKind::Bootloader => {
            screen.print(COLUMN, row, format_args!("{:<15}", "Bootloader"))
        }
        MemoryRegionKind::UnknownBios(tag) => {
            screen.print(COLUMN, row, format_args!("BIOS {tag:<#10X}"))
        }
        MemoryRegionKind::UnknownUefi(tag) => {
            screen.print(COLUMN, row, format_args!("UEFI {tag:<#10X}"))
        }
        _ => screen.print(COLUMN, row, format_args!("{:<15}", "Unknown")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paging_never_skips_or_duplicates_regions() {
        for count in [
            0,
            1,
            PAGE_SIZE,
            PAGE_SIZE + 1,
            2 * PAGE_SIZE,
            2 * PAGE_SIZE + 1,
        ] {
            let regions: Vec<_> = (0..count as u64)
                .map(|start| MemoryRegion {
                    start,
                    end: start + 1,
                    kind: MemoryRegionKind::Usable,
                })
                .collect();
            let mut map = MemoryMap {
                regions: &regions,
                page: 0,
            };
            map.navigate(scan::PAGE_UP);
            let mut seen = Vec::new();
            for _ in 0..count.div_ceil(PAGE_SIZE) {
                seen.extend_from_slice(map.visible());
                map.navigate(scan::PAGE_DOWN);
            }
            assert_eq!(seen, regions);
            let last = map.visible();
            map.navigate(scan::HOME);
            assert_eq!(map.visible(), &regions[..count.min(PAGE_SIZE)]);
            map.navigate(scan::END);
            assert_eq!(map.visible(), last);
            assert_eq!(map.visible().last(), regions.last());
        }
    }
}
