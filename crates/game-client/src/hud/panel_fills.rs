//! The original panel's flat fills (rev/ui.md "Side panel: layout, spell tiles, followers row, tooltips", "Box and
//! bar fills"): the shaman box and the life bar in the UI's white and black, the mana bar's 1 px lines in fixed
//! palette entries. No colour depends on the tribe. Pure: palette indices and RGBA rows.

/// The UI colour entries the fills use: the palette's entries nearest these (rev/menus.md "Encyclopaedia").
pub const UI_WHITE: [u8; 3] = [255, 255, 255];
pub const UI_BLACK: [u8; 3] = [12, 12, 12];
/// Every line of the mana bar while it flashes.
pub const UI_RED: [u8; 3] = [255, 0, 0];
/// The shaman box while she fights, `FIGHT_BLINK` frames on and as many off, until she lost more than
/// `FIGHT_LIFE_LOST`.
pub const FIGHT_RED: [u8; 3] = [125, 4, 4];
const FIGHT_BLINK: u32 = 4;
const FIGHT_LIFE_LOST: u32 = 225;
/// The mana bar's blink: on while `(frame / MANA_BLINK) & 1` is 0.
const MANA_BLINK: u32 = 6;
/// The mana bar's lines, raw palette indices (filled, empty): on the first `NEAR_SHARE` of the width, then beyond.
const MANA_NEAR: (u8, u8) = (0x82, 0xAF);
const MANA_FAR: (u8, u8) = (0xE7, 0xE1);
const NEAR_SHARE: (usize, usize) = (200, 256);

/// The palette index of the mana bar's pixel column `x` of `width`, filled up to `fraction` (0..1): a line every
/// 2 px from the left, None between them (the black background).
pub fn mana_column(x: usize, width: usize, fraction: f32) -> Option<u8> {
    if !x.is_multiple_of(2) {
        return None;
    }
    let fill_point = (width as f32 * fraction.clamp(0.0, 1.0)) as usize;
    let (filled, empty) = if x < width * NEAR_SHARE.0 / NEAR_SHARE.1 {
        MANA_NEAR
    } else {
        MANA_FAR
    };
    Some(if x < fill_point { filled } else { empty })
}

/// Whether the mana bar is drawn flashing on frame `frame`: mana was wasted and its blink is on.
pub fn mana_flashes(wasted: bool, frame: u32) -> bool {
    wasted && (frame / MANA_BLINK) & 1 == 0
}

/// Whether the shaman box is red on frame `frame`: she is `fighting`, `lost` life at most `FIGHT_LIFE_LOST`, and the
/// blink is on.
pub fn fight_blinks(fighting: bool, lost: u32, frame: u32) -> bool {
    fighting && lost <= FIGHT_LIFE_LOST && (frame / FIGHT_BLINK) & 1 == 1
}

/// The mana bar inside its frame as one RGBA row `width` px wide (stretched over its height), through `palette`;
/// every line red while it `flash`es.
pub fn mana_row(palette: &[[u8; 3]], width: usize, fraction: f32, flash: bool) -> Vec<u8> {
    let black = pop3_format::theme::nearest_entry(palette, UI_BLACK);
    let red = pop3_format::theme::nearest_entry(palette, UI_RED);
    (0..width)
        .flat_map(|x| {
            let i = match mana_column(x, width, fraction) {
                None => black,
                Some(_) if flash => red,
                Some(i) => usize::from(i),
            };
            let [r, g, b] = palette.get(i).copied().unwrap_or([0, 0, 0]);
            [r, g, b, 255]
        })
        .collect()
}

/// The share of the life bar drawn white, from the bottom: life / max, all of it above max, none without a max.
pub fn life_share(life: u32, max: u32) -> f32 {
    if max == 0 {
        0.0
    } else {
        (life as f32 / max as f32).min(1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mana_lines_every_two_pixels_filled_up_to_the_fill_point() {
        let cols: Vec<Option<u8>> = (0..6).map(|x| mana_column(x, 256, 3.0 / 256.0)).collect();
        assert_eq!(
            cols,
            [Some(0x82), None, Some(0x82), None, Some(0xAF), None],
            "fill point 3: lines 0 and 2 filled, 4 empty"
        );
    }

    #[test]
    fn mana_lines_past_200_of_256_take_the_far_colours() {
        assert_eq!(mana_column(198, 256, 1.0), Some(0x82));
        assert_eq!(mana_column(200, 256, 1.0), Some(0xE7));
        assert_eq!(mana_column(200, 256, 0.5), Some(0xE1));
        assert_eq!(mana_column(198, 256, 0.0), Some(0xAF));
    }

    #[test]
    fn the_mana_row_is_black_between_its_lines() {
        let mut palette = vec![[0, 0, 0]; 256];
        palette[0x82] = [1, 2, 3];
        palette[0xAF] = [9, 9, 9];
        palette[5] = [12, 12, 12];
        let row = mana_row(&palette, 4, 0.5, false);
        assert_eq!(
            row,
            [1, 2, 3, 255, 12, 12, 12, 255, 9, 9, 9, 255, 12, 12, 12, 255]
        );
    }

    #[test]
    fn a_flashing_mana_row_draws_every_line_red() {
        let mut palette = vec![[0, 0, 0]; 256];
        palette[7] = [250, 0, 0];
        palette[5] = [12, 12, 12];
        let row = mana_row(&palette, 3, 0.0, true);
        assert_eq!(row, [250, 0, 0, 255, 12, 12, 12, 255, 250, 0, 0, 255]);
    }

    #[test]
    fn the_mana_flash_blinks_every_six_frames_only_when_wasted() {
        let on: Vec<bool> = (0..13).map(|f| mana_flashes(true, f)).collect();
        assert_eq!(on.iter().filter(|&&b| b).count(), 7);
        assert!(on[5] && !on[6] && on[12]);
        assert!(!mana_flashes(false, 0));
    }

    #[test]
    fn the_shaman_box_blinks_in_a_fight_until_she_is_badly_hurt() {
        let on: Vec<bool> = (0..9).map(|f| fight_blinks(true, 225, f)).collect();
        assert_eq!(
            on,
            [false, false, false, false, true, true, true, true, false]
        );
        assert!(!fight_blinks(true, 226, 4) && !fight_blinks(false, 0, 4));
    }

    #[test]
    fn the_life_bar_is_full_above_max_and_empty_without_one() {
        assert_eq!(life_share(50, 200), 0.25);
        assert_eq!(life_share(300, 200), 1.0);
        assert_eq!(life_share(10, 0), 0.0);
    }
}
