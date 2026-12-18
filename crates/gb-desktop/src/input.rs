use std::fmt::Write as _;

use clap::ValueEnum;
use gb_core::Button;
use minifb::{Key, KeyRepeat, Window};

/// Supported physical keyboard layouts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyboardLayout {
    Qwerty,
    Azerty,
    Qwertz,
}

/// CLI flag for selecting keyboard layout (`auto` detects the OS layout).
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum LayoutChoice {
    Auto,
    Azerty,
    Qwerty,
    Qwertz,
}

impl LayoutChoice {
    pub fn resolve(self) -> KeyboardLayout {
        match self {
            LayoutChoice::Auto => KeyboardLayout::detect_system(),
            LayoutChoice::Azerty => KeyboardLayout::Azerty,
            LayoutChoice::Qwerty => KeyboardLayout::Qwerty,
            LayoutChoice::Qwertz => KeyboardLayout::Qwertz,
        }
    }
}

impl KeyboardLayout {
    pub const fn as_str(self) -> &'static str {
        match self {
            KeyboardLayout::Qwerty => "qwerty",
            KeyboardLayout::Azerty => "azerty",
            KeyboardLayout::Qwertz => "qwertz",
        }
    }

    pub const fn display_name(self) -> &'static str {
        match self {
            KeyboardLayout::Qwerty => "QWERTY",
            KeyboardLayout::Azerty => "AZERTY",
            KeyboardLayout::Qwertz => "QWERTZ",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "qwerty" | "us" | "uk" | "en" => Some(KeyboardLayout::Qwerty),
            "azerty" | "fr" | "be" => Some(KeyboardLayout::Azerty),
            "qwertz" | "de" | "ch" | "at" => Some(KeyboardLayout::Qwertz),
            _ => None,
        }
    }

    pub const fn next(self) -> Self {
        match self {
            KeyboardLayout::Azerty => KeyboardLayout::Qwerty,
            KeyboardLayout::Qwerty => KeyboardLayout::Qwertz,
            KeyboardLayout::Qwertz => KeyboardLayout::Azerty,
        }
    }

    /// Best-effort detection of the host OS keyboard layout.
    pub fn detect_system() -> Self {
        #[cfg(target_os = "macos")]
        {
            if let Ok(output) = std::process::Command::new("defaults")
                .args(["read", "com.apple.HIToolbox", "AppleSelectedInputSources"])
                .output()
            {
                let text = String::from_utf8_lossy(&output.stdout).to_ascii_lowercase();
                if text.contains("french") || text.contains("belgian") || text.contains("azerty") {
                    return KeyboardLayout::Azerty;
                }
                if text.contains("german")
                    || text.contains("swiss")
                    || text.contains("austrian")
                    || text.contains("qwertz")
                {
                    return KeyboardLayout::Qwertz;
                }
            }
        }

        #[cfg(target_os = "linux")]
        {
            if let Ok(xkb) = std::env::var("XKB_DEFAULT_LAYOUT") {
                let lower = xkb.to_ascii_lowercase();
                if lower.starts_with("fr") || lower.starts_with("be") {
                    return KeyboardLayout::Azerty;
                }
                if lower.starts_with("de") || lower.starts_with("ch") || lower.starts_with("at") {
                    return KeyboardLayout::Qwertz;
                }
            }
            if let Ok(output) = std::process::Command::new("setxkbmap")
                .arg("-query")
                .output()
            {
                let text = String::from_utf8_lossy(&output.stdout).to_ascii_lowercase();
                for line in text.lines() {
                    if let Some(rest) = line.strip_prefix("layout:") {
                        let layout = rest.trim();
                        if layout.starts_with("fr") || layout.starts_with("be") {
                            return KeyboardLayout::Azerty;
                        }
                        if layout.starts_with("de")
                            || layout.starts_with("ch")
                            || layout.starts_with("at")
                        {
                            return KeyboardLayout::Qwertz;
                        }
                    }
                }
            }
        }

        KeyboardLayout::Qwerty
    }

    /// Translates a user-facing key label (e.g. `"Z"` on AZERTY) into the `minifb::Key`
    /// that `minifb` actually emits on this OS.
    pub fn label_to_key(self, label: &str) -> Result<Key, String> {
        let physical_ansi = cfg!(any(target_os = "macos", target_os = "windows"));
        self.label_to_key_mode(label, physical_ansi)
    }

    /// Translates a `minifb::Key` back into the user-facing key label for this layout.
    pub fn key_to_label(self, key: Key) -> &'static str {
        let physical_ansi = cfg!(any(target_os = "macos", target_os = "windows"));
        self.key_to_label_mode(key, physical_ansi)
    }

    /// Deterministic translation with explicit `physical_ansi` flag (macOS/Windows vs X11).
    pub fn label_to_key_mode(self, label: &str, physical_ansi: bool) -> Result<Key, String> {
        let norm = label.trim().to_ascii_lowercase();
        if physical_ansi {
            match self {
                KeyboardLayout::Azerty => match norm.as_str() {
                    "a" => return Ok(Key::Q),
                    "q" => return Ok(Key::A),
                    "z" => return Ok(Key::W),
                    "w" => return Ok(Key::Z),
                    "m" => return Ok(Key::Semicolon),
                    "," | "comma" => return Ok(Key::M),
                    ";" | "semicolon" => return Ok(Key::Comma),
                    ":" | "colon" => return Ok(Key::Period),
                    _ => {}
                },
                KeyboardLayout::Qwertz => match norm.as_str() {
                    "y" => return Ok(Key::Z),
                    "z" => return Ok(Key::Y),
                    _ => {}
                },
                KeyboardLayout::Qwerty => {}
            }
        }
        parse_base_key(&norm)
    }

    /// Deterministic reverse translation with explicit `physical_ansi` flag.
    pub fn key_to_label_mode(self, key: Key, physical_ansi: bool) -> &'static str {
        if physical_ansi {
            match self {
                KeyboardLayout::Azerty => match key {
                    Key::Q => return "A",
                    Key::A => return "Q",
                    Key::W => return "Z",
                    Key::Z => return "W",
                    Key::Semicolon => return "M",
                    Key::M => return "Comma",
                    Key::Comma => return "Semicolon",
                    Key::Period => return "Colon",
                    _ => {}
                },
                KeyboardLayout::Qwertz => match key {
                    Key::Z => return "Y",
                    Key::Y => return "Z",
                    _ => {}
                },
                KeyboardLayout::Qwerty => {}
            }
        }
        base_key_to_label(key)
    }
}

fn parse_base_key(norm: &str) -> Result<Key, String> {
    let key = match norm {
        "a" => Key::A,
        "b" => Key::B,
        "c" => Key::C,
        "d" => Key::D,
        "e" => Key::E,
        "f" => Key::F,
        "g" => Key::G,
        "h" => Key::H,
        "i" => Key::I,
        "j" => Key::J,
        "k" => Key::K,
        "l" => Key::L,
        "m" => Key::M,
        "n" => Key::N,
        "o" => Key::O,
        "p" => Key::P,
        "q" => Key::Q,
        "r" => Key::R,
        "s" => Key::S,
        "t" => Key::T,
        "u" => Key::U,
        "v" => Key::V,
        "w" => Key::W,
        "x" => Key::X,
        "y" => Key::Y,
        "z" => Key::Z,
        "0" | "key0" => Key::Key0,
        "1" | "key1" => Key::Key1,
        "2" | "key2" => Key::Key2,
        "3" | "key3" => Key::Key3,
        "4" | "key4" => Key::Key4,
        "5" | "key5" => Key::Key5,
        "6" | "key6" => Key::Key6,
        "7" | "key7" => Key::Key7,
        "8" | "key8" => Key::Key8,
        "9" | "key9" => Key::Key9,
        "f1" => Key::F1,
        "f2" => Key::F2,
        "f3" => Key::F3,
        "f4" => Key::F4,
        "f5" => Key::F5,
        "f6" => Key::F6,
        "f7" => Key::F7,
        "f8" => Key::F8,
        "f9" => Key::F9,
        "f10" => Key::F10,
        "f11" => Key::F11,
        "f12" => Key::F12,
        "up" => Key::Up,
        "down" => Key::Down,
        "left" => Key::Left,
        "right" => Key::Right,
        "enter" | "return" => Key::Enter,
        "space" => Key::Space,
        "tab" => Key::Tab,
        "backspace" => Key::Backspace,
        "escape" | "esc" => Key::Escape,
        "leftshift" | "lshift" => Key::LeftShift,
        "rightshift" | "rshift" => Key::RightShift,
        "leftctrl" | "lctrl" => Key::LeftCtrl,
        "rightctrl" | "rctrl" => Key::RightCtrl,
        "leftalt" | "lalt" => Key::LeftAlt,
        "rightalt" | "ralt" => Key::RightAlt,
        "," | "comma" => Key::Comma,
        ";" | "semicolon" => Key::Semicolon,
        "." | "period" => Key::Period,
        "/" | "slash" => Key::Slash,
        "-" | "minus" => Key::Minus,
        "=" | "equal" => Key::Equal,
        _ => return Err(format!("Unknown key name: '{norm}'")),
    };
    Ok(key)
}

fn base_key_to_label(key: Key) -> &'static str {
    match key {
        Key::A => "A",
        Key::B => "B",
        Key::C => "C",
        Key::D => "D",
        Key::E => "E",
        Key::F => "F",
        Key::G => "G",
        Key::H => "H",
        Key::I => "I",
        Key::J => "J",
        Key::K => "K",
        Key::L => "L",
        Key::M => "M",
        Key::N => "N",
        Key::O => "O",
        Key::P => "P",
        Key::Q => "Q",
        Key::R => "R",
        Key::S => "S",
        Key::T => "T",
        Key::U => "U",
        Key::V => "V",
        Key::W => "W",
        Key::X => "X",
        Key::Y => "Y",
        Key::Z => "Z",
        Key::Key0 => "0",
        Key::Key1 => "1",
        Key::Key2 => "2",
        Key::Key3 => "3",
        Key::Key4 => "4",
        Key::Key5 => "5",
        Key::Key6 => "6",
        Key::Key7 => "7",
        Key::Key8 => "8",
        Key::Key9 => "9",
        Key::F1 => "F1",
        Key::F2 => "F2",
        Key::F3 => "F3",
        Key::F4 => "F4",
        Key::F5 => "F5",
        Key::F6 => "F6",
        Key::F7 => "F7",
        Key::F8 => "F8",
        Key::F9 => "F9",
        Key::F10 => "F10",
        Key::F11 => "F11",
        Key::F12 => "F12",
        Key::Up => "Up",
        Key::Down => "Down",
        Key::Left => "Left",
        Key::Right => "Right",
        Key::Enter => "Enter",
        Key::Space => "Space",
        Key::Tab => "Tab",
        Key::Backspace => "Backspace",
        Key::Escape => "Escape",
        Key::LeftShift => "LeftShift",
        Key::RightShift => "RightShift",
        Key::LeftCtrl => "LeftCtrl",
        Key::RightCtrl => "RightCtrl",
        Key::LeftAlt => "LeftAlt",
        Key::RightAlt => "RightAlt",
        Key::Comma => "Comma",
        Key::Semicolon => "Semicolon",
        Key::Period => "Period",
        Key::Slash => "Slash",
        Key::Minus => "Minus",
        Key::Equal => "Equal",
        _ => "Unknown",
    }
}

/// All bindable emulator actions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
pub enum Action {
    Up = 0,
    Down = 1,
    Left = 2,
    Right = 3,
    A = 4,
    B = 5,
    Start = 6,
    Select = 7,
    Turbo = 8,
    Palette = 9,
    Mute = 10,
    QuickSave = 11,
    QuickLoad = 12,
    Configure = 13,
    Quit = 14,
}

impl Action {
    pub const COUNT: usize = 15;
    pub const ALL: [Action; Self::COUNT] = [
        Action::Up,
        Action::Down,
        Action::Left,
        Action::Right,
        Action::A,
        Action::B,
        Action::Start,
        Action::Select,
        Action::Turbo,
        Action::Palette,
        Action::Mute,
        Action::QuickSave,
        Action::QuickLoad,
        Action::Configure,
        Action::Quit,
    ];

    pub const fn config_name(self) -> &'static str {
        match self {
            Action::Up => "up",
            Action::Down => "down",
            Action::Left => "left",
            Action::Right => "right",
            Action::A => "a",
            Action::B => "b",
            Action::Start => "start",
            Action::Select => "select",
            Action::Turbo => "turbo",
            Action::Palette => "palette",
            Action::Mute => "mute",
            Action::QuickSave => "quick_save",
            Action::QuickLoad => "quick_load",
            Action::Configure => "configure",
            Action::Quit => "quit",
        }
    }

    pub const fn short_label(self) -> &'static str {
        match self {
            Action::Up => "UP",
            Action::Down => "DOWN",
            Action::Left => "LEFT",
            Action::Right => "RIGHT",
            Action::A => "BTN A",
            Action::B => "BTN B",
            Action::Start => "START",
            Action::Select => "SELECT",
            Action::Turbo => "TURBO",
            Action::Palette => "PALETTE",
            Action::Mute => "MUTE",
            Action::QuickSave => "SAVE",
            Action::QuickLoad => "LOAD",
            Action::Configure => "CONFIG",
            Action::Quit => "QUIT",
        }
    }

    pub fn from_name(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "up" => Some(Action::Up),
            "down" => Some(Action::Down),
            "left" => Some(Action::Left),
            "right" => Some(Action::Right),
            "a" | "btn_a" => Some(Action::A),
            "b" | "btn_b" => Some(Action::B),
            "start" => Some(Action::Start),
            "select" => Some(Action::Select),
            "turbo" => Some(Action::Turbo),
            "palette" => Some(Action::Palette),
            "mute" => Some(Action::Mute),
            "quick_save" | "save" => Some(Action::QuickSave),
            "quick_load" | "load" => Some(Action::QuickLoad),
            "configure" | "config" => Some(Action::Configure),
            "quit" | "exit" => Some(Action::Quit),
            _ => None,
        }
    }

    pub const fn gb_button(self) -> Option<Button> {
        match self {
            Action::Up => Some(Button::Up),
            Action::Down => Some(Button::Down),
            Action::Left => Some(Button::Left),
            Action::Right => Some(Button::Right),
            Action::A => Some(Button::A),
            Action::B => Some(Button::B),
            Action::Start => Some(Button::Start),
            Action::Select => Some(Button::Select),
            _ => None,
        }
    }
}

/// Resolved keybindings for a specific keyboard layout.
#[derive(Debug, Clone)]
pub struct KeybindConfig {
    pub layout: KeyboardLayout,
    bindings: [Vec<Key>; Action::COUNT],
}

impl KeybindConfig {
    pub fn preset(layout: KeyboardLayout) -> Self {
        let map = |labels: &[&str]| -> Vec<Key> {
            labels
                .iter()
                .filter_map(|l| layout.label_to_key(l).ok())
                .collect()
        };

        let [up, down, left, right, b, a]: [&[&str]; 6] = match layout {
            KeyboardLayout::Azerty => [
                &["Z", "Up"],
                &["S", "Down"],
                &["Q", "Left"],
                &["D", "Right"],
                &["W", "J"],
                &["X", "K"],
            ],
            KeyboardLayout::Qwerty => [
                &["W", "Up"],
                &["S", "Down"],
                &["A", "Left"],
                &["D", "Right"],
                &["Z", "J"],
                &["X", "K"],
            ],
            KeyboardLayout::Qwertz => [
                &["W", "Up"],
                &["S", "Down"],
                &["A", "Left"],
                &["D", "Right"],
                &["Y", "J"],
                &["X", "K"],
            ],
        };

        Self {
            layout,
            bindings: [
                map(up),
                map(down),
                map(left),
                map(right),
                map(a),
                map(b),
                map(&["Enter"]),
                map(&["RightShift", "Backspace"]),
                map(&["Space"]),
                map(&["P"]),
                map(&["M"]),
                map(&["F5"]),
                map(&["F9"]),
                map(&["F1"]),
                map(&["Escape"]),
            ],
        }
    }

    pub fn keys(&self, action: Action) -> &[Key] {
        &self.bindings[action as usize]
    }

    pub fn set_keys(&mut self, action: Action, keys: Vec<Key>) {
        self.bindings[action as usize] = keys;
    }

    pub fn add_key(&mut self, action: Action, key: Key) {
        let slot = &mut self.bindings[action as usize];
        if !slot.contains(&key) {
            if slot.len() >= 3 {
                slot.remove(0);
            }
            slot.push(key);
        }
    }

    pub fn is_down(&self, window: &Window, action: Action) -> bool {
        self.bindings[action as usize]
            .iter()
            .any(|&k| window.is_key_down(k))
    }

    pub fn is_pressed(&self, window: &Window, action: Action) -> bool {
        self.bindings[action as usize]
            .iter()
            .any(|&k| window.is_key_pressed(k, KeyRepeat::No))
    }

    pub fn format_action_keys(&self, action: Action) -> String {
        let labels: Vec<&str> = self.bindings[action as usize]
            .iter()
            .map(|&k| self.layout.key_to_label(k))
            .collect();
        if labels.is_empty() {
            "NONE".to_string()
        } else {
            labels.join(", ")
        }
    }

    pub fn summary_banner(&self) -> String {
        format!(
            "Keyboard layout: {} | D-Pad: {}/{}/{}/{} | A: {} | B: {} | Config: {}",
            self.layout.display_name(),
            self.format_action_keys(Action::Up),
            self.format_action_keys(Action::Left),
            self.format_action_keys(Action::Down),
            self.format_action_keys(Action::Right),
            self.format_action_keys(Action::A),
            self.format_action_keys(Action::B),
            self.format_action_keys(Action::Configure),
        )
    }

    /// Parses a CLI override like `up=Z,Up` or `b=W`.
    pub fn apply_cli_bind(&mut self, spec: &str) -> Result<(), String> {
        let (action_raw, keys_raw) = spec
            .split_once('=')
            .ok_or_else(|| format!("Invalid --bind '{spec}', expected ACTION=KEY1,KEY2"))?;
        let action = Action::from_name(action_raw)
            .ok_or_else(|| format!("Unknown action '{action_raw}' in --bind"))?;
        let keys = parse_key_list(self.layout, keys_raw)?;
        if keys.is_empty() {
            return Err(format!(
                "At least one key must be provided for '{}'",
                action.config_name()
            ));
        }
        self.set_keys(action, keys);
        Ok(())
    }

    pub fn to_toml(&self) -> String {
        let mut out = String::new();
        out.push_str("# Game Boy Emulator Keybindings\n");
        out.push_str("# Key names match your selected keyboard layout labels.\n");
        let _ = writeln!(out, "layout = \"{}\"\n", self.layout.as_str());

        out.push_str("[joypad]\n");
        for action in &Action::ALL[..8] {
            write_toml_binding(&mut out, self.layout, *action, self.keys(*action));
        }

        out.push_str("\n[hotkeys]\n");
        for action in &Action::ALL[8..] {
            write_toml_binding(&mut out, self.layout, *action, self.keys(*action));
        }
        out
    }

    pub fn from_toml(content: &str) -> Result<Self, String> {
        let mut layout = KeyboardLayout::Qwerty;
        let mut raw_entries: Vec<(Action, String)> = Vec::new();

        for (line_no, raw_line) in content.lines().enumerate() {
            let line = raw_line.split('#').next().unwrap_or("").trim();
            if line.is_empty() || line.starts_with('[') {
                continue;
            }
            let Some((key, val)) = line.split_once('=') else {
                return Err(format!("Line {}: expected 'key = value'", line_no + 1));
            };
            let key = key.trim();
            let val = val.trim();
            if key.eq_ignore_ascii_case("layout") {
                let unquoted = val.trim_matches('"').trim_matches('\'');
                layout = KeyboardLayout::from_str(unquoted).ok_or_else(|| {
                    format!("Line {}: unknown layout '{}'", line_no + 1, unquoted)
                })?;
            } else if let Some(action) = Action::from_name(key) {
                raw_entries.push((action, val.to_string()));
            }
        }

        let mut cfg = KeybindConfig::preset(layout);
        for (action, val) in raw_entries {
            let keys = parse_key_list(layout, &val)?;
            if !keys.is_empty() {
                cfg.set_keys(action, keys);
            }
        }
        Ok(cfg)
    }
}

fn write_toml_binding(out: &mut String, layout: KeyboardLayout, action: Action, keys: &[Key]) {
    let formatted: Vec<String> = keys
        .iter()
        .map(|&k| format!("\"{}\"", layout.key_to_label(k)))
        .collect();
    let _ = writeln!(out, "{} = [{}]", action.config_name(), formatted.join(", "));
}

fn parse_key_list(layout: KeyboardLayout, raw: &str) -> Result<Vec<Key>, String> {
    let inner = raw.trim().trim_start_matches('[').trim_end_matches(']');
    let mut keys = Vec::new();
    for item in inner.split(',') {
        let token = item.trim().trim_matches('"').trim_matches('\'');
        if token.is_empty() {
            continue;
        }
        let k = layout.label_to_key(token)?;
        if !keys.contains(&k) {
            keys.push(k);
        }
    }
    Ok(keys)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn azerty_physical_ansi_translation() {
        let az = KeyboardLayout::Azerty;
        assert_eq!(az.label_to_key_mode("Z", true).unwrap(), Key::W);
        assert_eq!(az.label_to_key_mode("Q", true).unwrap(), Key::A);
        assert_eq!(az.label_to_key_mode("W", true).unwrap(), Key::Z);
        assert_eq!(az.label_to_key_mode("A", true).unwrap(), Key::Q);
        assert_eq!(az.label_to_key_mode("M", true).unwrap(), Key::Semicolon);
        assert_eq!(az.label_to_key_mode("Comma", true).unwrap(), Key::M);

        assert_eq!(az.key_to_label_mode(Key::W, true), "Z");
        assert_eq!(az.key_to_label_mode(Key::A, true), "Q");
        assert_eq!(az.key_to_label_mode(Key::Z, true), "W");
        assert_eq!(az.key_to_label_mode(Key::Q, true), "A");
        assert_eq!(az.key_to_label_mode(Key::Semicolon, true), "M");
        assert_eq!(az.key_to_label_mode(Key::M, true), "Comma");
    }

    #[test]
    fn azerty_x11_keysym_translation() {
        let az = KeyboardLayout::Azerty;
        assert_eq!(az.label_to_key_mode("Z", false).unwrap(), Key::Z);
        assert_eq!(az.label_to_key_mode("Q", false).unwrap(), Key::Q);
        assert_eq!(az.label_to_key_mode("W", false).unwrap(), Key::W);
        assert_eq!(az.label_to_key_mode("M", false).unwrap(), Key::M);
        assert_eq!(az.key_to_label_mode(Key::Z, false), "Z");
    }

    #[test]
    fn qwertz_physical_ansi_translation() {
        let qz = KeyboardLayout::Qwertz;
        assert_eq!(qz.label_to_key_mode("Y", true).unwrap(), Key::Z);
        assert_eq!(qz.label_to_key_mode("Z", true).unwrap(), Key::Y);
        assert_eq!(qz.key_to_label_mode(Key::Z, true), "Y");
        assert_eq!(qz.key_to_label_mode(Key::Y, true), "Z");
    }

    #[test]
    fn toml_round_trip_preserves_layout_and_bindings() {
        for layout in [
            KeyboardLayout::Azerty,
            KeyboardLayout::Qwerty,
            KeyboardLayout::Qwertz,
        ] {
            let mut cfg = KeybindConfig::preset(layout);
            cfg.apply_cli_bind("a=Space,K").unwrap();
            let toml = cfg.to_toml();
            let parsed = KeybindConfig::from_toml(&toml).unwrap();
            assert_eq!(parsed.layout, layout);
            for action in Action::ALL {
                assert_eq!(parsed.keys(action), cfg.keys(action));
            }
        }
    }

    #[test]
    fn cli_bind_rejects_invalid_inputs() {
        let mut cfg = KeybindConfig::preset(KeyboardLayout::Azerty);
        assert!(cfg.apply_cli_bind("missing_equals").is_err());
        assert!(cfg.apply_cli_bind("unknown_action=Z").is_err());
        assert!(cfg.apply_cli_bind("up=NotAKey").is_err());
    }
}
