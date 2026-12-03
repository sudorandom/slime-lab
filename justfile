rom := "slime-lab.gba"
elf := "slime_gba/target/thumbv4t-none-eabi/release/slime_gba"

# Run core tests and build the verified GBA ROM
all: test rom

# Lint proto/slime/v1/save.proto and rebuild proto/descriptor.pb with buf
proto:
    buf lint
    buf build -o proto/descriptor.pb

# Regenerate Slime Lab pixel art graphics & 18157 Hz audio assets
assets:
    python3 tools/gen_assets.py

# Check Rust formatting across slime_core and slime_gba
fmt:
    cd slime_core && cargo fmt --check
    cd slime_gba && cargo fmt --check

# Run Clippy with warnings denied across both crates
clippy:
    cd slime_core && cargo clippy --all-targets -- -D warnings
    cd slime_gba && cargo clippy --release -- -D warnings

# Run core physics engine + OmniBuf wire conformance unit tests on host
test:
    cd slime_core && cargo test

# Build release GBA ELF binary
build:
    cd slime_gba && cargo build --release

# Package and verify release GBA ROM (slime-lab.gba)
rom: build
    agb-gbafix {{elf}} -p -t SLIMELAB -c ASLB -m 01 -o {{rom}}
    python3 tools/verify_rom_header.py {{rom}}

# Build ROM and launch in mGBA
run: rom
    /Applications/mGBA.app/Contents/MacOS/mGBA {{rom}}

# Inspect a GBA .sav file as JSON via the omnibuf CLI
inspect-save sav="slime-lab.sav":
    python3 tools/inspect_save.py {{sav}}

# Clean build artifacts and generated ROMs
clean:
    cd slime_core && cargo clean
    cd slime_gba && cargo clean
    rm -f {{rom}}
