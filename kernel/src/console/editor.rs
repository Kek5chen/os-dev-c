use super::{command::Completion, INPUT_ROW, INPUT_WIDTH, LEFT, PROMPT};
use crate::{keyboard::scan, KeyPress, Screen};
use arrayvec::ArrayVec;

const CTRL_A: u8 = 1;
const CTRL_C: u8 = 3;
const CTRL_E: u8 = 5;
const CTRL_K: u8 = 11;
const CTRL_U: u8 = 21;
const CTRL_W: u8 = 23;
const HISTORY_SIZE: usize = 16;
type Input = ArrayVec<u8, INPUT_WIDTH>;

#[derive(Default)]
pub(super) struct Editor {
    input: Input,
    cursor: usize,
    history: ArrayVec<Input, HISTORY_SIZE>,
    recall: Option<Recall>,
    completion: Completion,
}

struct Recall {
    index: usize,
    draft: Input,
    cursor: usize,
}

impl Editor {
    pub(super) fn text(&self) -> &str {
        core::str::from_utf8(&self.input).expect("only printable ASCII enters the editor")
    }

    pub(super) fn submit(&mut self) {
        if !self.text().trim().is_empty() && self.history.last() != Some(&self.input) {
            if self.history.is_full() {
                self.history.remove(0);
            }
            self.history.push(core::mem::take(&mut self.input));
        }
        self.clear();
    }

    fn clear(&mut self) {
        self.input.clear();
        self.cursor = 0;
        self.recall = None;
        self.completion = Completion::default();
    }

    // the returned column is the first cell that needs repainting
    pub(super) fn edit(&mut self, key: KeyPress) -> Option<usize> {
        if key.keycode == b'\t' {
            return self.complete();
        }
        self.completion = Completion::default();
        let before = self.cursor;
        match (key.scancode, key.keycode) {
            (scan::UP, _) => return self.older(),
            (scan::DOWN, _) => return self.newer(),
            (scan::LEFT, _) if self.cursor > 0 => self.cursor -= 1,
            (scan::RIGHT, _) if self.cursor < self.input.len() => self.cursor += 1,
            (scan::HOME, _) | (_, CTRL_A) => self.cursor = 0,
            (scan::END, _) | (_, CTRL_E) => self.cursor = self.input.len(),
            (_, CTRL_C | 27) => self.clear(),
            (_, CTRL_K) => self.input.truncate(self.cursor),
            (_, CTRL_U) => {
                self.input.drain(..self.cursor);
                self.cursor = 0;
            }
            (_, CTRL_W) => {
                let left = self.text()[..self.cursor].trim_end();
                let start = left.rfind(' ').map_or(0, |index| index + 1);
                self.input.drain(start..self.cursor);
                self.cursor = start;
            }
            (_, 8) if self.cursor > 0 => {
                self.cursor -= 1;
                self.input.remove(self.cursor);
            }
            (_, 127) if self.cursor < self.input.len() => {
                self.input.remove(self.cursor);
            }
            (_, byte @ b' '..=b'~') if !self.input.is_full() => {
                self.input.insert(self.cursor, byte);
                self.cursor += 1;
            }
            _ => return None,
        }
        Some(before.min(self.cursor))
    }

    fn complete(&mut self) -> Option<usize> {
        if self.cursor != self.input.len() {
            return None;
        }
        let name = self.completion.cycle(&self.input)?;
        self.input.clear();
        self.input
            .try_extend_from_slice(name.as_bytes())
            .expect("command names fit the prompt");
        self.cursor = self.input.len();
        Some(0)
    }

    fn older(&mut self) -> Option<usize> {
        let index = self
            .recall
            .as_ref()
            .map_or(self.history.len(), |r| r.index)
            .checked_sub(1)?;
        let recall = self.recall.get_or_insert_with(|| Recall {
            index,
            draft: core::mem::take(&mut self.input),
            cursor: self.cursor,
        });
        recall.index = index;
        self.input.clone_from(&self.history[index]);
        self.cursor = self.input.len();
        Some(0)
    }

    fn newer(&mut self) -> Option<usize> {
        let mut recall = self.recall.take()?;
        recall.index += 1;
        if let Some(command) = self.history.get(recall.index) {
            self.input.clone_from(command);
            self.cursor = self.input.len();
            self.recall = Some(recall);
        } else {
            self.input = recall.draft;
            self.cursor = recall.cursor;
        }
        Some(0)
    }

    pub(super) fn draw(&self, screen: &mut Screen<'_>, start: usize, previous_len: usize) {
        let column = LEFT + PROMPT.len();
        let width = previous_len.max(self.input.len()) + 1 - start;
        let suffix = &self.text()[start..];
        screen.print(column + start, INPUT_ROW, format_args!("{suffix:<width$}"));
        screen.cursor(
            column + self.cursor,
            INPUT_ROW,
            self.input.get(self.cursor).copied(),
        );
    }
}

#[cfg(test)]
mod tests;
