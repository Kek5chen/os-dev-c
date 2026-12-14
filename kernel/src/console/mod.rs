mod transcript;

use crate::{
    screen::{CYAN, GREEN},
    KeyPress, Screen, SystemInfo,
};
use arrayvec::ArrayString;
use transcript::Transcript;

const LEFT: usize = 3;
const WIDTH: usize = crate::screen::COLUMNS - 2 * LEFT;
const PROMPT: &str = "kxos> ";
const INPUT_ROW: usize = 21;
const INPUT_WIDTH: usize = WIDTH - PROMPT.len() - 1;

#[derive(Default)]
pub(crate) struct Console {
    input: ArrayString<INPUT_WIDTH>,
    transcript: Transcript,
}

impl Console {
    pub(crate) fn draw(&self, screen: &mut Screen<'_>) {
        screen.clear();
        screen.print(LEFT, 2, format_args!("KXOS console"));
        const HINT: &str = "help  Commands";
        screen.print(LEFT + WIDTH - HINT.len(), 2, format_args!("{HINT}"));
        self.transcript.draw(screen, 0);
        screen.prompt(INPUT_ROW);
        screen.print(
            LEFT + PROMPT.len(),
            INPUT_ROW,
            format_args!("{}_", self.input),
        );
    }

    pub(crate) fn press(
        &mut self,
        screen: &mut Screen<'_>,
        key: KeyPress,
        system: &SystemInfo<'_>,
    ) {
        let column = LEFT + PROMPT.len();
        let len = self.input.len();
        match key.keycode {
            b'\n' | 27 => {
                if key.keycode == b'\n' && !self.input.trim().is_empty() {
                    let previous_rows = self.transcript.len();
                    self.transcript.execute(&self.input, system, screen.info);
                    self.transcript.draw(screen, previous_rows);
                }
                self.input.clear();
                screen.print(column, INPUT_ROW, format_args!("_{:len$}", ""));
            }
            8 if len > 0 => {
                self.input.pop();
                screen.print(column + len - 1, INPUT_ROW, format_args!("_ "));
            }
            b' '..=b'~' if !self.input.is_full() => {
                let ch = char::from(key.keycode);
                self.input.push(ch);
                screen.print(column + len, INPUT_ROW, format_args!("{ch}_"));
            }
            _ => {}
        }
    }
}

impl Screen<'_> {
    fn prompt(&mut self, row: usize) {
        self.set_color(CYAN);
        self.print(LEFT, row, format_args!("{PROMPT}"));
        self.set_color(GREEN);
    }
}
