use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

const SIZE: usize = 1024;

fn set_px(buf: &mut [u8], x: i32, y: i32, rgba: [u8; 4]) {
    if x < 0 || y < 0 || x >= SIZE as i32 || y >= SIZE as i32 {
        return;
    }
    let idx = ((y as usize) * SIZE + (x as usize)) * 4;
    buf[idx..idx + 4].copy_from_slice(&rgba);
}

#[allow(clippy::too_many_arguments)]
fn fill_rounded_rect(
    buf: &mut [u8],
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    r_tl: i32,
    r_tr: i32,
    r_bl: i32,
    r_br: i32,
    rgba: [u8; 4],
) {
    for y in y0..=y1 {
        for x in x0..=x1 {
            let inside = if x < x0 + r_tl && y < y0 + r_tl {
                let dx = x - (x0 + r_tl);
                let dy = y - (y0 + r_tl);
                dx * dx + dy * dy <= r_tl * r_tl
            } else if x > x1 - r_tr && y < y0 + r_tr {
                let dx = x - (x1 - r_tr);
                let dy = y - (y0 + r_tr);
                dx * dx + dy * dy <= r_tr * r_tr
            } else if x < x0 + r_bl && y > y1 - r_bl {
                let dx = x - (x0 + r_bl);
                let dy = y - (y1 - r_bl);
                dx * dx + dy * dy <= r_bl * r_bl
            } else if x > x1 - r_br && y > y1 - r_br {
                let dx = x - (x1 - r_br);
                let dy = y - (y1 - r_br);
                dx * dx + dy * dy <= r_br * r_br
            } else {
                true
            };
            if inside {
                set_px(buf, x, y, rgba);
            }
        }
    }
}

fn fill_circle(buf: &mut [u8], cx: i32, cy: i32, r: i32, rgba: [u8; 4]) {
    let r2 = r * r;
    for y in (cy - r)..=(cy + r) {
        for x in (cx - r)..=(cx + r) {
            let dx = x - cx;
            let dy = y - cy;
            if dx * dx + dy * dy <= r2 {
                set_px(buf, x, y, rgba);
            }
        }
    }
}

fn fill_capsule(buf: &mut [u8], x0: i32, y0: i32, x1: i32, y1: i32, r: i32, rgba: [u8; 4]) {
    let steps = 40;
    for i in 0..=steps {
        let cx = x0 + (x1 - x0) * i / steps;
        let cy = y0 + (y1 - y0) * i / steps;
        fill_circle(buf, cx, cy, r, rgba);
    }
}

fn main() {
    let out_path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "dist/icon_1024.png".to_string());
    if let Some(parent) = Path::new(&out_path).parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).expect("create icon parent directory");
        }
    }

    let mut buf = vec![0u8; SIZE * SIZE * 4];

    // DMG-01 outer shell (with iconic rounded bottom-right corner)
    fill_rounded_rect(
        &mut buf,
        128,
        56,
        896,
        968,
        52,
        52,
        52,
        168,
        [0x8E, 0x8A, 0x7E, 0xFF],
    );
    fill_rounded_rect(
        &mut buf,
        138,
        66,
        886,
        958,
        46,
        46,
        46,
        158,
        [0xD8, 0xD4, 0xC8, 0xFF],
    );

    // Top groove lines
    fill_rounded_rect(
        &mut buf,
        138,
        104,
        886,
        112,
        0,
        0,
        0,
        0,
        [0xB8, 0xB3, 0xA6, 0xFF],
    );

    // Dark gray screen lens
    fill_rounded_rect(
        &mut buf,
        192,
        134,
        832,
        534,
        24,
        24,
        24,
        76,
        [0x56, 0x54, 0x5D, 0xFF],
    );

    // Classic olive-green DMG LCD
    fill_rounded_rect(
        &mut buf,
        276,
        178,
        758,
        494,
        8,
        8,
        8,
        8,
        [0x9B, 0xBC, 0x0F, 0xFF],
    );
    // Subtle LCD inner pixel border & decorative blocks
    fill_rounded_rect(
        &mut buf,
        296,
        198,
        738,
        214,
        2,
        2,
        2,
        2,
        [0x30, 0x62, 0x30, 0xFF],
    );
    fill_rounded_rect(
        &mut buf,
        436,
        292,
        598,
        380,
        6,
        6,
        6,
        6,
        [0x30, 0x62, 0x30, 0xFF],
    );
    fill_rounded_rect(
        &mut buf,
        452,
        308,
        582,
        364,
        2,
        2,
        2,
        2,
        [0x0F, 0x38, 0x0F, 0xFF],
    );

    // Red battery LED
    fill_circle(&mut buf, 232, 316, 13, [0xD9, 0x26, 0x26, 0xFF]);

    // Matte black D-Pad cross
    fill_rounded_rect(
        &mut buf,
        272,
        604,
        336,
        780,
        10,
        10,
        10,
        10,
        [0x22, 0x22, 0x26, 0xFF],
    );
    fill_rounded_rect(
        &mut buf,
        216,
        660,
        392,
        724,
        10,
        10,
        10,
        10,
        [0x22, 0x22, 0x26, 0xFF],
    );
    fill_circle(&mut buf, 304, 692, 22, [0x16, 0x16, 0x19, 0xFF]);

    // Burgundy A/B buttons
    fill_circle(&mut buf, 646, 728, 46, [0x9B, 0x1B, 0x53, 0xFF]);
    fill_circle(&mut buf, 764, 668, 46, [0x9B, 0x1B, 0x53, 0xFF]);

    // Angled Start/Select pills
    fill_capsule(&mut buf, 412, 858, 466, 832, 13, [0x6A, 0x68, 0x70, 0xFF]);
    fill_capsule(&mut buf, 514, 858, 568, 832, 13, [0x6A, 0x68, 0x70, 0xFF]);

    // Speaker grille slots (bottom-right)
    for i in 0..5 {
        let sx = 684 + i * 34;
        let sy = 870 - i * 10;
        fill_capsule(
            &mut buf,
            sx,
            sy,
            sx + 22,
            sy + 52,
            6,
            [0x9E, 0x99, 0x8D, 0xFF],
        );
    }

    let file = File::create(&out_path).expect("create PNG file");
    let writer = BufWriter::new(file);
    let mut encoder = png::Encoder::new(writer, SIZE as u32, SIZE as u32);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut png_writer = encoder.write_header().expect("write PNG header");
    png_writer.write_image_data(&buf).expect("write PNG data");
}
