use pc_keyboard::{
    layouts::Us104Key, DecodedKey, HandleControl, KeyCode, KeyState, KeyboardLayout, Modifiers,
    ScancodeSet, ScancodeSet1,
};

/// Decodes the PS/2 controller's translated scan code set 1.
#[derive(Default)]
pub struct Keyboard {
    decoder: ScancodeSet1,
    prefix: u16,
}

/// A key press and its unshifted US ASCII value.
#[derive(Debug, PartialEq, Eq)]
pub struct KeyPress {
    /// Scan bytes in wire order, most significant byte first.
    pub scancode: u32,
    /// Zero for keys without a character.
    pub keycode: u8,
}

impl Keyboard {
    /// Consumes one byte. Prefixes and key releases produce no press.
    pub fn feed(&mut self, byte: u8) -> Option<KeyPress> {
        let prefix = core::mem::take(&mut self.prefix);
        let code = match self.decoder.advance_state(byte) {
            Ok(None) => {
                self.prefix = u16::from(byte);
                return None;
            }
            Ok(Some(event)) if event.state == KeyState::Up => return None,
            Ok(Some(event)) => event.code,
            Err(_) if (1..=0x7f).contains(&byte) => KeyCode::Unknown,
            Err(_) => return None,
        };

        // set 1 encodes Pause and Print Screen with synthetic modifier keys
        const PAUSE_PREFIX: u16 = 0xe11d;
        match code {
            KeyCode::RControl2 => {
                self.prefix = PAUSE_PREFIX;
                return None;
            }
            KeyCode::RAlt2 => return None,
            _ => {}
        }
        let scancode = if prefix == PAUSE_PREFIX && code != KeyCode::NumpadLock {
            u32::from(byte)
        } else {
            (u32::from(prefix) << 8) | u32::from(byte)
        };
        let keycode = match Us104Key.map_keycode(code, &Modifiers::default(), HandleControl::Ignore)
        {
            DecodedKey::Unicode(c) if c.is_ascii() => c as u8,
            _ => 0,
        };
        Some(KeyPress { scancode, keycode })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignores_empty_reads_and_break_codes() {
        let mut keyboard = Keyboard::default();
        assert_eq!(keyboard.feed(0), None);
        for byte in 0x80..=0xff {
            assert_eq!(keyboard.feed(byte), None);
        }
    }

    #[test]
    fn unshifted_us_keys() {
        let mut keyboard = Keyboard::default();
        for (byte, keycode) in [
            (1, 27),
            (14, 8),
            (15, 9),
            (21, b'y'),
            (28, b'\n'),
            (30, b'a'),
            (41, b'`'),
            (43, b'\\'),
            (44, b'z'),
            (48, b'b'),
            (57, b' '),
            (58, 0),
            (74, b'-'),
            (78, b'+'),
            (127, 0),
        ] {
            assert_eq!(
                keyboard.feed(byte),
                Some(KeyPress {
                    scancode: byte.into(),
                    keycode
                })
            );
        }
    }

    #[test]
    fn slash_and_keypad_divide_have_distinct_codes() {
        let mut keyboard = Keyboard::default();
        assert_eq!(
            keyboard.feed(0x35),
            Some(KeyPress {
                scancode: 0x35,
                keycode: b'/'
            })
        );
        assert_eq!(keyboard.feed(0xe0), None);
        assert_eq!(
            keyboard.feed(0x35),
            Some(KeyPress {
                scancode: 0xe035,
                keycode: b'/'
            })
        );
        assert_eq!(keyboard.feed(0xe0), None);
        assert_eq!(keyboard.feed(0xb5), None);
        assert_eq!(keyboard.feed(0x30).unwrap().keycode, b'b');
    }

    #[test]
    fn extended_keys_cannot_invoke_letter_shortcuts() {
        let mut keyboard = Keyboard::default();
        for byte in [0x1e, 0x30] {
            assert_eq!(keyboard.feed(0xe0), None);
            assert_eq!(keyboard.feed(byte).unwrap().keycode, 0);
        }
    }

    #[test]
    fn pause_and_print_screen_each_emit_one_press() {
        let bytes = [
            0xe1, 0x1d, 0x45, 0xe1, 0x9d, 0xc5, 0xe0, 0x2a, 0xe0, 0x37, 0xe0, 0xb7, 0xe0, 0xaa,
        ];
        let mut keyboard = Keyboard::default();
        let mut presses = bytes.into_iter().filter_map(|b| keyboard.feed(b));
        assert_eq!(presses.next().unwrap().scancode, 0xe11d45);
        assert_eq!(presses.next().unwrap().scancode, 0xe037);
        assert_eq!(presses.next(), None);
    }
}
