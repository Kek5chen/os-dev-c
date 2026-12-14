KERNEL_ARGS := -p osdev-kernel --features bare-metal --target x86_64-unknown-none
ISO := NUL-7-x86_64-bios.iso

.PHONY: all kern run debug nix-run test boot-test iso iso-test check clean

all:
	@mkdir -p build
	@image=$$(cargo run --locked --release -- --image) && cp "$$image" build/os.bin

kern:
	cargo build --locked --release $(KERNEL_ARGS)

run:
	cargo run --locked --release

debug:
	cargo run --locked -- -s -S

nix-run:
	nix-shell --run "make run"

test:
	cargo test --locked --workspace

boot-test:
	cargo test --locked -p os --test boot -- --include-ignored

iso:
	sh iso/build.sh $(ISO)
	cd build && shasum -a 256 $(ISO) > $(ISO).sha256

iso-test: iso
	NUL7_TEST_ISO="$(CURDIR)/build/$(ISO)" $(MAKE) boot-test

check:
	cargo test --locked --workspace -- --include-ignored
	cargo fmt --all --check
	cargo clippy --locked --workspace --all-targets -- -D warnings
	cargo clippy --locked $(KERNEL_ARGS) -- -D warnings

clean:
	cargo clean
	$(RM) build/os.bin build/$(ISO) build/$(ISO).sha256
