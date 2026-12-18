use std::fs::File;
use std::path::Path;

use gb_core::{GameBoy, SCREEN_HEIGHT, SCREEN_WIDTH};

fn load_reference_shades(path: &Path) -> Vec<u8> {
    let mut decoder = png::Decoder::new(File::open(path).expect("reference-dmg.png exists"));
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder.read_info().expect("valid PNG header");
    let mut buf = vec![0u8; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).expect("valid PNG frame");
    assert_eq!(info.width as usize, SCREEN_WIDTH);
    assert_eq!(info.height as usize, SCREEN_HEIGHT);

    let bpp = match info.color_type {
        png::ColorType::Grayscale => 1,
        png::ColorType::GrayscaleAlpha => 2,
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
        other => panic!("Unexpected PNG color type: {other:?}"),
    };

    buf[..info.buffer_size()]
        .chunks_exact(bpp)
        .map(|px| match px[0] {
            0xE0..=0xFF => 0,
            0x80..=0xDF => 1,
            0x30..=0x7F => 2,
            0x00..=0x2F => 3,
        })
        .collect()
}

#[test]
fn dmg_acid2_pixel_exact() {
    let roms_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/roms");
    let rom = std::fs::read(roms_dir.join("dmg-acid2.gb"))
        .expect("dmg-acid2.gb exists (run ./scripts/fetch_test_roms.sh)");
    let expected = load_reference_shades(&roms_dir.join("reference-dmg.png"));

    let mut gb = GameBoy::from_rom(rom).expect("valid dmg-acid2 ROM");
    for _ in 0..120 {
        gb.run_frame();
    }

    let actual = gb.framebuffer();
    assert_eq!(actual.len(), expected.len());

    let mismatches: Vec<(usize, usize, u8, u8)> = actual
        .iter()
        .zip(expected.iter())
        .enumerate()
        .filter_map(|(i, (&a, &e))| {
            if a != e {
                Some((i % SCREEN_WIDTH, i / SCREEN_WIDTH, a, e))
            } else {
                None
            }
        })
        .collect();

    assert!(
        mismatches.is_empty(),
        "dmg-acid2 had {} pixel mismatches (first 10: {:?})",
        mismatches.len(),
        &mismatches[..mismatches.len().min(10)]
    );
}
