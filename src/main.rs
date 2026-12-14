use std::{env, io, process::Command};

fn main() -> io::Result<()> {
    let image = env!("BIOS_PATH");
    let mut args = env::args_os().skip(1).peekable();
    if args.peek().is_some_and(|arg| arg == "--image") {
        println!("{image}");
        return Ok(());
    }

    let status = Command::new("qemu-system-x86_64")
        .arg("-drive")
        .arg(format!("format=raw,file={image}"))
        .args(args)
        .status()?;
    if !status.success() {
        return Err(io::Error::other(format!("QEMU exited with {status}")));
    }
    Ok(())
}
