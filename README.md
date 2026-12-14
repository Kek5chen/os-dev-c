# NUL-7

NUL-7 is a small x86-64 operating system written in Rust. It boots via BIOS,
installs its interrupt descriptor table (IDT) and draws an 80 by 25 text grid
on the framebuffer. Double faults and non-maskable interrupts each have a
dedicated 16 KiB stack so diagnostics can run after a kernel stack overflow.

## Run

With Nix and a `nixpkgs` channel, run `make nix-run`. With rustup and
`qemu-system-x86_64` on your PATH, run `cargo run --release` from the repository root.
Rustup reads the pinned nightly, components and target from `rust-toolchain.toml`.
The first build downloads and compiles the BIOS bootloader stages.

Press a key to see its PS/2 scan code, unshifted US ASCII value and character.
The CPU sleeps between keyboard and timer interrupts. The readout ignores key releases.
Single-byte codes are decimal.
Extended codes include the prefix in hexadecimal. For example, slash displays
`53` and keypad divide displays `0xE035`.

Press **a** to arm the interrupt test, then **b** to issue `int 0`.
The divide error handler prints a kernel panic and halts the CPU. Reset QEMU
to start again. Before the test is armed, **b** behaves like any other letter.

Press **F2** for processor, boot memory and framebuffer details. The uptime
readout and hardware interrupt counts refresh once a second. Keyboard IRQs
include releases and extended scan bytes, so their count can exceed the
number of keys pressed. **F1** returns to the keyboard and disarms the test.

Press **F3** to open the console. At the `nul>` prompt, Tab completes a
command name. Press Tab again to cycle through matches. Type `help` to list
commands, `cpu`, `mem` or `video` for hardware details, `uptime` for elapsed
kernel time, or `irqs` for interrupt counts. Use `echo` to print text or
`clear` to clear the output.
Use Left, Right, Home and End to move, Backspace
and Delete to edit, and Esc to clear the line. Up and Down browse the last 16
commands. Moving past the newest entry restores your draft and cursor.
Both Shift keys and Caps Lock work in the console with the US layout.
Page Up and Page Down browse the last 64 lines of output without changing
your draft. A new command jumps to the latest output. Switching views keeps
the current scroll position and unfinished input.

Ctrl+A and Ctrl+E move to the start and end of the line. Ctrl+U and Ctrl+K
delete from the cursor to the start or end. Ctrl+W removes the previous word,
Ctrl+C cancels the draft and Ctrl+L clears the output while keeping the draft.

Use `pci` in the console to list bus 00. To inspect another bus or a specific
slot, enter hexadecimal numbers such as `pci 01` or `pci 00 1f`. Each row shows
the bus, slot, function, vendor and device IDs, and PCI class. The command
reads configuration registers without changing device settings.

Press **F4** for the physical memory map. Addresses are hexadecimal, end
addresses are exclusive and sizes are in bytes. Use Page Up, Page Down, Home
and End to browse long maps. Firmware entries retain their original type tags.
In F3, `mem 0x100000` looks up the region containing that physical address.
It only consults the boot map and does not dereference the address.

To see panic diagnostics even when the framebuffer cannot be used, run
`cargo run --release -- -serial stdio` in the Nix shell. NUL-7 writes the
halt reason to the bootloader's COM1 port. CPU exceptions also report the
vector, saved instruction and stack pointers, and flags. Page faults include
the faulting linear address from CR2.

## Boot from CD

Use an x86-64 virtual machine with legacy BIOS firmware. Attach the ISO as
a CD and boot from it. No hard drive is required.

```sh
qemu-system-x86_64 -m 256 -boot d -cdrom NUL-7-x86_64-bios.iso
```

Run `nix-shell --run 'make iso'` to build the ISO and its SHA-256 checksum in
`build/`. Use `make iso-test` in the Nix shell to build and run the QEMU tests
from the CD alone.

The CD uses ISOLINUX and MEMDISK to boot the disk image from RAM. MEMDISK
changes the global descriptor table during BIOS reads, so the ISO build
reloads the bootloader's table before entering protected mode. This change
applies only to a temporary copy of the bootloader. The kernel is unchanged.

## Build and test

- `make` writes the bootable raw disk image to `build/os.bin`.
- `make kern` builds just the kernel ELF for `x86_64-unknown-none`.
- `make debug` starts QEMU paused with its GDB server on port 1234.
- `make test` runs the host tests.
- `make boot-test` boots the BIOS image in headless QEMU and checks the
  keyboard, interrupt handling, screen contents, serial output and CPU halt.
- `nix-shell --run 'make check'` runs both test suites, formatting checks and
  Clippy for the host and bare-metal kernel.

The root crate packages the kernel with the Rust `bootloader` crate and runs
QEMU. The [kernel entry point](kernel/src/main.rs) connects the hardware to
the [demo](kernel/src/demo.rs). The original C sources in
[kernel/oldsrc](kernel/oldsrc) are kept for reference.
