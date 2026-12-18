use std::path::Path;

use gb_core::GameBoy;

fn run_blargg_rom(rom_name: &str, max_frames: usize) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/roms")
        .join(rom_name);
    let rom = std::fs::read(&path).unwrap_or_else(|e| {
        panic!(
            "Failed to read {} (run ./scripts/fetch_test_roms.sh): {}",
            path.display(),
            e
        )
    });

    let mut gb = GameBoy::from_rom(rom).expect("valid test ROM");
    for _ in 0..max_frames {
        gb.run_frame();
        let out = gb.serial_output();
        if out.contains("Passed") || out.contains("Failed") {
            return out;
        }
    }
    gb.serial_output()
}

#[test]
fn blargg_cpu_instrs() {
    let out = run_blargg_rom("cpu_instrs.gb", 3600);
    assert!(
        out.contains("Passed"),
        "cpu_instrs did not pass. Output:\n{out}"
    );
}

#[test]
fn blargg_instr_timing() {
    let out = run_blargg_rom("instr_timing.gb", 600);
    assert!(
        out.contains("Passed"),
        "instr_timing did not pass. Output:\n{out}"
    );
}

#[test]
fn blargg_mem_timing() {
    let out = run_blargg_rom("mem_timing.gb", 600);
    assert!(
        out.contains("Passed"),
        "mem_timing did not pass. Output:\n{out}"
    );
}
