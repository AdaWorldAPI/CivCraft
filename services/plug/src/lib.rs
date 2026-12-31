//! The hot-plug declaration of CivCraft (`lance_graph_contract::hotplug`).
//!
//! The class comes from OGAR: `civcraft`, `0x1B01`, in the domain of games. This crate names
//! the id it reads and the events by their positions. The test activates it at OGAR's
//! authority, and a position that OGAR does not have there fails it. lance-graph has no copy
//! of the class and needs none.

use lance_graph_contract::hotplug::HotPlug;

/// CivCraft's class.
pub const CIVCRAFT: u16 = 0x1B01;

/// The plug. It covers no capability: it only reads its class.
pub const HOT_PLUG: HotPlug = HotPlug {
    consumer: "civcraft",
    classids: &[CIVCRAFT],
    covered: &[],
};

macro_rules! events {
    ($($(#[$doc:meta])* $event:ident = $position:literal $name:literal,)*) => {
        /// What can happen. The number is the position in the class, and so the P byte of a
        /// fact. A position never changes; new events go to the end.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        #[repr(u8)]
        pub enum Event {
            $($(#[$doc])* $event = $position,)*
        }

        impl Event {
            pub const ALL: &[Self] = &[$(Self::$event),*];

            /// Its name in OGAR.
            #[must_use]
            pub const fn name(self) -> &'static str {
                match self {
                    $(Self::$event => $name,)*
                }
            }
        }
    };
}

events! {
    CityLostInWar = 0 "city_lost_in_war",
    /// It went over to another nation in peace.
    CityLeftInPeace = 1 "city_left_in_peace",
    CityDestroyed = 2 "city_destroyed",
    /// We took one from another nation.
    CityTaken = 3 "city_taken",
    CityFounded = 4 "city_founded",
    WonderFinished = 5 "wonder_finished",
    LeaderAppeared = 6 "leader_appeared",
    WarDeclared = 7 "war_declared",
    PeaceMade = 8 "peace_made",
    AllianceMade = 9 "alliance_made",
    SoldiersSeenNear = 10 "soldiers_seen_near",
    /// Soldiers that were near were seen somewhere else. Losing sight of them is no event.
    SoldiersSeenElsewhere = 11 "soldiers_seen_elsewhere",
    /// The first of four orders that were played out again: the game as it was played.
    PlayedOn = 12 "played_on",
    DefenderSent = 13 "defender_sent",
    DefenderBought = 14 "defender_bought",
    DefenderSentAndBought = 15 "defender_sent_and_bought",
}
