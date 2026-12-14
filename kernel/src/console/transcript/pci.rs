use super::Transcript;
use core::ops::RangeInclusive;

const SLOT_COUNT: u8 = 32;
const MULTIFUNCTION: u32 = 1 << 23;
const CONFIG_ENABLE: u32 = 1 << 31;
const CLASS_REGISTER: u32 = 0x08;
const HEADER_REGISTER: u32 = 0x0c;

struct Selection {
    bus: u8,
    slots: RangeInclusive<u8>,
}

impl Selection {
    fn parse(args: &str) -> Option<Self> {
        let mut words = args.split_ascii_whitespace();
        let bus = u8::from_str_radix(words.next().unwrap_or("0"), 16).ok()?;
        let slots = match words.next() {
            None => 0..=SLOT_COUNT - 1,
            Some(word) => {
                let slot = u8::from_str_radix(word, 16).ok()?;
                if slot >= SLOT_COUNT || words.next().is_some() {
                    return None;
                }
                slot..=slot
            }
        };
        Some(Self { bus, slots })
    }
}

impl Transcript {
    pub(super) fn pci(&mut self, args: &str, read: Option<fn(u32) -> u32>) {
        let Some(read) = read else {
            self.line(format_args!("PCI configuration access unavailable"));
            return;
        };
        let Some(Selection { bus, slots }) = Selection::parse(args) else {
            self.line(format_args!(
                "Usage: pci [bus [slot]]   Hex bus 00-ff, slot 00-1f"
            ));
            return;
        };
        let mut found = false;
        for slot in slots {
            let base = CONFIG_ENABLE | u32::from(bus) << 16 | u32::from(slot) << 11;
            for function in 0..8 {
                let address = base | function << 8;
                let id = read(address);
                let vendor = id as u16;
                if vendor == u16::MAX {
                    if function == 0 {
                        break;
                    }
                    continue;
                }
                if !found {
                    self.line(format_args!("Address  Vendor:ID  Class   Device"));
                    found = true;
                }
                let device = id >> 16;
                let class = (read(address | CLASS_REGISTER) >> 16) as u16;
                self.line(format_args!(
                    "{bus:02x}:{slot:02x}.{function}  {vendor:04x}:{device:04x}  {class:04x}    {}",
                    device_class(class)
                ));
                if function == 0 && read(address | HEADER_REGISTER) & MULTIFUNCTION == 0 {
                    break;
                }
            }
        }
        if !found {
            self.line(format_args!("No PCI devices in this selection"));
        }
    }
}

fn device_class(class: u16) -> &'static str {
    match class {
        0x0101 => "IDE controller",
        0x0106 => "SATA controller",
        0x0108 => "Non-volatile memory",
        0x0200 => "Ethernet controller",
        0x0300 => "VGA controller",
        0x0403 => "Audio device",
        0x0600 => "Host bridge",
        0x0601 => "ISA bridge",
        0x0604 => "PCI bridge",
        0x0602..=0x0603 | 0x0605..=0x06ff => "Bridge",
        0x0c03 => "USB controller",
        0x0c05 => "SMBus controller",
        _ => "Other",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selected_slot_includes_sparse_functions_on_the_highest_bus() {
        let mut output = Transcript::default();
        output.pci(
            "ff 1f",
            Some(|address| match address {
                0x80ff_f800 => 0x4321_1234,
                0x80ff_f808 => 0x0604_0000,
                0x80ff_f80c => MULTIFUNCTION,
                0x80ff_ff00 => 0x5678_abcd,
                0x80ff_ff08 => 0x0200_0000,
                0x80ff_f900..=0x80ff_fe00 if address & 0xff == 0 => u32::MAX,
                _ => panic!("unexpected register {address:#x}"),
            }),
        );
        assert_eq!(output.visible_rows(), 3);
        assert_eq!(
            output.visible_line(1).unwrap().text.as_str(),
            "ff:1f.0  1234:4321  0604    PCI bridge"
        );
        assert_eq!(
            output.visible_line(2).unwrap().text.as_str(),
            "ff:1f.7  abcd:5678  0200    Ethernet controller"
        );
    }

    #[test]
    fn invalid_arguments_never_touch_the_bus() {
        for args in ["100", "00 20", "00 00 01", "-1", "xy"] {
            let mut output = Transcript::default();
            output.pci(args, Some(|_| panic!("unexpected bus access")));
            assert!(output.visible_line(0).unwrap().text.starts_with("Usage:"));
        }
    }

    #[test]
    fn empty_slots_only_read_function_zero() {
        let mut output = Transcript::default();
        output.pci(
            "",
            Some(|address| {
                assert_eq!(address & 0x7ff, 0);
                u32::MAX
            }),
        );
        assert_eq!(
            output.visible_line(0).unwrap().text.as_str(),
            "No PCI devices in this selection"
        );
    }
}
