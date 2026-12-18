#!/usr/bin/env bash
set -euo pipefail

DEST="crates/gb-core/tests/roms"
mkdir -p "$DEST"

echo "Downloading Blargg test ROMs..."
curl -fsSL -o "$DEST/cpu_instrs.gb" \
  "https://raw.githubusercontent.com/retrio/gb-test-roms/master/cpu_instrs/cpu_instrs.gb"
curl -fsSL -o "$DEST/instr_timing.gb" \
  "https://raw.githubusercontent.com/retrio/gb-test-roms/master/instr_timing/instr_timing.gb"
curl -fsSL -o "$DEST/mem_timing.gb" \
  "https://raw.githubusercontent.com/retrio/gb-test-roms/master/mem_timing/mem_timing.gb"

echo "Downloading dmg-acid2 test ROM and reference PNG..."
curl -fsSL -o "$DEST/dmg-acid2.gb" \
  "https://github.com/mattcurrie/dmg-acid2/releases/download/v1.0/dmg-acid2.gb"
curl -fsSL -o "$DEST/reference-dmg.png" \
  "https://raw.githubusercontent.com/mattcurrie/dmg-acid2/master/img/reference-dmg.png"

echo "All test ROMs downloaded to $DEST"
