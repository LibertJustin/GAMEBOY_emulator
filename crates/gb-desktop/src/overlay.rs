use gb_core::{SCREEN_HEIGHT, SCREEN_WIDTH};
use minifb::{Key, KeyRepeat, Window};

use crate::input::{Action, KeybindConfig};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CaptureKind {
    Replace,
    Add,
}

/// On-screen interactive keybinding configurator rendered onto the 160x144 DMG buffer.
pub struct KeybindMenu {
    selected_idx: usize,
    capture_mode: Option<CaptureKind>,
    pub dirty: bool,
}

impl KeybindMenu {
    pub fn new() -> Self {
        Self {
            selected_idx: 0,
            capture_mode: None,
            dirty: false,
        }
    }

    /// Processes input for the keybind menu. Returns `true` while open, `false` to close.
    pub fn update(&mut self, window: &Window, config: &mut KeybindConfig) -> bool {
        if let Some(kind) = self.capture_mode {
            let pressed = window.get_keys_pressed(KeyRepeat::No);
            for key in pressed {
                if key == Key::Unknown {
                    continue;
                }
                if key == Key::Escape {
                    self.capture_mode = None;
                    return true;
                }
                let action = Action::ALL[self.selected_idx];
                match kind {
                    CaptureKind::Replace => config.set_keys(action, vec![key]),
                    CaptureKind::Add => config.add_key(action, key),
                }
                self.dirty = true;
                self.capture_mode = None;
                return true;
            }
            return true;
        }

        if window.is_key_pressed(Key::Escape, KeyRepeat::No) {
            return false;
        }
        if window.is_key_pressed(Key::Up, KeyRepeat::Yes) {
            self.selected_idx = if self.selected_idx == 0 {
                Action::COUNT - 1
            } else {
                self.selected_idx - 1
            };
        }
        if window.is_key_pressed(Key::Down, KeyRepeat::Yes) {
            self.selected_idx = (self.selected_idx + 1) % Action::COUNT;
        }
        if window.is_key_pressed(Key::Tab, KeyRepeat::No) {
            let next_layout = config.layout.next();
            *config = KeybindConfig::preset(next_layout);
            self.dirty = true;
        }
        if window.is_key_pressed(Key::Enter, KeyRepeat::No) {
            let shift = window.is_key_down(Key::LeftShift) || window.is_key_down(Key::RightShift);
            self.capture_mode = Some(if shift {
                CaptureKind::Add
            } else {
                CaptureKind::Replace
            });
            return true;
        }
        if window.is_key_pressed(Key::Right, KeyRepeat::No) {
            self.capture_mode = Some(CaptureKind::Add);
            return true;
        }
        if window.is_key_pressed(Key::Backspace, KeyRepeat::No)
            || window.is_key_pressed(Key::Delete, KeyRepeat::No)
        {
            let action = Action::ALL[self.selected_idx];
            let default_cfg = KeybindConfig::preset(config.layout);
            config.set_keys(action, default_cfg.keys(action).to_vec());
            self.dirty = true;
        }

        true
    }

    /// Renders the menu into `shades_out` (`160 * 144` DMG shade values `0..=3`).
    pub fn render(&self, config: &KeybindConfig, shades_out: &mut [u8]) {
        shades_out.fill(0);

        // Header bar (rows 0..24)
        fill_rect(shades_out, 0, 0, SCREEN_WIDTH, 22, 3);
        let header = format!("KEYBINDS <{}>", config.layout.display_name());
        draw_text(shades_out, 4, 3, &header, 0);
        draw_text(shades_out, 4, 13, "TAB:LAYOUT  ESC:SAVE", 1);

        // Scrolling list of 9 visible actions
        const VISIBLE: usize = 9;
        let start = if self.selected_idx + 1 > VISIBLE {
            (self.selected_idx + 1 - VISIBLE).min(Action::COUNT - VISIBLE)
        } else {
            0
        };

        for row in 0..VISIBLE {
            let idx = start + row;
            if idx >= Action::COUNT {
                break;
            }
            let action = Action::ALL[idx];
            let y = 26 + row * 11;
            let selected = idx == self.selected_idx;

            if selected {
                fill_rect(shades_out, 2, y - 1, SCREEN_WIDTH - 4, 9, 3);
            }

            let fg = if selected { 0 } else { 3 };
            let prefix = if selected { ">" } else { " " };
            let keys_str = if selected && self.capture_mode.is_some() {
                "PRESS A KEY...".to_string()
            } else {
                truncate_str(&config.format_action_keys(action).to_ascii_uppercase(), 15)
            };

            let line = format!("{prefix}{:<7} {keys_str}", action.short_label());
            draw_text(shades_out, 4, y, &line, fg);
        }

        // Footer bar
        fill_rect(shades_out, 0, 128, SCREEN_WIDTH, 16, 3);
        let footer = if self.capture_mode.is_some() {
            "PRESS KEY (ESC:CANCEL)"
        } else {
            "RET:SET  >:ADD  BS:RST"
        };
        draw_text(shades_out, 4, 133, footer, 0);
    }
}

/// Renders the standalone Home Launcher screen when no ROM is currently loaded.
pub fn render_home_screen(
    layout_name: &str,
    muted: bool,
    status_msg: Option<&str>,
    shades_out: &mut [u8],
) {
    shades_out.fill(0);

    // Header
    fill_rect(shades_out, 0, 0, SCREEN_WIDTH, 22, 3);
    draw_text(shades_out, 22, 7, "GAME BOY (DMG-01)", 0);

    // Decorative inner frame
    fill_rect(shades_out, 8, 30, SCREEN_WIDTH - 16, 2, 2);
    fill_rect(shades_out, 8, 120, SCREEN_WIDTH - 16, 2, 2);

    // Main call-to-action box
    fill_rect(shades_out, 14, 38, SCREEN_WIDTH - 28, 24, 3);
    draw_text(shades_out, 28, 42, "[ENTER] OR [O]", 0);
    draw_text(shades_out, 28, 52, "OPEN .GB ROM...", 1);

    // Quick controls
    draw_text(shades_out, 18, 72, "[F1] KEYBINDS", 3);
    draw_text(shades_out, 18, 84, "[P]  PALETTE", 3);
    let audio_line = if muted {
        "[M]  AUDIO: MUTED"
    } else {
        "[M]  AUDIO: ON"
    };
    draw_text(shades_out, 18, 96, audio_line, 3);
    draw_text(shades_out, 18, 108, "[ESC] QUIT", 2);

    // Footer bar
    fill_rect(shades_out, 0, 128, SCREEN_WIDTH, 16, 3);
    let footer = if let Some(msg) = status_msg {
        truncate_str(&msg.to_ascii_uppercase(), 25)
    } else {
        truncate_str(&format!("LAYOUT: {layout_name}  F2:OPEN"), 25)
    };
    draw_text(shades_out, 4, 133, &footer, 0);
}

fn truncate_str(s: &str, max_len: usize) -> String {
    if s.chars().count() <= max_len {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max_len.saturating_sub(2)).collect();
        out.push_str("..");
        out
    }
}

fn fill_rect(buf: &mut [u8], x: usize, y: usize, w: usize, h: usize, shade: u8) {
    for row in y..(y + h).min(SCREEN_HEIGHT) {
        let base = row * SCREEN_WIDTH;
        for col in x..(x + w).min(SCREEN_WIDTH) {
            buf[base + col] = shade;
        }
    }
}

fn draw_text(buf: &mut [u8], x: usize, y: usize, text: &str, shade: u8) {
    for (i, ch) in text.chars().enumerate() {
        let cx = x + i * 6;
        if cx + 5 > SCREEN_WIDTH {
            break;
        }
        draw_char(buf, cx, y, ch, shade);
    }
}

fn draw_char(buf: &mut [u8], x: usize, y: usize, ch: char, shade: u8) {
    let glyph = glyph_5x7(ch);
    for (row, &bits) in glyph.iter().enumerate() {
        let py = y + row;
        if py >= SCREEN_HEIGHT {
            break;
        }
        for col in 0..5 {
            if (bits & (1 << (4 - col))) != 0 {
                let px = x + col;
                if px < SCREEN_WIDTH {
                    buf[py * SCREEN_WIDTH + px] = shade;
                }
            }
        }
    }
}

/// Compact 5x7 bitmap font (each byte's lower 5 bits represent a row, MSB on left).
const fn glyph_5x7(ch: char) -> [u8; 7] {
    match ch {
        'A' => [0x0E, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'B' => [0x1E, 0x11, 0x11, 0x1E, 0x11, 0x11, 0x1E],
        'C' => [0x0E, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0E],
        'D' => [0x1C, 0x12, 0x11, 0x11, 0x11, 0x12, 0x1C],
        'E' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x1F],
        'F' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x10],
        'G' => [0x0E, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0F],
        'H' => [0x11, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'I' => [0x0E, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0E],
        'J' => [0x07, 0x02, 0x02, 0x02, 0x02, 0x12, 0x0C],
        'K' => [0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11],
        'L' => [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1F],
        'M' => [0x11, 0x1B, 0x15, 0x15, 0x11, 0x11, 0x11],
        'N' => [0x11, 0x19, 0x15, 0x13, 0x11, 0x11, 0x11],
        'O' => [0x0E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'P' => [0x1E, 0x11, 0x11, 0x1E, 0x10, 0x10, 0x10],
        'Q' => [0x0E, 0x11, 0x11, 0x11, 0x15, 0x12, 0x0D],
        'R' => [0x1E, 0x11, 0x11, 0x1E, 0x14, 0x12, 0x11],
        'S' => [0x0F, 0x10, 0x10, 0x0E, 0x01, 0x01, 0x1E],
        'T' => [0x1F, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        'U' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'V' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x0A, 0x04],
        'W' => [0x11, 0x11, 0x11, 0x15, 0x15, 0x1B, 0x11],
        'X' => [0x11, 0x11, 0x0A, 0x04, 0x0A, 0x11, 0x11],
        'Y' => [0x11, 0x11, 0x0A, 0x04, 0x04, 0x04, 0x04],
        'Z' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1F],
        '0' => [0x0E, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0E],
        '1' => [0x04, 0x0C, 0x04, 0x04, 0x04, 0x04, 0x0E],
        '2' => [0x0E, 0x11, 0x01, 0x02, 0x04, 0x08, 0x1F],
        '3' => [0x1F, 0x02, 0x04, 0x02, 0x01, 0x11, 0x0E],
        '4' => [0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02],
        '5' => [0x1F, 0x10, 0x1E, 0x01, 0x01, 0x11, 0x0E],
        '6' => [0x06, 0x08, 0x10, 0x1E, 0x11, 0x11, 0x0E],
        '7' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08],
        '8' => [0x0E, 0x11, 0x11, 0x0E, 0x11, 0x11, 0x0E],
        '9' => [0x0E, 0x11, 0x11, 0x0F, 0x01, 0x02, 0x0C],
        ':' => [0x00, 0x04, 0x04, 0x00, 0x04, 0x04, 0x00],
        '.' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x0C, 0x0C],
        ',' => [0x00, 0x00, 0x00, 0x00, 0x04, 0x04, 0x08],
        ';' => [0x00, 0x04, 0x04, 0x00, 0x04, 0x04, 0x08],
        '-' => [0x00, 0x00, 0x00, 0x1F, 0x00, 0x00, 0x00],
        '+' => [0x00, 0x04, 0x04, 0x1F, 0x04, 0x04, 0x00],
        '=' => [0x00, 0x00, 0x1F, 0x00, 0x1F, 0x00, 0x00],
        '/' => [0x01, 0x02, 0x02, 0x04, 0x08, 0x08, 0x10],
        '<' => [0x02, 0x04, 0x08, 0x10, 0x08, 0x04, 0x02],
        '>' => [0x08, 0x04, 0x02, 0x01, 0x02, 0x04, 0x08],
        '(' => [0x02, 0x04, 0x08, 0x08, 0x08, 0x04, 0x02],
        ')' => [0x08, 0x04, 0x02, 0x02, 0x02, 0x04, 0x08],
        '[' => [0x0E, 0x08, 0x08, 0x08, 0x08, 0x08, 0x0E],
        ']' => [0x0E, 0x02, 0x02, 0x02, 0x02, 0x02, 0x0E],
        '!' => [0x04, 0x04, 0x04, 0x04, 0x04, 0x00, 0x04],
        '\'' => [0x04, 0x04, 0x08, 0x00, 0x00, 0x00, 0x00],
        '_' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x1F],
        _ => [0x00; 7],
    }
}
