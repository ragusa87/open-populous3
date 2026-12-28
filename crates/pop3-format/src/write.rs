//! Writers for a level's files, and what builds one in memory (docs/specs/level-format.md "Writing levels"): things
//! packed from slot 0, buildings on a cell's corner and everything else on its centre, start info, land blocks and
//! access info as the shipped levels have them.

use crate::header::{HDR_SIZE, LevelHeader, LevelVersion, MARKERS, TRIBES, VER_SIZE};
use crate::level::{
    AccessInfo, Availability, DAT_SIZE, Discovery, GENERAL_DISCOVERY, GENERAL_TRIGGER,
    KIND_BUILDING, KIND_GENERAL, KIND_SCENERY, Level, MAP_CELLS, MAX_THINGS, PLAYERS, StartInfo,
    Sunlight, THING_SIZE, Thing, Trigger, WORLD_UNITS_PER_CELL,
};

/// A thing's owner when no tribe has it.
pub const NEUTRAL: u8 = 255;
/// The version every shipped level has.
const VERSION: i32 = 11;
/// The mask bits that are no model, always set in a header: spells, buildings, vehicles.
const SPELL_FILLER: u32 = 0xffc0_0001;
const BUILDING_FILLER: u32 = 0xfffe_0001;
const VEHICLE_FILLER: u16 = 0xffe1;

/// A cell as the header has it, for a marker or the start position (`header::cell_of`'s inverse).
pub fn pack_cell((x, z): (u8, u8)) -> u16 {
    u16::from_le_bytes([x * 2, z * 2])
}

/// `text` in a field of `N` bytes, cut to leave its closing zero.
fn c_field<const N: usize>(text: &str) -> [u8; N] {
    let mut out = [0; N];
    let mut end = text.len().min(N - 1);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    out[..end].copy_from_slice(&text.as_bytes()[..end]);
    out
}

fn mask(models: &[u8]) -> u32 {
    models.iter().fold(0, |m, &n| m | 1 << n)
}

impl Availability {
    fn to_byte(self) -> u8 {
        match self {
            Availability::Permanent => 1,
            Availability::ThisLevel => 2,
            Availability::Once => 3,
            Availability::Unknown(n) => n,
        }
    }
}

impl Thing {
    /// A thing of `owner` (a tribe 0-3 or `NEUTRAL`) on `cell`; its slot is given by `Level::push`.
    pub fn at_cell(kind: u8, model: u8, owner: u8, (x, z): (u8, u8)) -> Self {
        let unit = WORLD_UNITS_PER_CELL as u16;
        let centre = if kind == KIND_BUILDING { 0 } else { unit / 2 };
        let mut thing = Thing {
            slot: 0,
            model,
            kind,
            owner,
            x: x as u16 * unit + centre,
            z: z as u16 * unit + centre,
            raw: [0; THING_SIZE],
        };
        thing.raw = thing.record();
        thing
    }

    /// Turned by `angle` 2048ths of a turn, for a building or scenery; nothing else stores one.
    pub fn turned(mut self, angle: u16) -> Self {
        match self.kind {
            KIND_BUILDING => self.raw[7..11].copy_from_slice(&(angle as i32).to_le_bytes()),
            KIND_SCENERY => self.raw[10..12].copy_from_slice(&angle.to_le_bytes()),
            _ => {}
        }
        self
    }

    pub fn discovery(cell: (u8, u8), d: Discovery) -> Self {
        let mut t = Thing::at_cell(KIND_GENERAL, GENERAL_DISCOVERY, NEUTRAL, cell);
        t.raw[7..11].copy_from_slice(&[d.kind, d.model, d.availability.to_byte(), d.trigger_type]);
        t.raw[11..15].copy_from_slice(&d.mana.to_le_bytes());
        t
    }

    pub fn trigger(cell: (u8, u8), t: Trigger) -> Self {
        let mut out = Thing::at_cell(KIND_GENERAL, GENERAL_TRIGGER, NEUTRAL, cell);
        let raw = &mut out.raw;
        raw[7..11].copy_from_slice(&[
            t.trigger_type,
            t.cell_radius,
            t.random_value,
            t.occurrences as u8,
        ]);
        raw[11..13].copy_from_slice(&t.count.to_le_bytes());
        raw[33..35].copy_from_slice(&t.pray_time.to_le_bytes());
        raw[35..37].copy_from_slice(&[t.start_inactive, t.create_player_owned]);
        raw[37..39].copy_from_slice(&t.inactive_time.to_le_bytes());
        out.set_targets(t.targets);
        out
    }

    /// A trigger's targets (1-based slots, 0 for none), the rest of its record as it is.
    pub fn set_targets(&mut self, targets: [u16; 10]) {
        for (k, target) in targets.iter().enumerate() {
            self.raw[13 + 2 * k..15 + 2 * k].copy_from_slice(&target.to_le_bytes());
        }
    }

    /// The record as written: the bytes kept from reading, under the fields.
    fn record(&self) -> [u8; THING_SIZE] {
        let mut raw = self.raw;
        raw[..3].copy_from_slice(&[self.model, self.kind, self.owner]);
        raw[3..5].copy_from_slice(&self.x.to_le_bytes());
        raw[5..7].copy_from_slice(&self.z.to_le_bytes());
        raw
    }
}

impl Level {
    /// All sea, with nothing on it.
    pub fn empty() -> Self {
        Level {
            heights: vec![0; MAP_CELLS],
            layer2: vec![0; MAP_CELLS],
            layer3: vec![0; MAP_CELLS],
            no_access: vec![0; MAP_CELLS],
            start_info: std::array::from_fn(|i| StartInfo {
                x: i as i16 + 1,
                z: i as i16 + 1,
                future: [0; 3],
            }),
            sunlight: Sunlight::EXE_DEFAULT,
            things: Vec::new(),
            access: vec![AccessInfo::default(); crate::level::ACCESS_ENTRIES],
        }
    }

    /// `thing` in the next free slot, returned 1-based as trigger targets have it. Panics past the format's room.
    pub fn push(&mut self, mut thing: Thing) -> u16 {
        let slot = self.things.last().map_or(0, |t| t.slot + 1);
        assert!(
            (slot as usize) < MAX_THINGS,
            "a level has {MAX_THINGS} things at most"
        );
        thing.slot = slot;
        self.things.push(thing);
        slot + 1
    }

    /// The `.dat` file.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(DAT_SIZE);
        out.extend(self.heights.iter().flat_map(|h| h.to_le_bytes()));
        for layer in [&self.layer2, &self.layer3, &self.no_access] {
            out.extend_from_slice(layer);
        }
        for i in 0..PLAYERS {
            let info = &self.start_info[i];
            out.extend(info.x.to_le_bytes());
            out.extend(info.z.to_le_bytes());
            out.extend(info.future.iter().flat_map(|f| f.to_le_bytes()));
        }
        let s = self.sunlight;
        out.extend([s.shade_start, s.shade_range, s.inclination]);
        let mut things = vec![0; THING_SIZE * MAX_THINGS];
        for t in &self.things {
            things[t.slot as usize * THING_SIZE..][..THING_SIZE].copy_from_slice(&t.record());
        }
        out.extend(things);
        out.extend(self.access.iter().flat_map(|a| [a.model, a.kind, a.rights]));
        debug_assert_eq!(out.len(), DAT_SIZE);
        out
    }
}

impl LevelHeader {
    /// A header for `tribes` tribes, each allied with itself alone, that starts with these spell, building and
    /// vehicle models, the masks filled as the shipped levels' are.
    pub fn starting_with(
        name: &str,
        tribes: u8,
        spells: &[u8],
        buildings: &[u8],
        vehicles: &[u8],
    ) -> Self {
        LevelHeader {
            name: name.to_string(),
            tribes,
            spells: SPELL_FILLER | mask(spells),
            buildings: BUILDING_FILLER | mask(buildings),
            vehicles: VEHICLE_FILLER | mask(vehicles) as u16,
            allies: std::array::from_fn(|i| 1 << i),
            ..LevelHeader::default()
        }
    }

    /// The `.hdr` file.
    pub fn to_bytes(&self) -> Vec<u8> {
        let [blue, others @ ..] = self.ai_scripts;
        let mut out = Vec::with_capacity(HDR_SIZE);
        for mask in [
            self.spells,
            self.buildings,
            self.buildings_level,
            self.buildings_once,
            self.spells_level,
        ] {
            out.extend(mask.to_le_bytes());
        }
        out.extend(self.spells_once);
        out.extend(self.vehicles.to_le_bytes());
        out.extend([self.training_mana_off, self.options]);
        out.extend(c_field::<32>(&self.name));
        out.push(self.tribes);
        out.extend::<[u8; TRIBES - 1]>(others);
        out.extend(self.allies);
        out.extend([self.theme, self.object_bank, self.flags.0, blue]);
        out.extend(self.markers.iter().flat_map(|m| m.to_le_bytes()));
        out.extend(self.start.to_le_bytes());
        out.extend(self.start_angle.to_le_bytes());
        debug_assert_eq!((out.len(), self.markers.len()), (HDR_SIZE, MARKERS));
        out
    }
}

impl LevelVersion {
    /// By `author` on `date`, in the version every shipped level has.
    pub fn by(author: &str, date: &str) -> Self {
        LevelVersion {
            version: VERSION,
            created_by: author.to_string(),
            created_on: date.to_string(),
            checksum: 0,
        }
    }

    /// The `.ver` file.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(VER_SIZE);
        out.extend(self.version.to_le_bytes());
        out.extend(c_field::<32>(&self.created_by));
        out.extend(c_field::<28>(&self.created_on));
        out.extend(self.checksum.to_le_bytes());
        debug_assert_eq!(out.len(), VER_SIZE);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::header::LevelFlags;
    use crate::level::{
        EFFECT_LAND_BRIDGE, KIND_EFFECT, KIND_PERSON, KIND_SPELL, PERSON_SHAMAN, ThingData,
    };

    #[test]
    fn a_level_reads_back_as_it_was_built() {
        let mut level = Level::empty();
        level.heights[3 * 128 + 5] = 700;
        level.no_access[9] = 1;
        let discovery = Discovery {
            kind: KIND_SPELL,
            model: 3,
            availability: Availability::Once,
            trigger_type: 1,
            mana: -5,
        };
        let trigger = Trigger {
            trigger_type: 3,
            cell_radius: 1,
            random_value: 2,
            occurrences: -1,
            count: 300,
            targets: [1, 0, 0, 0, 0, 0, 0, 0, 0, 7],
            pray_time: 1000,
            start_inactive: 1,
            create_player_owned: 1,
            inactive_time: 768,
        };
        assert_eq!(level.push(Thing::discovery((8, 9), discovery)), 1);
        assert_eq!(level.push(Thing::trigger((8, 9), trigger)), 2);
        level.push(Thing::at_cell(KIND_PERSON, PERSON_SHAMAN, 0, (127, 3)));
        level.push(Thing::at_cell(KIND_BUILDING, 2, 1, (20, 30)).turned(1536));
        level.push(Thing::at_cell(KIND_SCENERY, 4, NEUTRAL, (21, 30)).turned(512));

        let bytes = level.to_bytes();
        assert_eq!(bytes.len(), DAT_SIZE);
        let back = Level::parse(&bytes).unwrap();
        assert_eq!(back.heights, level.heights);
        assert_eq!(back.no_access, level.no_access);
        assert_eq!(back.start_info, level.start_info);
        assert_eq!(back.sunlight, level.sunlight);
        assert_eq!(back.access, level.access);
        assert_eq!(back.things.len(), 5);
        assert_eq!(back.things[0].data(), ThingData::Discovery(discovery));
        assert_eq!(back.things[1].data(), ThingData::Trigger(trigger));
        assert!(back.things[2].is_shaman());
        assert_eq!(back.things[2].x, 127 * 512 + 256, "a cell's centre");
        let hut = &back.things[3];
        assert_eq!(
            (hut.x, hut.z, hut.owner),
            (20 * 512, 30 * 512, 1),
            "its corner"
        );
        assert_eq!(hut.angle(), Some(1536));
        assert_eq!(back.things[4].angle(), Some(512));
        assert_eq!(back.to_bytes(), bytes);
    }

    #[test]
    fn what_the_reader_does_not_decode_is_written_back() {
        let mut level = Level::empty();
        let mut bridge = Thing::at_cell(KIND_EFFECT, EFFECT_LAND_BRIDGE, NEUTRAL, (1, 1));
        bridge.raw[7..15].copy_from_slice(&[0, 0xcb, 0xff, 0xff, 0, 4, 0, 0]);
        bridge.raw[54] = 9;
        level.push(bridge.clone());
        let back = Level::parse(&level.to_bytes()).unwrap();
        assert_eq!(back.things[0].raw, bridge.raw);
    }

    #[test]
    fn a_header_reads_back_as_it_was_built() {
        let mut h = LevelHeader::starting_with("Two shores", 2, &[2, 8], &[1, 2, 7], &[1]);
        h.ai_scripts = [9, 1, 2, 3];
        h.theme = 12;
        h.object_bank = 6;
        h.flags = LevelFlags(LevelFlags::FOG_OF_WAR);
        h.markers[255] = pack_cell((21, 83));
        h.start = pack_cell((64, 127));
        h.start_angle = 1144;
        h.spells_once[31] = 4;
        let bytes = h.to_bytes();
        assert_eq!(bytes.len(), HDR_SIZE);
        let back = LevelHeader::parse(&bytes);
        assert_eq!(back, h);
        assert_eq!(
            (back.marker_cell(255), back.start_cell()),
            ((21, 83), (64, 127))
        );
        assert!(back.spell_available(8) && !back.spell_available(3));
        assert!(back.building_available(7) && !back.building_available(5));
        assert!(back.vehicle_available(1) && !back.vehicle_available(3));
        assert!(back.allied(1, 1) && !back.allied(1, 0));
    }

    #[test]
    fn a_long_name_is_cut_at_a_whole_letter() {
        let long = "é".repeat(20);
        let h = LevelHeader::starting_with(&long, 2, &[], &[], &[]);
        assert_eq!(LevelHeader::parse(&h.to_bytes()).name, "é".repeat(15));
    }

    #[test]
    fn a_version_file_reads_back() {
        let v = LevelVersion::by("Open Populous", "Dec 28 2026");
        assert_eq!(LevelVersion::parse(&v.to_bytes()).unwrap(), v);
        assert_eq!(v.version, 11);
    }
}
