use super::registers::PpuRegisters;
use super::SCREEN_WIDTH;

#[derive(Clone, Copy)]
struct SpriteEntry {
    y: i16,
    x: i16,
    tile: u8,
    attr: u8,
    oam_idx: u8,
}

#[inline]
fn map_palette(palette: u8, color_id: u8) -> u8 {
    (palette >> (color_id * 2)) & 0x03
}

#[inline]
fn decode_tile_row(vram: &[u8], tile_addr: u16, pixel_x: u8) -> u8 {
    let b1 = vram[tile_addr as usize];
    let b2 = vram[(tile_addr + 1) as usize];
    let bit = 7 - (pixel_x & 7);
    let lo = (b1 >> bit) & 1;
    let hi = (b2 >> bit) & 1;
    (hi << 1) | lo
}

#[inline]
fn tile_data_addr(unsigned_mode: bool, tile_id: u8, row: u8) -> u16 {
    let base = if unsigned_mode {
        (tile_id as u16) * 16
    } else {
        (0x1000i32 + ((tile_id as i8) as i32) * 16) as u16
    };
    base + (row as u16) * 2
}

/// Renders one visible scanline (`ly` in `0..144`) into `line_out` (`160` DMG shade bytes `0..=3`).
/// Returns `true` if the Window rendered at least one pixel on this scanline.
pub fn render_scanline(
    regs: &PpuRegisters,
    vram: &[u8],
    oam: &[u8],
    window_line_counter: u8,
    line_out: &mut [u8],
) -> bool {
    let mut bg_raw_color = [0u8; SCREEN_WIDTH];
    let mut drew_window = false;

    if !regs.bg_win_enabled() {
        line_out.fill(map_palette(regs.bgp, 0));
    } else {
        // 1. Background layer
        let bg_map = regs.bg_tile_map_base();
        let bg_y = regs.ly.wrapping_add(regs.scy);
        let tile_row = (bg_y / 8) as u16;
        let pixel_y = bg_y % 8;
        let unsigned_data = regs.bg_win_unsigned_tile_data();

        for x in 0..SCREEN_WIDTH {
            let bg_x = (x as u8).wrapping_add(regs.scx);
            let tile_col = (bg_x / 8) as u16;
            let tile_id = vram[(bg_map + tile_row * 32 + tile_col) as usize];
            let addr = tile_data_addr(unsigned_data, tile_id, pixel_y);
            let color_id = decode_tile_row(vram, addr, bg_x % 8);
            bg_raw_color[x] = color_id;
            line_out[x] = map_palette(regs.bgp, color_id);
        }

        // 2. Window layer (uses internal window_line_counter, NOT ly - wy)
        if regs.window_enabled() && regs.ly >= regs.wy && regs.wx <= 166 {
            let win_map = regs.window_tile_map_base();
            let win_x_start = (regs.wx as i16) - 7;
            let tile_row = (window_line_counter / 8) as u16;
            let pixel_y = window_line_counter % 8;

            for x in 0..SCREEN_WIDTH {
                let rel_x = (x as i16) - win_x_start;
                if rel_x < 0 {
                    continue;
                }
                drew_window = true;
                let wx = rel_x as u8;
                let tile_col = (wx / 8) as u16;
                let tile_id = vram[(win_map + tile_row * 32 + tile_col) as usize];
                let addr = tile_data_addr(unsigned_data, tile_id, pixel_y);
                let color_id = decode_tile_row(vram, addr, wx % 8);
                bg_raw_color[x] = color_id;
                line_out[x] = map_palette(regs.bgp, color_id);
            }
        }
    }

    // 3. Sprites (OAM): max 10 per line, DMG priority = smaller X then lower OAM index
    if regs.obj_enabled() {
        let height: i16 = if regs.obj_tall() { 16 } else { 8 };
        let ly = regs.ly as i16;
        let mut sprites: Vec<SpriteEntry> = Vec::with_capacity(10);

        for i in 0..40u8 {
            let base = (i as usize) * 4;
            let sy = (oam[base] as i16) - 16;
            if ly >= sy && ly < sy + height {
                sprites.push(SpriteEntry {
                    y: sy,
                    x: (oam[base + 1] as i16) - 8,
                    tile: oam[base + 2],
                    attr: oam[base + 3],
                    oam_idx: i,
                });
                if sprites.len() == 10 {
                    break;
                }
            }
        }

        // Sort so lower X (and lower OAM index on tie) comes first.
        sprites.sort_by_key(|s| (s.x, s.oam_idx));

        // Draw in reverse priority order? Better: track which screen x has been claimed by a higher-priority non-transparent sprite!
        let mut sprite_claimed = [false; SCREEN_WIDTH];

        for sprite in sprites {
            let y_flip = (sprite.attr & 0x40) != 0;
            let x_flip = (sprite.attr & 0x20) != 0;
            let bg_priority = (sprite.attr & 0x80) != 0;
            let palette = if (sprite.attr & 0x10) != 0 {
                regs.obp1
            } else {
                regs.obp0
            };

            let mut row = (ly - sprite.y) as u8;
            if y_flip {
                row = (height as u8 - 1) - row;
            }

            let tile_id = if height == 16 {
                if row < 8 {
                    sprite.tile & 0xFE
                } else {
                    sprite.tile | 0x01
                }
            } else {
                sprite.tile
            };
            let tile_row_y = row & 7;
            let addr = (tile_id as u16) * 16 + (tile_row_y as u16) * 2;

            for px in 0..8i16 {
                let screen_x = sprite.x + px;
                if !(0..SCREEN_WIDTH as i16).contains(&screen_x) {
                    continue;
                }
                let sx = screen_x as usize;
                if sprite_claimed[sx] {
                    continue;
                }

                let tile_px = if x_flip { 7 - px } else { px } as u8;
                let color_id = decode_tile_row(vram, addr, tile_px);
                if color_id == 0 {
                    continue; // Color 0 is transparent
                }

                sprite_claimed[sx] = true;
                if !(bg_priority && bg_raw_color[sx] != 0) {
                    line_out[sx] = map_palette(palette, color_id);
                }
            }
        }
    }

    drew_window
}
