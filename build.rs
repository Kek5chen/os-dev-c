use std::{env, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let kernel = PathBuf::from(
        env::var_os("CARGO_BIN_FILE_OSDEV_KERNEL_osdev-kernel")
            .expect("Cargo provides the osdev-kernel binary artifact"),
    );
    let image = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo sets OUT_DIR")).join("os.bin");
    bootloader::BiosBoot::new(&kernel).create_disk_image(&image)?;

    println!("cargo:rerun-if-changed={}", kernel.display());
    println!("cargo:rustc-env=BIOS_PATH={}", image.display());
    Ok(())
}
