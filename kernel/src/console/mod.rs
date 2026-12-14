mod editor;
mod transcript;

use crate::{
    keyboard::scan,
    screen::{CYAN, GREEN},
    KeyPress, Screen, SystemInfo, Uptime,
};
use editor::Editor;
use transcript::Transcript;

const LEFT: usize = 3;
const WIDTH: usize = crate::screen::COLUMNS - 2 * LEFT;
const PROMPT: &str = "kxos> ";
const INPUT_ROW: usize = 21;
const INPUT_WIDTH: usize = WIDTH - PROMPT.len() - 1;

#[derive(Default)]
pub(crate) struct Console {
    editor: Editor,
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
        self.editor.draw(screen, 0, 0);
    }

    pub(crate) fn press(
        &mut self,
        screen: &mut Screen<'_>,
        key: KeyPress,
        system: &SystemInfo<'_>,
        uptime: Uptime,
    ) {
        if matches!(key.scancode, scan::PAGE_UP | scan::PAGE_DOWN) {
            self.transcript.scroll(screen, key.scancode);
            return;
        }
        let previous_len = self.editor.text().len();
        let start = if key.keycode == b'\n' {
            let input = self.editor.text().trim();
            if !input.is_empty() {
                let previous_rows = self.transcript.visible_rows();
                self.transcript.execute(input, system, screen.info, uptime);
                self.transcript.draw(screen, previous_rows);
            }
            self.editor.submit();
            0
        } else if let Some(column) = self.editor.edit(key) {
            column
        } else {
            return;
        };
        self.editor.draw(screen, start, previous_len);
    }
}

impl Screen<'_> {
    fn prompt(&mut self, row: usize) {
        self.set_color(CYAN);
        self.print(LEFT, row, format_args!("{PROMPT}"));
        self.set_color(GREEN);
    }
}
