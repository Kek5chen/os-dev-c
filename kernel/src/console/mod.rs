mod command;
mod editor;
mod transcript;

use crate::{
    keyboard::scan,
    screen::{CYAN, GREEN},
    InterruptCounts, KeyPress, Screen, SystemInfo, Uptime,
};
use bootloader_api::info::FrameBufferInfo;
use editor::Editor;
use transcript::Transcript;

const CTRL_L: u8 = 12;
const LEFT: usize = 3;
const WIDTH: usize = crate::screen::COLUMNS - 2 * LEFT;
const PROMPT: &str = "nul> ";
const INPUT_ROW: usize = 21;
const INPUT_WIDTH: usize = WIDTH - PROMPT.len() - 1;

pub(crate) struct Environment<'a> {
    pub(crate) system: &'a SystemInfo<'a>,
    pub(crate) display: FrameBufferInfo,
    pub(crate) uptime: Uptime,
    pub(crate) counts: InterruptCounts,
    pub(crate) pci: Option<fn(u32) -> u32>,
}

#[derive(Default)]
pub(crate) struct Console {
    editor: Editor,
    transcript: Transcript,
}

impl Console {
    pub(crate) fn draw(&self, screen: &mut Screen<'_>) {
        screen.clear();
        screen.print(LEFT, 2, format_args!("NUL-7 console"));
        const HINT: &str = "Tab  Complete   help  List";
        screen.print(LEFT + WIDTH - HINT.len(), 2, format_args!("{HINT}"));
        self.transcript.draw(screen, 0);
        screen.prompt(INPUT_ROW);
        self.editor.draw(screen, 0, 0);
    }

    pub(crate) fn press(
        &mut self,
        screen: &mut Screen<'_>,
        key: KeyPress,
        environment: Environment<'_>,
    ) {
        if matches!(key.scancode, scan::PAGE_UP | scan::PAGE_DOWN) {
            self.transcript.scroll(screen, key.scancode);
            return;
        }
        if key.keycode == CTRL_L {
            let previous_rows = self.transcript.visible_rows();
            self.transcript.clear();
            self.transcript.draw(screen, previous_rows);
            return;
        }
        let previous_len = self.editor.text().len();
        let start = if key.keycode == b'\n' {
            let input = self.editor.text().trim();
            if !input.is_empty() {
                let previous_rows = self.transcript.visible_rows();
                self.transcript.execute(input, environment);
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
