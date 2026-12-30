//! Player inputs: the only thing exchanged in lockstep multiplayer.

use crate::building::{BuildingId, BuildingKind};
use crate::effect::Effect;
use crate::id::Id;
use crate::spell::Spell;
use crate::spell_book::SpellKind;
use crate::tribes::TribeId;
use crate::unit::{Order, Target, UnitId};
use crate::vehicle::VehicleId;

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Command {
    /// A spell aimed at a spot: uses a charge of the player's book (`Spell::kind`), ignored without one.
    /// `on`: the person the cast is on (the one under the cursor), whose shot follows it (`Spell::follows`).
    Cast {
        player: TribeId,
        spell: Spell,
        on: Option<crate::unit::UnitId>,
    },
    /// A spell not aimed (C): uses a charge of `kind` and the shaman casts (its effect comes later).
    CastSelf { player: TribeId, kind: SpellKind },
    /// Stops (true) or resumes the recharge of the player's known spell `kind`.
    PauseSpell {
        player: TribeId,
        kind: SpellKind,
        paused: bool,
    },
    /// An order to the player's shaman.
    Order { player: TribeId, order: Order },
    /// An order to one of the player's units (by `Unit::id`); ignored if the unit is not theirs.
    OrderUnit {
        player: TribeId,
        unit: UnitId,
        order: Order,
    },
    /// Chains `order` after the unit's current action and chained orders (Ctrl + click): it starts
    /// once the unit is idle. Ignored if the unit is not theirs.
    QueueOrder {
        player: TribeId,
        unit: UnitId,
        order: Order,
    },
    /// Light a camp fire in the cell holding world point `at` (`campfire::can_place`), and send the player's
    /// `units` there to guard it (`GameMap::gather`): now, or (`chain`, Ctrl) after the posts they already hold,
    /// up to `campfire::CHAINED_POSTS` (rev/orders.md "Vault order, guard-post groups and the multiplayer flag").
    PlaceCampfire {
        player: TribeId,
        at: (u16, u16),
        units: Vec<UnitId>,
        chain: bool,
    },
    /// Put out the player's camp fire in the cell holding world point `at`; whoever went round it
    /// stops.
    RemoveCampfire { player: TribeId, at: (u16, u16) },
    /// The world editor's object-placement brush: plants a tree in the cell holding world point
    /// `at` (`tree::cell_at`), ignored if a living one is already there. `player` is unused (trees
    /// have no owner) but carried for the same reason every other command does.
    PlaceTree { player: TribeId, at: (u16, u16) },
    /// Place a building plan with its stored corner at `at` (`placement::can_place`); braves are
    /// sent to it with `Order::Build`.
    PlaceBuilding {
        player: TribeId,
        kind: BuildingKind,
        at: (u16, u16),
        facing: u8,
    },
    /// Remove the player's building plan (not flattened yet) whose footprint holds world point
    /// `at`: its braves stop, the wood brought is lost.
    CancelBuilding { player: TribeId, at: (u16, u16) },
    /// Switch dismantling of the player's building `building` (id; built or under construction, one
    /// that takes wood): on, the people inside walk out and nobody builds it; off, it is built again
    /// (`GameMap::set_dismantling`).
    Dismantle {
        player: TribeId,
        building: BuildingId,
        on: bool,
    },
    /// Shift + left click on one of the player's buildings (shortcuts.md "Buildings"): its own lowest-id
    /// occupant comes out by the door (`GameMap::eject`); a no-op holding nobody of theirs.
    Eject {
        player: TribeId,
        building: BuildingId,
    },
    /// Send the player's manned vehicle `vehicle` to `to` (world units), or as close as it gets
    /// (`GameMap::move_vehicle`).
    MoveVehicle {
        player: TribeId,
        vehicle: VehicleId,
        to: (u16, u16),
    },
    /// Everyone aboard the player's vehicle `vehicle` gets off, if there is ground within reach
    /// (`GameMap::unload`).
    Unload { player: TribeId, vehicle: VehicleId },
    /// One of those aboard the player's vehicle `vehicle` gets off, its lowest-id passenger, if there is ground
    /// within reach (Shift + left click on it, shortcuts.md "Vehicles"; `GameMap::get_off`).
    GetOffOne { player: TribeId, vehicle: VehicleId },
    /// Ends the player's own swamp `swamp` early, like a blueprint put away (right click + Ctrl); ignored for
    /// one not theirs (`GameMap::clear_swamp`).
    ClearSwamp { player: TribeId, swamp: Id<Effect> },
    /// Ctrl+Alt + left click on the ground, the first point of a new patrol sequence (units.md "Patrol
    /// orders"): clears each of `units`' order and whole patrol, shares one new move-type point on all
    /// of them, starts it at once.
    ///
    /// Carries the whole group, unlike every other order command (which resolve a shared target into
    /// one `Command::OrderUnit` per unit before the command exists at all): this one mints a single new
    /// shared point across the group inside one deterministic `apply` call, the same way `PlaceBuilding`
    /// mints one new id, which a one-command-per-unit shape could not do atomically.
    SetPatrol {
        player: TribeId,
        units: Vec<UnitId>,
        at: (u16, u16),
    },
    /// Ctrl+Alt + left click on an enemy, the first point of a new patrol sequence: as `SetPatrol`, an
    /// attack-type point instead.
    SetPatrolTarget {
        player: TribeId,
        units: Vec<UnitId>,
        target: Target,
    },
    /// Ctrl+Alt + left click on the ground after a first point: appends a fresh shared move-type point
    /// to each of `units`' existing patrol instead of replacing it (a no-op per unit already at 8).
    AddPatrolPoint {
        player: TribeId,
        units: Vec<UnitId>,
        at: (u16, u16),
    },
    /// Ctrl+Alt + left click on an enemy after a first point: as `AddPatrolPoint`, an attack-type point.
    AddPatrolTargetPoint {
        player: TribeId,
        units: Vec<UnitId>,
        target: Target,
    },
    /// `N`: releases `units`' whole patrol (its points are pruned once nothing still refers to them).
    ReleasePatrol { player: TribeId, units: Vec<UnitId> },
    /// `G` with nothing selected: stops every one of the player's own units currently escorting the shaman
    /// (`GameMap::tend_guards`, rev/ui.md "Guard the shaman") - a tribe-wide scan-and-cancel, unlike
    /// every other order command, since the player does not (and in the original does not either) name which
    /// units are guarding to call them off.
    CancelGuard { player: TribeId },
    /// `B`: the people around the player's towers with a warrior up go for an enemy there (`GameMap::call_to_arms`).
    CallToArms { player: TribeId },
    /// A select click on what looks like one of the player's own people but is another tribe's spy settled in that
    /// disguise (units.md "Spies"), with or without a selection: it is not selected, it loses its disguise
    /// (`GameMap::reveal_spy`).
    RevealSpy { player: TribeId, unit: UnitId },
    /// Space: skips the current flyby, if one is playing and interruptible (`GameMap::cancel_flyby`,
    /// ai-scripts.md `FLYBY_ALLOW_INTERRUPT`). There is one shared camera/cutscene, so `player` is not
    /// checked against anything.
    CancelFlyby { player: TribeId },
    /// A left click on a message's icon: its dialog opens (`Messages::open`).
    OpenMessage {
        player: TribeId,
        message: crate::message::MessageId,
    },
    /// OK (`delete`: Delete) on the open message dialog (`Messages::close`); applied while the dialog holds the turn.
    CloseMessage { player: TribeId, delete: bool },
    /// Shift + right click on a message's icon (`by_hand`), or the client's alert of a fight in sight: it goes
    /// (`Messages::delete`).
    DeleteMessage {
        player: TribeId,
        message: crate::message::MessageId,
        #[serde(default)]
        by_hand: bool,
    },
    /// The player's camera enters (`on`) or leaves the planet view (`GameMap::world_view`).
    SetWorldView { player: TribeId, on: bool },
    /// Where the player looks, told while an Angel of Death is about to show itself to them (`GameMap::viewpoint`).
    Look {
        player: TribeId,
        view: crate::angel_of_death::Viewpoint,
    },
}

impl Command {
    /// One the player can give while a message dialog holds the turn.
    pub fn while_held(&self) -> bool {
        matches!(
            self,
            Command::CloseMessage { .. } | Command::SetWorldView { .. } | Command::Look { .. }
        )
    }
}
