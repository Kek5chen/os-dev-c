use super::*;

impl Editor {
    fn type_bytes(&mut self, text: &str) {
        for keycode in text.bytes() {
            self.edit(KeyPress {
                scancode: 0,
                keycode,
            });
        }
    }

    fn press(&mut self, scancode: u32) {
        self.edit(KeyPress {
            scancode,
            keycode: 0,
        });
    }
}

#[test]
fn edits_at_both_ends_and_in_the_middle() {
    let mut editor = Editor::default();
    editor.press(scan::LEFT);
    editor.type_bytes("\x08\x7fac");
    editor.press(scan::LEFT);
    editor.type_bytes("b");
    assert_eq!(editor.text(), "abc");
    editor.type_bytes("\x7f");
    assert_eq!(editor.text(), "ab");
    editor.press(scan::HOME);
    editor.type_bytes("\x08xy");
    editor.press(scan::RIGHT);
    editor.type_bytes("\x08");
    editor.press(scan::END);
    editor.press(scan::RIGHT);
    editor.type_bytes("z");
    assert_eq!(editor.text(), "xybz");
    editor.type_bytes("\x1b");
    assert_eq!(editor.text(), "");
    assert_eq!(editor.cursor, 0);
}

#[test]
fn full_input_leaves_room_for_the_cursor() {
    let mut editor = Editor::default();
    editor.type_bytes(&"x".repeat(INPUT_WIDTH));
    editor.type_bytes("y");
    assert_eq!(editor.cursor, INPUT_WIDTH);
    editor.press(scan::HOME);
    editor.type_bytes("z");
    assert_eq!(editor.text(), "x".repeat(INPUT_WIDTH));
    editor.type_bytes("\x7fz");
    assert_eq!(editor.text(), format!("z{}", "x".repeat(INPUT_WIDTH - 1)));
}

#[test]
fn history_restores_the_original_draft_and_cursor() {
    let mut editor = Editor::default();
    editor.press(scan::UP);
    for command in ["cpu", "mem", "mem", "   "] {
        editor.type_bytes(command);
        editor.submit();
    }
    editor.type_bytes("echo ab");
    editor.press(scan::LEFT);
    editor.press(scan::UP);
    assert_eq!(editor.text(), "mem");
    editor.type_bytes("\x08");
    editor.press(scan::UP);
    editor.press(scan::UP);
    assert_eq!(editor.text(), "cpu");
    editor.press(scan::DOWN);
    assert_eq!(editor.text(), "mem");
    editor.press(scan::DOWN);
    editor.press(scan::DOWN);
    editor.type_bytes("x");
    assert_eq!(editor.text(), "echo axb");
}

#[test]
fn recall_evicts_the_oldest_command() {
    let mut editor = Editor::default();
    for index in 0..=HISTORY_SIZE {
        editor.type_bytes(&index.to_string());
        editor.submit();
    }
    for _ in 0..=HISTORY_SIZE {
        editor.press(scan::UP);
    }
    assert_eq!(editor.text(), "1");
    editor.type_bytes("\x1b");
    editor.press(scan::DOWN);
    assert_eq!(editor.text(), "");
}

#[test]
fn completion_cycles_matches_and_resets_after_edits() {
    let mut editor = Editor::default();
    editor.type_bytes("c\t");
    assert_eq!(editor.text(), "cpu");
    editor.type_bytes("\t");
    assert_eq!(editor.text(), "clear");
    editor.type_bytes("\t");
    assert_eq!(editor.text(), "cpu");
    editor.type_bytes("\x1bu\t");
    assert_eq!(editor.text(), "uptime");
    editor.submit();
    editor.type_bytes("echo c\t");
    assert_eq!(editor.text(), "echo c");
    editor.type_bytes("\x1bxyz\t");
    assert_eq!(editor.text(), "xyz");
}

#[test]
fn tab_can_reach_every_command_without_typing() {
    use crate::console::command::COMMANDS;
    let mut editor = Editor::default();
    for (name, _, _) in COMMANDS {
        editor.type_bytes("\t");
        assert_eq!(editor.text(), *name);
        assert!(name.is_ascii());
    }
    editor.type_bytes("\t");
    assert_eq!(editor.text(), COMMANDS[0].0);
}

#[test]
fn control_shortcuts_preserve_text_on_the_other_side_of_the_cursor() {
    let mut editor = Editor::default();
    editor.type_bytes("echo one  two");
    for _ in 0..3 {
        editor.press(scan::LEFT);
    }
    editor.type_bytes("\x17");
    assert_eq!(editor.text(), "echo two");
    editor.type_bytes("\x15");
    assert_eq!(editor.text(), "two");
    editor.type_bytes("\x17\x15");
    assert_eq!(editor.text(), "two");
    editor.type_bytes("one \x0b");
    assert_eq!(editor.text(), "one ");
    editor.type_bytes("\x01a\x05z");
    assert_eq!(editor.text(), "aone z");
    editor.type_bytes("\x03");
    assert!(editor.text().is_empty());
}
