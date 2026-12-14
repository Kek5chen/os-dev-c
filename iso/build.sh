#!/bin/sh
set -eu

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
disc="$work/disc"
loader="$work/bootloader"
stage="$loader/bios/stage-2"
mkdir -p target/iso-sources "$stage" "$disc/isolinux" "$disc/source" build

fetch() {
    archive="target/iso-sources/${1##*/}"
    if [ -f "$archive" ]; then
        file="$archive"
    else
        file="$work/${1##*/}"
        curl -fsSL "$1" -o "$file" || return 1
    fi
    printf '%s  %s\n' "$2" "$file" | shasum -a 256 -c - >&2 || return 1
    if [ "$file" != "$archive" ]; then
        mv "$file" "$archive" || return 1
    fi
    printf '%s\n' "$archive"
}

crates=https://static.crates.io/crates
bootloader=$(fetch "$crates/bootloader/bootloader-0.11.10.crate" \
    718ebb60a92a2e37f9c6c6ab26f0adfd117aa6f1a8cd08d07bbd5a7762ff0812)
stage2=$(fetch "$crates/bootloader-x86_64-bios-stage-2/bootloader-x86_64-bios-stage-2-0.11.10.crate" \
    e49e9c3b90d1e1b92e2402cdca1a0c6e6e28f0cf429b92cdb4caef006dc04adc)
syslinux=$(fetch https://mirrors.edge.kernel.org/pub/linux/utils/boot/syslinux/syslinux-6.03.tar.xz \
    26d3986d2bea109d5dc0e4f8c4822a459276cf021125e8c9f23c3cca5d8c850e)

tar -xzf "$bootloader" -C "$loader" --strip-components=1
tar -xzf "$stage2" -C "$stage" --strip-components=1
cat >> "$loader/Cargo.toml" <<'EOF'

[lints.rust]
unexpected_cfgs = { level = "warn", check-cfg = ['cfg(docsrs_dummy_build)'] }
EOF

# MEMDISK installs its own GDT during BIOS reads. Reload ours before the far jump.
mode="$stage/src/protected_mode.rs"
sed 's/unsafe { asm!("cli") };/GDT.clear_interrupts_and_load();/' "$mode" > "$work/mode.rs"
mv "$work/mode.rs" "$mode"
image=$(cargo --config "paths=['$loader']" run --locked --release -- --image)
cp "$image" "$disc/os.img"
cp "$loader/LICENSE-MIT" "$disc/source/bootloader-license.txt"

tar -xJf "$syslinux" -C "$work" syslinux-6.03/COPYING \
    syslinux-6.03/bios/core/isolinux.bin syslinux-6.03/bios/memdisk/memdisk \
    syslinux-6.03/bios/com32/elflink/ldlinux/ldlinux.c32
bios="$work/syslinux-6.03/bios"
cp "$bios/core/isolinux.bin" "$bios/memdisk/memdisk" "$bios/com32/elflink/ldlinux/ldlinux.c32" \
    iso/isolinux.cfg "$disc/isolinux/"
cp "$syslinux" "$work/syslinux-6.03/COPYING" "$disc/source/"

xorriso -as mkisofs -quiet -V NUL_7 -r -b isolinux/isolinux.bin -c isolinux/boot.cat \
    -no-emul-boot -boot-load-size 4 -boot-info-table -o "$work/boot.iso" "$disc"
mv "$work/boot.iso" "build/$1"
