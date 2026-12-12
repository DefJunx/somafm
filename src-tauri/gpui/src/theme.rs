//! The app's single dark Theme, ported from the Svelte `app.css` tokens.

pub const GROUND: u32 = 0x16171a;
pub const PLATE: u32 = 0x22242a;
pub const WELL: u32 = 0x1b1c20;
pub const HAIRLINE: u32 = 0x33353b;
pub const INK: u32 = 0xe6e1d6;
pub const INK_DIM: u32 = 0x918f8a;
/// Reserved for Liked: the heart.
pub const SODIUM: u32 = 0xffc83a;
/// INK brightened 8%: the filled primary button's hover.
pub const INK_HOVER: u32 = 0xf8f3e7;

/// Genre emission hues, in the order `hueOfGenre` indexes them.
const HUES: [u32; 6] = [0x8b5cff, 0x5b6cff, 0x33c6ff, 0x7dff5a, 0xff7a2a, 0xff3b3b];

pub const FONT_FAMILY: &str = "Schibsted Grotesk";
pub const FONT_BYTES: &[u8] = include_bytes!("../assets/fonts/SchibstedGrotesk-Variable.ttf");

/// A Station's hue from its first genre; violet without one (the Svelte `stationHue`).
pub fn station_hue(genres: &[String]) -> u32 {
    let Some(genre) = genres.first() else {
        return HUES[0];
    };
    // FNV-1a over the lower-cased genre, as `genres.ts` does, so a Station keeps its hue.
    let mut h: u32 = 0x811c_9dc5;
    for ch in genre.trim().to_lowercase().chars() {
        h ^= ch as u32;
        h = h.wrapping_mul(0x0100_0193);
    }
    HUES[h as usize % HUES.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hue_follows_the_svelte_hash() {
        // Values checked against `hueOfGenre` in src/lib/genres.ts.
        assert_eq!(station_hue(&["ambient".into()]), 0x7dff5a);
        assert_eq!(station_hue(&["  JAZZ ".into()]), 0xff7a2a);
        assert_eq!(station_hue(&[]), 0x8b5cff);
    }
}
