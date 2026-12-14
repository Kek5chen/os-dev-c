use serde_json::{json, Value};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};
use tempfile::TempDir;

const TIMEOUT: Duration = Duration::from_secs(10);

pub(super) struct Machine {
    process: Child,
    replies: Receiver<Value>,
    files: TempDir,
}

impl Machine {
    pub(super) fn boot() -> Self {
        let files = tempfile::tempdir().unwrap();
        let mut process = Command::new("qemu-system-x86_64")
            .current_dir(files.path())
            .args(["-display", "none", "-vga", "std", "-nic", "none"])
            .args(["-no-reboot", "-snapshot", "-serial", "file:serial.log"])
            .args(["-drive", concat!("format=raw,file=", env!("BIOS_PATH"))])
            .args(["-qmp", "stdio"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("QEMU is required for boot tests");

        let output = BufReader::new(process.stdout.take().unwrap());
        let (sender, replies) = mpsc::channel();
        let mut machine = Self {
            process,
            replies,
            files,
        };
        thread::spawn(move || {
            for line in output.lines() {
                let message = serde_json::from_str(&line.unwrap()).unwrap();
                if sender.send(message).is_err() {
                    break;
                }
            }
        });
        assert!(machine.reply()["QMP"].is_object());
        machine.command("qmp_capabilities", json!({}));
        machine
    }

    fn reply(&self) -> Value {
        let deadline = Instant::now() + TIMEOUT;
        loop {
            let message = self
                .replies
                .recv_timeout(deadline.saturating_duration_since(Instant::now()))
                .expect("QEMU stopped responding");
            if message.get("event").is_none() {
                return message;
            }
        }
    }

    pub(super) fn command(&mut self, name: &str, arguments: Value) -> Value {
        let request = json!({"execute": name, "arguments": arguments});
        writeln!(self.process.stdin.as_mut().unwrap(), "{request}").unwrap();
        let mut reply = self.reply();
        assert!(reply.get("return").is_some(), "{request} failed: {reply}");
        reply["return"].take()
    }

    pub(super) fn press(&mut self, key: &str) {
        self.command("send-key", json!({"keys": [{"type":"qcode","data":key}]}));
    }

    pub(super) fn expect_frame(&mut self, expected: &[u8]) {
        self.wait_for_display("frame", |frame| frame == expected);
    }

    pub(super) fn expect_text(&mut self, column: usize, row: usize, text: &str) {
        self.wait_for_display(text, |frame| {
            let Some(rgb) = frame.strip_prefix(b"P6\n1280 720\n255\n") else {
                return false;
            };
            text.bytes().enumerate().all(|(index, byte)| {
                let x = (column + index) * 16;
                let y = 60 + row * 24;
                font8x8::legacy::BASIC_LEGACY[usize::from(byte)]
                    .iter()
                    .enumerate()
                    .all(|(dy, bits)| {
                        (0..8).all(|dx| {
                            let offset = ((y + dy * 3) * 1280 + x + dx * 2) * 3;
                            let lit = rgb[offset..offset + 3] != [0; 3];
                            lit == (bits & (1 << dx) != 0)
                        })
                    })
            })
        });
    }

    fn wait_for_display(&mut self, expected: &str, matches: impl Fn(&[u8]) -> bool) {
        let path = self.files.path().join("frame.ppm");
        let deadline = Instant::now() + TIMEOUT;
        loop {
            self.command("screendump", json!({"filename": path}));
            let frame = fs::read(&path).unwrap();
            if matches(&frame) {
                return;
            }
            assert!(
                Instant::now() < deadline,
                "waiting for {expected:?}, serial log: {}",
                fs::read_to_string(self.files.path().join("serial.log")).unwrap()
            );
            thread::sleep(Duration::from_millis(30));
        }
    }

    pub(super) fn expect_sleep(&mut self, interrupts_enabled: bool) {
        let deadline = Instant::now() + TIMEOUT;
        loop {
            let registers = self.command(
                "human-monitor-command",
                json!({"command-line":"info registers"}),
            );
            let registers = registers.as_str().unwrap();
            if registers.contains("HLT=1") {
                let flags = registers
                    .split_whitespace()
                    .find_map(|s| s.strip_prefix("RFL="))
                    .unwrap();
                let flags = u64::from_str_radix(flags, 16).unwrap();
                assert_eq!(flags & (1 << 9) != 0, interrupts_enabled, "{registers}");
                return;
            }
            assert!(Instant::now() < deadline, "CPU did not halt");
            thread::sleep(Duration::from_millis(10));
        }
    }

    pub(super) fn expect_halt(&mut self, reason: &str) {
        self.expect_sleep(false);
        let log = fs::read_to_string(self.files.path().join("serial.log")).unwrap();
        let expected = format!("KXOS halted: {reason}");
        assert!(log.lines().any(|line| line == expected), "{log}");
    }
}

impl Drop for Machine {
    fn drop(&mut self) {
        // QEMU may have exited already after a guest reset
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}
