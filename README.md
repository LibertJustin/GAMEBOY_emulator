# Game Boy (DMG-01) Emulator in Rust

An accurate, modular, cycle-ticked **Nintendo Game Boy (DMG-01)** emulator written in Rust, designed with a strict separation between the pure-Rust hardware core (`gb-core`) and the desktop frontend (`gb-desktop`).

---

## Table of Contents

1. [Architecture & Workspace Layout](#1-architecture--workspace-layout)
2. [Core Timing & M-Cycle Bus Model](#2-core-timing--m-cycle-bus-model)
3. [Memory Map & Cartridge Header](#3-memory-map--cartridge-header)
4. [Sharp LR35902 CPU](#4-sharp-lr35902-cpu)
5. [Interrupts & Cycle-Accurate Timers](#5-interrupts--cycle-accurate-timers)
6. [Picture Processing Unit (PPU)](#6-picture-processing-unit-ppu)
7. [Joypad & Serial Port](#7-joypad--serial-port)
8. [Memory Bank Controllers (MBC) & Battery Saves](#8-memory-bank-controllers-mbc--battery-saves)
9. [Audio Processing Unit (APU)](#9-audio-processing-unit-apu)
10. [Boot ROM, Save States & Debugging](#10-boot-rom-save-states--debugging)
11. [Test Suites & Verification](#11-test-suites--verification)
12. [Building & Running](#12-building--running)

---

## 1. Architecture & Workspace Layout

The project is structured as a Cargo workspace so hardware emulation remains 100% deterministic, headless-testable, and portable (e.g., future WebAssembly or debugger UI targets):

```text
.
├── Cargo.toml                  # Workspace manifest
├── README.md                   # This specification & roadmap
├── scripts/
│   └── fetch_test_roms.sh      # Downloads Blargg & dmg-acid2 test ROMs
└── crates/
    ├── gb-core/                # Pure-Rust DMG-01 hardware core (zero OS/window deps)
    │   ├── src/
    │   │   ├── lib.rs
    │   │   ├── gameboy.rs      # Top-level GameBoy struct, frame stepping & save states
    │   │   ├── bus.rs          # 16-bit address bus, I/O routing, M-cycle ticking, DMA
    │   │   ├── cpu/            # Sharp LR35902 CPU (registers, ALU, 512 opcodes, HALT bug)
    │   │   ├── interrupts.rs   # IE/IF registers & priority dispatch
    │   │   ├── timer.rs        # 16-bit DIV counter, falling-edge TIMA/TMA/TAC
    │   │   ├── ppu/            # Scanline PPU, tile decoding, window/sprite priority
    │   │   ├── apu/            # 512 Hz Frame Sequencer, 4 audio channels, downsampler
    │   │   ├── joypad.rs       # Active-low 2x4 button matrix (0xFF00)
    │   │   ├── serial.rs       # Serial port (0xFF01-0xFF02) + stdout capture
    │   │   └── cartridge/      # Header parser + ROM-only, MBC1, MBC2, MBC3+RTC, MBC5
    │   └── tests/              # Integration tests (Blargg, dmg-acid2, MBC)
    └── gb-desktop/             # Native desktop frontend
        └── src/
            └── main.rs         # CLI (clap), window/input (minifb), audio (cpal + ringbuf)
```

### Recommended Crates

| Crate | Purpose |
| :--- | :--- |
| `serde` / `bincode` | Instant save states (`F5` / `F9`) across `gb-core` structs |
| `minifb` | Cross-platform window, raw `u32` framebuffer blitting, keyboard input |
| `cpal` + `ringbuf` | Lock-free stereo `f32` audio output and frame-pacing sync |
| `clap` | Ergonomic CLI flags (`--scale`, `--palette`, `--boot-rom`, `--mute`, `--doctor`) |
| `png` *(dev-only)* | Pixel-exact comparison against `dmg-acid2` reference image |

---

## 2. Core Timing & M-Cycle Bus Model

* **Master Clock (T-cycles):** `4,194,304 Hz` (`4.19 MHz`).
* **Machine Cycle (M-cycle):** `1 M-cycle = 4 T-cycles` (`1,048,576 Hz`).
* **Frame Rate:** `59.7275 Hz` — exactly **`70,224` T-cycles per frame** (`154` scanlines × `456` T-cycles/line).

### Sub-Instruction M-Cycle Ticking

Returning total instruction cycles *after* an instruction completes is sufficient for `cpu_instrs`, **but fails `instr_timing` and `mem_timing`** because multi-byte instructions read/write hardware registers mid-instruction.

Instead, the bus exposes two CPU-facing accessors alongside a side-effect-free debugger reader:

* `bus.read_byte(addr) -> u8`: Pure inspection read (no clock advancement).
* `bus.cpu_read(addr) -> u8`: Advances hardware by 2 T-cycles, reads `addr` at `T2`, then advances the remaining 2 T-cycles (total 1 M-cycle).
* `bus.cpu_write(addr, val)`: Advances hardware by 2 T-cycles, commits `write_byte(addr, val)` at `T2`, then advances the remaining 2 T-cycles.
* Internal CPU delays (e.g., 16-bit `INC rr`, branch taken, `PUSH`, `CALL`, `ADD HL, rr`) explicitly call `bus.tick_m_cycle()`.

---

## 3. Memory Map & Cartridge Header

### 3.1 16-Bit Address Space (`0x0000–0xFFFF`)

| Address Range | Size | Name | Notes |
| :--- | :--- | :--- | :--- |
| `0x0000–0x00FF` | 256 B | Boot ROM *(optional)* | Overlaid on ROM Bank 00 until `0xFF50` is written |
| `0x0000–0x3FFF` | 16 KB | ROM Bank 00 | Fixed from cartridge (switchable in MBC1 Mode 1) |
| `0x4000–0x7FFF` | 16 KB | ROM Bank 01–NN | Switchable via Memory Bank Controller (MBC) |
| `0x8000–0x9FFF` | 8 KB | Video RAM (VRAM) | Tile data & background/window maps (locked during Mode 3) |
| `0xA000–0xBFFF` | 8 KB | External RAM | Cartridge SRAM or MBC3 RTC registers |
| `0xC000–0xDFFF` | 8 KB | Work RAM (WRAM) | General-purpose system RAM |
| `0xE000–0xFDFF` | — | Echo RAM | Mirror of `0xC000–0xDDFF` |
| `0xFE00–0xFE9F` | 160 B | OAM (Sprite Table) | 40 sprites × 4 bytes (locked during Modes 2 & 3) |
| `0xFEA0–0xFEFF` | — | Not Usable | Writes ignored; reads return `0xFF` |
| `0xFF00–0xFF7F` | 128 B | I/O Registers | Joypad, Serial, Timer, APU, PPU, Boot ROM unmap |
| `0xFF80–0xFFFE` | 127 B | High RAM (HRAM) | Fast CPU-accessible RAM during OAM DMA transfers |
| `0xFFFF` | 1 B | Interrupt Enable (`IE`) | Bitmask enabling hardware interrupts |

### 3.2 Cartridge Header (`0x0100–0x014F`)

* `0x0134–0x0143`: Game Title (ASCII).
* `0x0147`: Cartridge Type (`0x00` ROM-only, `0x01–0x03` MBC1, `0x05–0x06` MBC2, `0x0F–0x13` MBC3, `0x19–0x1E` MBC5).
* `0x0148`: ROM Size (`32 KB << value`, e.g., `0x00` = 2 banks, `0x01` = 4 banks, ..., `0x08` = 512 banks).
* `0x0149`: External RAM Size (`0x00` = None, `0x02` = 8 KB, `0x03` = 32 KB, `0x04` = 128 KB, `0x05` = 64 KB).

---

## 4. Sharp LR35902 CPU

The Sharp LR35902 is a little-endian hybrid of the Intel 8080 and Zilog Z80.

### 4.1 Registers & Post-Boot State

* **8-bit registers:** `A`, `F`, `B`, `C`, `D`, `E`, `H`, `L`
* **16-bit pairs:** `AF`, `BC`, `DE`, `HL`
* **Special 16-bit registers:** `SP` (Stack Pointer), `PC` (Program Counter)
* **Flags (`F`):** Only bits 7–4 are writable; bits 3–0 are **always `0`** (enforced on `POP AF` and all writes to `F`):
  * Bit 7: `Z` (Zero)
  * Bit 6: `N` (Subtraction)
  * Bit 5: `H` (Half-Carry — carry/borrow between bit 3 and bit 4)
  * Bit 4: `C` (Carry)

When skipping the Boot ROM, registers start at the DMG-01 post-boot state:
`AF = 0x01B0`, `BC = 0x0013`, `DE = 0x00D8`, `HL = 0x014D`, `SP = 0xFFFE`, `PC = 0x0100`.

### 4.2 Instruction Set & Critical Edge Cases

* **512 Opcodes:** 256 unprefixed (`0x00–0xFF`) + 256 `0xCB`-prefixed bitwise opcodes (`RLC`, `RRC`, `RL`, `RR`, `SLA`, `SRA`, `SWAP`, `SRL`, `BIT`, `RES`, `SET`).
* **`RLCA` / `RRCA` / `RLA` / `RRA`:** Unprefixed accumulator rotates **always clear `Z = 0`**, unlike their `0xCB` counterparts.
* **`DAA` (`0x27`):** Binary-Coded Decimal (BCD) adjustment using `A`, `N`, `H`, and `C`.
* **`ADD SP, e8` (`0xE8`) & `LD HL, SP+e8` (`0xF8`):** Force `Z = 0, N = 0`; compute `H` (bit 3→4) and `C` (bit 7→8) on the **unsigned** low byte `(SP & 0xFF) + (e8 as u8 as u16)`.
* **`EI` Delay:** `EI` enables `IME` **after the following instruction completes** (`DI` disables `IME` immediately).
* **`HALT` & HALT Bug:**
  * `HALT` wakes up whenever `(IE & IF & 0x1F) != 0`, **even when `IME == false`**.
  * If `HALT` executes while `IME == false` and an interrupt is already pending, the **HALT bug** triggers: the next instruction fetch reads `(PC)` without incrementing `PC`.

---

## 5. Interrupts & Cycle-Accurate Timers

### 5.1 Interrupts (`IE` = `0xFFFF`, `IF` = `0xFF0F`)

Bits 5–7 of `IF` always read back as `1` (`0xE0 | (if_reg & 0x1F)`). Priority order:

1. Bit 0: **V-Blank** (`0x0040`)
2. Bit 1: **LCD STAT** (`0x0048`)
3. Bit 2: **Timer** (`0x0050`)
4. Bit 3: **Serial** (`0x0058`)
5. Bit 4: **Joypad** (`0x0060`)

Servicing an interrupt clears `IME`, clears the corresponding `IF` bit, consumes **5 M-cycles (20 T-cycles)** (2 internal ticks, 2 stack pushes for `PC`, 1 internal tick), and jumps to the handler vector.

### 5.2 Cycle-Accurate Timer (`0xFF04–0xFF07`)

* **`DIV` (`0xFF04`):** Upper 8 bits of a 16-bit internal system counter (`internal_counter >> 8`) incrementing every T-cycle. Writing any value resets the entire 16-bit counter to `0`.
* **`TAC` (`0xFF07`):** Upper 5 bits read `1`. Bit 2 = Timer Enable; Bits 0–1 select the tapped counter bit (`00` = bit 9 / 4096 Hz, `01` = bit 3 / 262144 Hz, `10` = bit 5 / 65536 Hz, `11` = bit 7 / 16384 Hz).
* **Falling-Edge Detector:** `TIMA` (`0xFF05`) increments on a `1 → 0` transition of `(tac_enabled && selected_counter_bit)`—including transitions caused by resetting `DIV` or changing `TAC`.
* **4-T-Cycle Overflow Reload:** When `TIMA` overflows (`0xFF → 0x00`), it stays `0x00` for 4 T-cycles before reloading `TMA` (`0xFF06`) and requesting `Interrupt::Timer` (unless `TIMA` is written during that 4-T-cycle window).

---

## 6. Picture Processing Unit (PPU)

* **Resolution:** `160 × 144` pixels, 4 DMG shades (`0..=3`, 2 bits per pixel).
* **Scanline Timing (`456` T-cycles/line, `154` lines/frame):**
  * **Lines `0–143` (Visible):**
    * **Mode 2 (OAM Scan):** `80` T-cycles — selects up to 10 sprites intersecting `LY`.
    * **Mode 3 (Drawing):** `172` T-cycles — renders the scanline to the framebuffer.
    * **Mode 0 (H-Blank):** `204` T-cycles.
  * **Lines `144–153` (Mode 1 — V-Blank):** Requests V-Blank interrupt upon entering `LY = 144` and marks frame ready.

### PPU Registers & Accuracy Rules

* **`LCDC` (`0xFF40`):** LCD enable (bit 7), Window map (bit 6), Window enable (bit 5), BG/Win tile data area (bit 4), BG map (bit 3), Sprite size `8×8` vs `8×16` (bit 2), Sprite enable (bit 1), BG/Win master enable (bit 0).
  * When `LCDC` bit 7 is `0` (LCD disabled): `LY` resets to `0`, `STAT` mode resets to `0`, window line counter resets, and VRAM/OAM are unlocked.
* **`STAT` (`0xFF41`):** Bit 7 reads `1`; bit 2 reflects `LY == LYC`; bits 3–6 enable interrupt sources. All enabled sources OR into a single internal signal—**`Interrupt::Stat` fires only on a `0 → 1` rising edge**.
* **Window Internal Line Counter:** Uses an independent counter reset at V-Blank and incremented **only on scanlines where the Window actually renders ≥ 1 visible pixel** (not `LY - WY`).
* **DMG Sprite Priority & `8×16` Mode:**
  * Up to 10 sprites per scanline in OAM order.
  * Overlapping pixels prioritize **smaller X coordinate**, breaking ties by **lower OAM index**.
  * In `8×16` mode, bit 0 of the tile index is masked (`tile & 0xFE` for top half, `tile | 0x01` for bottom half, inverted when Y-flipped).
  * Color `0` is transparent; attribute bit 7 (`BG-over-OBJ`) hides the sprite behind non-zero raw BG/Window color IDs `1..=3`.
* **OAM DMA (`0xFF46`):** Writing `XX` copies 160 bytes from `0xXX00–0xXX9F` to `0xFE00–0xFE9F`.

---

## 7. Joypad & Serial Port

* **Joypad (`0xFF00`):** Active-low `2×4` matrix (`0 = pressed`, `1 = released`). Bits 7–6 read `1`. Bit 5 selects Action (`Start, Select, B, A`), Bit 4 selects D-Pad (`Down, Up, Left, Right`). Requests `Interrupt::Joypad` on a `1 → 0` transition of any selected button.
* **Serial (`0xFF01–0xFF02`):** `SB` (`0xFF01`) holds transfer data; writing `0x81` to `SC` (`0xFF02`) initiates an internal-clocked transfer, captures the byte to the serial buffer (used by Blargg test ROMs), clears bit 7 after 512 T-cycles, and requests `Interrupt::Serial`.

---

## 8. Memory Bank Controllers (MBC) & Battery Saves

| Mapper | Cartridge Type Codes | Capabilities |
| :--- | :--- | :--- |
| **ROM Only** | `0x00`, `0x08–0x09` | Up to 32 KB ROM, optional 8 KB RAM |
| **MBC1** | `0x01–0x03` | Up to 2 MB ROM / 32 KB RAM, Mode 0/1 banking, bank `0→1` translation |
| **MBC2** | `0x05–0x06` | Up to 256 KB ROM, built-in `512 × 4-bit` RAM (`0xF0 \| nibble`), `addr & 0x0100` select |
| **MBC3** | `0x0F–0x13` | Up to 2 MB ROM / 32 KB RAM + Real-Time Clock (`0x08–0x0C`) with `0x00→0x01` latching |
| **MBC5** | `0x19–0x1E` | Up to 8 MB ROM (9-bit bank, bank `0` allowed) / 128 KB RAM |

Cartridges with a battery flag (`0x03`, `0x06`, `0x09`, `0x0F`, `0x10`, `0x13`, `0x1B`, `0x1E`) automatically load `<rom>.sav` on startup and flush `<rom>.sav` on exit.

---

## 9. Audio Processing Unit (APU)

Runs at `4,194,304 Hz` and downsamples stereo `f32` samples to the host audio device rate (e.g., `44,100` or `48,000 Hz`) with a DC-blocking high-pass filter:

* **512 Hz Frame Sequencer:** Clocked every `8,192` T-cycles (steps `0..=7`):
  * Length Counters (`256 Hz`): steps `0, 2, 4, 6`
  * Ch1 Frequency Sweep (`128 Hz`): steps `2, 6`
  * Volume Envelopes (`64 Hz`): step `7`
* **4 Channels:**
  1. **Channel 1 (`NR10–NR14`):** Square wave (12.5% / 25% / 50% / 75% duty) with frequency sweep & volume envelope.
  2. **Channel 2 (`NR21–NR24`):** Square wave with volume envelope.
  3. **Channel 3 (`NR30–NR34` + `0xFF30–0xFF3F`):** Programmable 32×4-bit Wave RAM playback.
  4. **Channel 4 (`NR41–NR44`):** White noise via 15-bit / 7-bit Linear Feedback Shift Register (LFSR).
* **Master Control:** `NR50` (left/right volume), `NR51` (channel stereo panning), `NR52` (master APU power & live channel status bits).

---

## 10. Boot ROM, Save States & Debugging

* **Optional Boot ROM (`--boot-rom`):** Maps a 256-byte DMG boot ROM at `0x0000–0x00FF` until `0xFF50` is written; defaults to post-boot state when omitted.
* **Save States:** Full `serde` serialization (`F5` quick-save / `F9` quick-load to `<rom>.state`).
* **Game Boy Doctor Trace (`--doctor`):** Emits per-instruction `A:.. F:.. B:.. C:.. D:.. E:.. H:.. L:.. SP:.. PC:.. PCMEM:..` lines for instant CPU trace diffing.

---

## 11. Test Suites & Verification

Fetch the standard hardware test ROMs with:

```sh
./scripts/fetch_test_roms.sh
```

Run all unit and hardware integration tests:

```sh
cargo test --workspace
```

Verified hardware test suites:
* `blargg/cpu_instrs` (all 11 CPU instruction & HALT/flag tests)
* `blargg/instr_timing` (sub-instruction cycle timing)
* `blargg/mem_timing` (memory read/write cycle alignment)
* `dmg-acid2` (pixel-exact `160×144` PPU layering, window counter, and sprite priority check against `reference-dmg.png`)

---

## 12. Building & Running

Launch with a ROM from the terminal, or launch with no arguments to open the **Home Launcher** (`Enter` or `O` opens a native OS file picker; `F2` or `Cmd+O` / `Ctrl+O` switches ROMs anytime in-game):

```sh
cargo run --release -p gb-desktop
# or directly with a ROM:
cargo run --release -p gb-desktop -- path/to/rom.gb
```

### CLI Options

```text
gb-desktop [ROM] [OPTIONS]
  --scale <1..8>         Window integer scale factor (default: 4)
  --palette <NAME>       Color palette: classic | pocket | light | bgb (default: classic)
  --layout <LAYOUT>      Keyboard layout: auto | azerty | qwerty | qwertz (default: auto)
  --keybinds <PATH>      Path to persistent keybindings TOML file
  --bind <ACTION=KEYS>   Override any binding (e.g. --bind up=Z,Up --bind b=W)
  --configure-keys       Open the interactive on-screen keybind configurator
  --print-keys           Print the resolved keybindings TOML and exit
  --boot-rom <PATH>      Optional 256-byte DMG boot ROM
  --mute                 Start with audio muted
  --doctor               Print Game Boy Doctor CPU trace to stdout
```

### Choosing Your Keyboard Layout & Customizing Keybinds

* **Automatic & Preset Layouts:** On startup, `--layout auto` detects your OS layout (macOS / Linux) and translates physical key positions accurately for **AZERTY**, **QWERTY**, or **QWERTZ**. You can also force a layout explicitly (saved to `keybinds.toml`):
  ```sh
  cargo run --release -p gb-desktop -- --layout azerty path/to/rom.gb
  ```
* **Interactive On-Screen Configurator (`F1` or `--configure-keys`):** Press `F1` at any time in-game (or run `cargo run -p gb-desktop -- --configure-keys`) to open the visual keybind menu:
  * `Up`/`Down`: Select action
  * `Tab`: Switch layout preset (`AZERTY` / `QWERTY` / `QWERTZ`)
  * `Enter`: Press any key to replace binding (`Right` or `Shift+Enter`: add secondary key)
  * `Backspace`: Reset selected action to layout default
  * `Esc`: Save to `keybinds.toml` and return to game
* **CLI Overrides & Config File:** Pass `--bind a=Space,K` or edit `keybinds.toml` directly using the key labels printed on your keyboard.

### Default Controls (AZERTY vs QWERTY)

| Action | AZERTY Default | QWERTY Default |
| :--- | :--- | :--- |
| **D-Pad (Up / Left / Down / Right)** | `Z` / `Q` / `S` / `D` *(or Arrow Keys)* | `W` / `A` / `S` / `D` *(or Arrow Keys)* |
| **A** Button | `X` / `K` | `X` / `K` |
| **B** Button | `W` / `J` | `Z` / `J` |
| **Start** | `Enter` | `Enter` |
| **Select** | `Right Shift` / `Backspace` | `Right Shift` / `Backspace` |
| **Turbo (Fast-Forward)** | `Space` *(hold)* | `Space` *(hold)* |
| **Cycle DMG Palette** | `P` | `P` |
| **Mute / Unmute Audio** | `M` | `M` |
| **Quick Save / Load State** | `F5` / `F9` | `F5` / `F9` |
| **Keybind Configurator** | `F1` | `F1` |
| **Open / Switch ROM** | `F2` / `Cmd+O` / `Ctrl+O` | `F2` / `Cmd+O` / `Ctrl+O` |
| **Save `.sav` and Exit** | `Esc` | `Esc` |

---

## 13. Standalone Packaging & Publishing Releases

### Build Standalone macOS App (`.app`, `.zip`, `.dmg`)

```sh
./scripts/package_macos.sh v0.1.0
```

Produces a universal (`arm64` + `x86_64`) ad-hoc signed `dist/Game Boy Emulator.app`, `dist/GameBoyEmulator-v0.1.0-macos-universal.zip`, and `dist/GameBoyEmulator-v0.1.0-macos-universal.dmg`.

### Cross-Compile Standalone Windows `x86_64` Package

```sh
./scripts/package_windows.sh v0.1.0
```

Produces `dist/GameBoyEmulator-v0.1.0-windows-x86_64.zip` containing `GameBoyEmulator.exe` (GUI subsystem, no background console window).

### Publish a GitHub Release

Push a `v*` tag to trigger [`.github/workflows/release.yml`](.github/workflows/release.yml), which builds both macOS and Windows binaries and publishes the GitHub Release with `SHA256SUMS.txt`:

```sh
git push origin main
git tag v0.1.0
git push origin v0.1.0
```

Alternatively, you can upload the locally built files from `dist/` (`GameBoyEmulator-v0.1.0-macos-universal.dmg`, `GameBoyEmulator-v0.1.0-macos-universal.zip`, `GameBoyEmulator-v0.1.0-windows-x86_64.zip`, and `SHA256SUMS.txt`) directly in GitHub's **Releases → Draft a new release** UI.
