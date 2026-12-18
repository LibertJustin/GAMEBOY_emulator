use clap::ValueEnum;

/// Switchable 4-shade DMG color palettes (`0x00RRGGBB` for `minifb`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Palette {
    Classic,
    Pocket,
    Light,
    Bgb,
}

impl Palette {
    pub const fn colors(self) -> [u32; 4] {
        match self {
            Palette::Classic => [0x009B_BC0F, 0x008B_AC0F, 0x0030_6230, 0x000F_380F],
            Palette::Pocket => [0x00FF_FFFF, 0x00AA_AAAA, 0x0055_5555, 0x0000_0000],
            Palette::Light => [0x0000_B59E, 0x0000_8271, 0x0000_4F44, 0x0000_1F1A],
            Palette::Bgb => [0x00E0_F8D0, 0x0088_C070, 0x0034_6856, 0x0008_1820],
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Palette::Classic => Palette::Pocket,
            Palette::Pocket => Palette::Light,
            Palette::Light => Palette::Bgb,
            Palette::Bgb => Palette::Classic,
        }
    }
}
