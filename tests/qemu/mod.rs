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
        let mut qemu = Command::new("qemu-system-x86_64");
        if let Some(iso) = std::env::var_os("NUL7_TEST_ISO") {
            qemu.args(["-boot", "order=d,strict=on", "-cdrom"]).arg(iso);
        } else {
            qemu.args(["-drive", concat!("format=raw,file=", env!("BIOS_PATH"))]);
        }
        let mut process = qemu
            .current_dir(files.path())
            .args(["-display", "none", "-vga", "std", "-nic", "none"])
            .args(["-no-reboot", "-snapshot", "-serial", "file:serial.log"])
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
            text.bytes()
                .enumerate()
                .all(|(index, byte)| glyph_matches(frame, column + index, row, byte))
        });
    }

    pub(super) fn expect_uptime(&mut self, column: usize, row: usize, minimum: u64) -> u64 {
        let mut elapsed = 0;
        self.wait_for_display("uptime", |frame| {
            let Some(seconds) = read_clock(frame, column, row) else {
                return false;
            };
            elapsed = seconds;
            elapsed >= minimum
        });
        elapsed
    }

    pub(super) fn expect_counter(&mut self, column: usize, row: usize, minimum: u64) -> u64 {
        let mut count = 0;
        self.wait_for_display("interrupt count", |frame| {
            count = 0;
            for x in column..column + 20 {
                let Some(digit) = read_digit(frame, x, row) else {
                    break;
                };
                count = count * 10 + digit;
            }
            count >= minimum
        });
        count
    }

    fn wait_for_display(&mut self, expected: &str, mut matches: impl FnMut(&[u8]) -> bool) {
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

    fn monitor(&mut self, command: &str) -> String {
        self.command("human-monitor-command", json!({"command-line": command}))
            .as_str()
            .unwrap()
            .to_owned()
    }

    pub(super) fn inject_nmi(&mut self) -> String {
        self.command("stop", json!({}));
        let registers = self.monitor("info registers");
        self.command("inject-nmi", json!({}));
        self.command("cont", json!({}));
        let ip = register(&registers, "RIP=");
        let sp = register(&registers, "RSP=");
        format!("NUL-7 interrupt 2: RIP={ip:#018x} RSP={sp:#018x} RFLAGS=")
    }

    pub(super) fn expect_exception(&self, prefix: &str) {
        let log = fs::read_to_string(self.files.path().join("serial.log")).unwrap();
        let line = log
            .lines()
            .find(|line| line.starts_with(prefix))
            .unwrap_or_else(|| panic!("{log}"));
        let flags = register(line, "RFLAGS=0x");
        assert_ne!(flags & 2, 0, "{line}");
    }

    pub(super) fn expect_nmi_stack(&mut self) {
        const IST_OFFSET: u64 = 36;
        const STACK_BYTES: u64 = 16 * 1024;
        let registers = self.monitor("info registers");
        let task = registers
            .lines()
            .find(|line| line.starts_with("TR "))
            .unwrap();
        let base = u64::from_str_radix(task.split_whitespace().nth(2).unwrap(), 16).unwrap();
        let entries = self.monitor(&format!("x /2gx {:#x}", base + IST_OFFSET));
        let mut tops = entries
            .split_whitespace()
            .skip(1)
            .map(|s| u64::from_str_radix(s.strip_prefix("0x").unwrap(), 16).unwrap());
        let fault = tops.next().unwrap();
        let nmi = tops.next().unwrap();
        assert!(
            fault != 0 && nmi != 0 && fault.abs_diff(nmi) >= STACK_BYTES,
            "{entries}"
        );
        let rsp = register(&registers, "RSP=");
        assert!(
            (nmi - STACK_BYTES..nmi).contains(&rsp),
            "{registers}\n{entries}"
        );
    }

    pub(super) fn expect_sleep(&mut self, interrupts_enabled: bool) {
        let deadline = Instant::now() + TIMEOUT;
        loop {
            let registers = self.monitor("info registers");
            if registers.contains("HLT=1") {
                let flags = register(&registers, "RFL=");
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
        let expected = format!("NUL-7 halted: {reason}");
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

fn register(registers: &str, prefix: &str) -> u64 {
    let value = registers
        .split_whitespace()
        .find_map(|s| s.strip_prefix(prefix))
        .unwrap();
    u64::from_str_radix(value, 16).unwrap()
}

fn glyph_matches(frame: &[u8], column: usize, row: usize, byte: u8) -> bool {
    let Some(rgb) = frame.strip_prefix(b"P6\n1280 720\n255\n") else {
        return false;
    };
    let x = column * 16;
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
}

fn read_digit(frame: &[u8], column: usize, row: usize) -> Option<u64> {
    (0..=9)
        .find(|n| glyph_matches(frame, column, row, b'0' + n))
        .map(u64::from)
}

fn read_clock(frame: &[u8], column: usize, row: usize) -> Option<u64> {
    let digit = |offset: usize| read_digit(frame, column + offset, row);
    let pair = |i| Some(digit(i)? * 10 + digit(i + 1)?);
    if ![2, 5]
        .into_iter()
        .all(|i| glyph_matches(frame, column + i, row, b':'))
    {
        return None;
    }
    let minutes = pair(3)?;
    let seconds = pair(6)?;
    if minutes >= 60 || seconds >= 60 {
        return None;
    }
    Some(pair(0)? * 3600 + minutes * 60 + seconds)
}
