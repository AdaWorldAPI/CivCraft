//! What a building, an advance or a government does, as values to reckon with.
//!
//! The simulation works the effects out where they belong. This is the same knowledge in one
//! place, for whoever has to choose: a player's program compares the values, and a page for people
//! shows [`Effect::words`]. So both read the same facts. Each was taken from the code that carries
//! it out; where that code publishes its numbers, a test compares them.

use super::native::{CorruptionClass, HurryMethod, NativeGovernment, units};
use super::{Building, Genus, Tech};

/// Where an effect is felt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Scope {
    /// In the city that has it.
    City = 0,
    /// In each city of its owner.
    Cities = 1,
    /// In each city of its owner on its landmass.
    Continent = 2,
    /// For the whole nation at once.
    Nation = 3,
    World = 4,
}

/// Land, sea or air.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Arm {
    Land = 0,
    Sea = 1,
    Air = 2,
}

/// What workers can make.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Work {
    Outpost = 0,
    Fortress = 1,
    Barricade = 2,
    Forest = 3,
    Railroad = 4,
    /// Fields without fresh water near.
    DryField = 5,
    Airfield = 6,
    RadarTower = 7,
}

/// What nations can agree on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Treaty {
    Embassy = 0,
    Alliance = 1,
    Passage = 2,
    Introduction = 3,
    Maps = 4,
    DefencePact = 5,
    Embargo = 6,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Specialist {
    Policeman = 0,
    Engineer = 1,
}

/// What changes. The number that goes with it is [`Effect::amount`], in the unit named here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    /// Percent more science, tax gold or shields.
    Science,
    Gold,
    Shields,
    /// Percent more shields, in a city with a Factory.
    FactoryShields,
    /// The same, but only the best of these counts in a city.
    PowerShields,
    /// Unhappy citizens made content.
    Content,
    /// The same, for each building of this kind.
    ContentWith(Building),
    /// Luxuries please more citizens, from this many kinds on.
    LuxuryPleases,
    /// Unhappiness about a war: one citizen less for so many in the city.
    WarCalmByCitizens,
    /// Citizens less who are unhappy about a war.
    WarCalm,
    /// More from each worked water tile.
    WaterFood,
    WaterShields,
    WaterCommerce,
    /// More from each worked tile that makes commerce already.
    TileCommerce,
    /// Percent of the food box that stays after growing.
    FoodKept,
    /// The size a city could not pass without it.
    GrowsPast,
    /// Citizens that come at a time.
    GrowsBy,
    LessCorruption,
    /// The capital: no corruption there, and less near it.
    Capital,
    SecondCapital,
    /// Percent of combat strength for who defends the city, up to size 6.
    TownDefence,
    /// The same at any size.
    CityDefence,
    /// Guns of this kind must destroy it before they hit anything else.
    ShieldsFromGuns(Arm),
    /// Shoots at ships that pass.
    ShootsAtShips,
    /// Percent of the aircraft that bomb the city and are shot at.
    ShootsAtPlanes,
    /// Percent of nuclear strikes that are stopped.
    StopsNukes,
    /// Percent of combat strength against barbarians.
    AgainstBarbarians,
    /// New units are veterans, and hurt ones are whole again after a turn in the city.
    Trains(Arm),
    /// Units can heal in enemy land.
    HealsAbroad,
    /// Percent of the price of an upgrade.
    UpgradeCost,
    /// Tiles further for each ship; only one such wonder counts.
    ShipMoves,
    /// A unit for nothing every so many turns, by its number in the catalog of units.
    FreeUnit(u8),
    /// One win in so many brings a Great Leader, when an elite unit attacks.
    LeaderOdds,
    /// Armies can be built without a Leader.
    BuildsArmies,
    ArmyStrength,
    /// Units in an Army.
    ArmySize,
    /// Goods go between the cities that have it.
    Trade(Arm),
    /// Harbors trade over it, and early ships are safe there.
    SafeOnSea,
    SafeOnOcean,
    /// Pays the upkeep of buildings for trade.
    PaysTradeUpkeep,
    /// Percent of the treasury each turn, at most 50 gold.
    Interest,
    /// Shields for one gold, when a city makes Wealth.
    WealthPrice,
    /// Pollution its citizens or its buildings cause, at most.
    CitizenPollution,
    BuildingPollution,
    /// Percent for a disaster in a turn of riots.
    Meltdown,
    /// Stands for this building where there is none.
    ActsAs(Building),
    /// Advances at once.
    FreeAdvances,
    /// An advance for whoever in the world has it first.
    FirstGetsAdvance,
    /// Advances that so many nations known to the owner have.
    LearnsFromOthers,
    /// One of the ten parts of the spaceship, or what lets them be built.
    SpaceshipPart,
    SpaceshipAllowed,
    /// Every nation may build nuclear weapons.
    NukesAllowed,
    /// A vote every so many turns; the winner wins the game.
    Elections,
    Spies,
    /// What workers can build or do from then on.
    WorkersBuild(Work),
    /// Percent of the speed of workers.
    WorkerSpeed,
    /// Rivers no longer slow who goes by road.
    Bridges,
    NoPlague,
    /// Percent of the shields of a sold building that go into the work at hand.
    SaleIntoWork,
    SeesWorld,
    PrecisionBombing,
    /// What can be agreed with other nations.
    Treaty(Treaty),
    Draft,
    Mobilization,
    /// A kind of specialist.
    Specialist(Specialist),
}

impl What {
    /// Its number, and the number of what it is about: a building, a unit, an [`Arm`], a [`Work`],
    /// a [`Treaty`] or a [`Specialist`]. A number never changes its meaning; new ones go to the end.
    #[must_use]
    pub const fn code(self) -> (u8, u8) {
        match self {
            Self::Science => (0, 0),
            Self::Gold => (1, 0),
            Self::Shields => (2, 0),
            Self::FactoryShields => (3, 0),
            Self::PowerShields => (4, 0),
            Self::Content => (5, 0),
            Self::ContentWith(b) => (6, b.0 as u8),
            Self::LuxuryPleases => (7, 0),
            Self::WarCalmByCitizens => (8, 0),
            Self::WarCalm => (9, 0),
            Self::WaterFood => (10, 0),
            Self::WaterShields => (11, 0),
            Self::WaterCommerce => (12, 0),
            Self::TileCommerce => (13, 0),
            Self::FoodKept => (14, 0),
            Self::GrowsPast => (15, 0),
            Self::GrowsBy => (16, 0),
            Self::LessCorruption => (17, 0),
            Self::Capital => (18, 0),
            Self::SecondCapital => (19, 0),
            Self::TownDefence => (20, 0),
            Self::CityDefence => (21, 0),
            Self::ShieldsFromGuns(a) => (22, a as u8),
            Self::ShootsAtShips => (23, 0),
            Self::ShootsAtPlanes => (24, 0),
            Self::StopsNukes => (25, 0),
            Self::AgainstBarbarians => (26, 0),
            Self::Trains(a) => (27, a as u8),
            Self::HealsAbroad => (28, 0),
            Self::UpgradeCost => (29, 0),
            Self::ShipMoves => (30, 0),
            Self::FreeUnit(u) => (31, u),
            Self::LeaderOdds => (32, 0),
            Self::BuildsArmies => (33, 0),
            Self::ArmyStrength => (34, 0),
            Self::ArmySize => (35, 0),
            Self::Trade(a) => (36, a as u8),
            Self::SafeOnSea => (37, 0),
            Self::SafeOnOcean => (38, 0),
            Self::PaysTradeUpkeep => (39, 0),
            Self::Interest => (40, 0),
            Self::WealthPrice => (41, 0),
            Self::CitizenPollution => (42, 0),
            Self::BuildingPollution => (43, 0),
            Self::Meltdown => (44, 0),
            Self::ActsAs(b) => (45, b.0 as u8),
            Self::FreeAdvances => (46, 0),
            Self::FirstGetsAdvance => (47, 0),
            Self::LearnsFromOthers => (48, 0),
            Self::SpaceshipPart => (49, 0),
            Self::SpaceshipAllowed => (50, 0),
            Self::NukesAllowed => (51, 0),
            Self::Elections => (52, 0),
            Self::Spies => (53, 0),
            Self::WorkersBuild(w) => (54, w as u8),
            Self::WorkerSpeed => (55, 0),
            Self::Bridges => (56, 0),
            Self::NoPlague => (57, 0),
            Self::SaleIntoWork => (58, 0),
            Self::SeesWorld => (59, 0),
            Self::PrecisionBombing => (60, 0),
            Self::Treaty(t) => (61, t as u8),
            Self::Draft => (62, 0),
            Self::Mobilization => (63, 0),
            Self::Specialist(s) => (64, s as u8),
        }
    }
}

/// One thing that something does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Effect {
    pub what: What,
    pub scope: Scope,
    /// In the unit of `what`; 0 where there is nothing to count.
    pub amount: i32,
}

const ANCIENT_CAVALRY: u8 = 86;
const CRUSADER: u8 = 85;

const fn e(what: What, scope: Scope, amount: i32) -> Effect {
    Effect {
        what,
        scope,
        amount,
    }
}

/// A list made when the program is built.
macro_rules! all {
    ($($effect:expr),* $(,)?) => { const { &[$($effect),*] } };
}

/// What `building` does, besides culture, upkeep and what it is needed for.
#[must_use]
pub fn building_effects(building: Building) -> &'static [Effect] {
    use Arm::{Air, Land, Sea};
    use Building as B;
    use Scope::{Cities, City, Continent, Nation, World};
    use What as W;
    match building {
        B::AIRPORT => all![e(W::Trains(Air), City, 0), e(W::Trade(Air), City, 0)],
        B::AQUEDUCT => all![e(W::GrowsPast, City, 6)],
        B::BANK | B::STOCK_EXCHANGE => all![e(W::Gold, City, 50)],
        B::BARRACKS => all![e(W::Trains(Land), City, 0)],
        B::CATHEDRAL | B::MAUSOLEUM_OF_MAUSOLOS => all![e(W::Content, City, 3)],
        B::CITY_WALLS => all![
            e(W::TownDefence, City, 50),
            e(W::ShieldsFromGuns(Land), City, 0),
        ],
        B::COASTAL_DEFENSE => all![
            e(W::ShieldsFromGuns(Sea), City, 0),
            e(W::ShootsAtShips, City, 0),
        ],
        B::COURTHOUSE => all![e(W::LessCorruption, City, 0)],
        B::FACTORY => all![e(W::Shields, City, 50)],
        B::GRANARY => all![e(W::FoodKept, City, 50)],
        B::HARBOR => all![
            e(W::WaterFood, City, 1),
            e(W::Trains(Sea), City, 0),
            e(W::Trade(Sea), City, 0),
        ],
        B::HYDRO_PLANT | B::POWER_PLANT | B::SOLAR_PLANT => all![e(W::PowerShields, City, 50)],
        B::LIBRARY | B::UNIVERSITY | B::RESEARCH_LAB => all![e(W::Science, City, 50)],
        B::MARKETPLACE => all![e(W::Gold, City, 50), e(W::LuxuryPleases, City, 3)],
        B::MASS_TRANSIT => all![e(W::CitizenPollution, City, 1)],
        B::MFG_PLANT => all![e(W::FactoryShields, City, 50)],
        B::NUCLEAR_PLANT => all![e(W::PowerShields, City, 100), e(W::Meltdown, City, 10)],
        B::OFFSHORE_PLATFORM => all![e(W::WaterShields, City, 1)],
        B::PALACE => all![e(W::Capital, City, 0)],
        B::POLICE_STATION => all![
            e(W::LessCorruption, City, 0),
            e(W::WarCalmByCitizens, City, 4),
        ],
        B::RECYCLING_CENTER => all![e(W::BuildingPollution, City, 1)],
        B::SAM_BATTERY => all![e(W::ShootsAtPlanes, City, 50)],
        B::SDI_DEFENSE => all![e(W::StopsNukes, Nation, 75)],
        B::TEMPLE => all![e(W::Content, City, 1)],
        B::COLOSSEUM => all![e(W::Content, City, 2)],
        B::APOLLO_PROGRAM => all![e(W::SpaceshipAllowed, Nation, 0)],
        B::A_SMITHS_TRADING_CO => all![e(W::PaysTradeUpkeep, Nation, 0)],
        B::COLOSSUS => all![e(W::TileCommerce, City, 1)],
        B::COPERNICUS_OBSERVATORY | B::ISAAC_NEWTONS_COLLEGE | B::SETI_PROGRAM => {
            all![e(W::Science, City, 100)]
        }
        B::CURE_FOR_CANCER => all![e(W::Content, Cities, 1)],
        B::GREAT_LIBRARY => all![e(W::LearnsFromOthers, Nation, 2)],
        B::GREAT_WALL => all![
            e(W::ActsAs(B::CITY_WALLS), Continent, 0),
            e(W::AgainstBarbarians, Nation, 100),
        ],
        B::HANGING_GARDENS => all![e(W::Content, City, 2), e(W::Content, Cities, 1)],
        B::HOOVER_DAM => all![e(W::ActsAs(B::HYDRO_PLANT), Continent, 0)],
        B::JS_BACHS_CATHEDRAL => all![e(W::Content, Continent, 2)],
        B::LEONARDOS_WORKSHOP => all![e(W::UpgradeCost, Nation, 50)],
        B::LIGHTHOUSE => all![e(W::ShipMoves, Nation, 1), e(W::SafeOnSea, Nation, 0)],
        B::MAGELLANS_EXPEDITION => all![e(W::ShipMoves, Nation, 1)],
        B::MANHATTAN_PROJECT => all![e(W::NukesAllowed, World, 0)],
        B::STATUE_OF_ZEUS => all![e(W::FreeUnit(ANCIENT_CAVALRY), Nation, 5)],
        B::KNIGHTS_TEMPLAR => all![e(W::FreeUnit(CRUSADER), Nation, 5)],
        B::TEMPLE_OF_ARTEMIS => all![e(W::ActsAs(B::TEMPLE), Continent, 0)],
        B::PYRAMIDS => all![e(W::ActsAs(B::GRANARY), Continent, 0)],
        B::INTERNET => all![e(W::ActsAs(B::RESEARCH_LAB), Continent, 0)],
        B::SUN_TZUS_WAR_ACADEMY => all![e(W::ActsAs(B::BARRACKS), Continent, 0)],
        B::SHAKESPEARES_THEATER => all![e(W::Content, City, 8), e(W::GrowsPast, City, 12)],
        B::UNITED_NATIONS => all![e(W::Elections, World, 11)],
        B::COINAGE => all![e(W::WealthPrice, City, 4)],
        B::HOSPITAL => all![e(W::GrowsPast, City, 12)],
        B::LONGEVITY => all![e(W::GrowsBy, Cities, 2)],
        B::ORACLE => all![e(W::ContentWith(B::TEMPLE), Nation, 1)],
        B::SISTINE_CHAPEL => all![e(W::ContentWith(B::CATHEDRAL), Nation, 3)],
        B::THEORY_OF_EVOLUTION => all![e(W::FreeAdvances, Nation, 2)],
        B::UNIVERSAL_SUFFRAGE => all![e(W::WarCalm, Cities, 1)],
        B::FORBIDDEN_PALACE => all![e(W::SecondCapital, Nation, 0)],
        B::HEROIC_EPIC => all![e(W::LeaderOdds, Nation, 12)],
        B::IRON_WORKS => all![e(W::Shields, City, 100)],
        B::MILITARY_ACADEMY => all![e(W::BuildsArmies, City, 0), e(W::ArmyStrength, Nation, 0)],
        B::PENTAGON => all![e(W::ArmySize, Nation, 4)],
        B::WALL_STREET => all![e(W::Interest, Nation, 5)],
        B::INTELLIGENCE_AGENCY => all![e(W::Spies, Nation, 0)],
        B::BATTLEFIELD_MEDICINE => all![e(W::HealsAbroad, Nation, 0)],
        B::SECRET_POLICE_HQ => all![e(W::SecondCapital, Nation, 0)],
        B::CIVIL_DEFENSE => all![e(W::CityDefence, City, 50)],
        B::COMMERCIAL_DOCK => all![e(W::WaterCommerce, City, 1)],
        part if part.data().genus == Genus::Special => all![e(W::SpaceshipPart, Nation, 10)],
        _ => &[],
    }
}

/// What `tech` does by itself. What can be built with it is in [`super::tree`].
#[must_use]
pub fn tech_effects(tech: Tech) -> &'static [Effect] {
    use Scope::{Nation, World};
    use What as W;
    match tech.name() {
        "Masonry" => all![e(W::WorkersBuild(Work::Outpost), Nation, 0)],
        "Writing" => all![
            e(W::Treaty(Treaty::Embassy), Nation, 0),
            e(W::Treaty(Treaty::Alliance), Nation, 0),
        ],
        "Philosophy" => all![e(W::FirstGetsAdvance, World, 1)],
        "Map Making" => all![e(W::Treaty(Treaty::Passage), Nation, 0)],
        "Construction" => all![
            e(W::WorkersBuild(Work::Fortress), Nation, 0),
            e(W::WorkersBuild(Work::Barricade), Nation, 0),
        ],
        "Engineering" => all![
            e(W::Bridges, Nation, 0),
            e(W::WorkersBuild(Work::Forest), Nation, 0),
        ],
        "Printing Press" => all![e(W::Treaty(Treaty::Introduction), Nation, 0)],
        "Astronomy" => all![e(W::SafeOnSea, Nation, 0)],
        "Economics" => all![e(W::WealthPrice, Nation, 2)],
        "Navigation" => all![
            e(W::SafeOnOcean, Nation, 0),
            e(W::Treaty(Treaty::Maps), Nation, 0),
        ],
        "Magnetism" => all![e(W::SafeOnOcean, Nation, 0)],
        "Nationalism" => all![
            e(W::Draft, Nation, 0),
            e(W::Mobilization, Nation, 0),
            e(W::Treaty(Treaty::DefencePact), Nation, 0),
            e(W::Treaty(Treaty::Embargo), Nation, 0),
            e(W::Specialist(Specialist::Policeman), Nation, 0),
        ],
        "Steam Power" => all![e(W::WorkersBuild(Work::Railroad), Nation, 0)],
        "Electricity" => all![e(W::WorkersBuild(Work::DryField), Nation, 0)],
        "Sanitation" => all![e(W::NoPlague, Nation, 0)],
        "Replaceable Parts" => all![
            e(W::WorkerSpeed, Nation, 200),
            e(W::Specialist(Specialist::Engineer), Nation, 0),
        ],
        "Flight" => all![e(W::WorkersBuild(Work::Airfield), Nation, 0)],
        "Advanced Flight" => all![e(W::WorkersBuild(Work::RadarTower), Nation, 0)],
        "Recycling" => all![e(W::SaleIntoWork, Nation, 25)],
        "Satellites" => all![e(W::SeesWorld, Nation, 0)],
        "Smart Weapons" => all![e(W::PrecisionBombing, Nation, 0)],
        _ => &[],
    }
}

fn arm(arm: Arm, land: &str, sea: &str, air: &str) -> String {
    match arm {
        Arm::Land => land.into(),
        Arm::Sea => sea.into(),
        Arm::Air => air.into(),
    }
}

impl Effect {
    /// One sentence for people.
    #[must_use]
    pub fn words(&self) -> String {
        let n = self.amount;
        let place = match self.scope {
            Scope::City => "",
            Scope::Cities => " in each of your cities",
            Scope::Continent => " in each of your cities on its continent",
            Scope::Nation => " in your whole nation",
            Scope::World => " in the whole world",
        };
        let here = if self.scope == Scope::City {
            " in the city"
        } else {
            place
        };
        let people = |n: i32| match n {
            1 => "one unhappy citizen".to_owned(),
            n => format!("{n} unhappy citizens"),
        };
        match self.what {
            What::Science => format!("+{n}% science{here}."),
            What::Gold => format!("+{n}% tax gold{here}."),
            What::Shields => format!("+{n}% shields{here}."),
            What::FactoryShields => format!("+{n}% shields in a city with a Factory."),
            What::PowerShields => {
                format!("+{n}% shields in a city with a Factory. Only one power plant counts.")
            }
            What::Content => format!("Makes {} content{place}.", people(n)),
            What::ContentWith(b) => {
                format!("Each {} makes {} more content.", b.data().name, people(n))
            }
            What::LuxuryPleases => {
                format!("From {n} kinds of luxuries on, they please more citizens.")
            }
            What::WarCalmByCitizens => {
                format!("For every {n} citizens, one less is unhappy about a war.")
            }
            What::WarCalm => format!("{n} citizen less is unhappy about a war{place}."),
            What::WaterFood => format!("+{n} food on each water tile."),
            What::WaterShields => format!("+{n} shield on each water tile."),
            What::WaterCommerce => format!("+{n} commerce on each water tile that has some."),
            What::TileCommerce => format!("+{n} commerce on each tile that has some."),
            What::FoodKept => format!("{n}% of the food stays when the city grows."),
            What::GrowsPast if n == 6 => "Lets a city without fresh water grow past size 6.".into(),
            What::GrowsPast => format!("Lets the city grow past size {n}."),
            What::GrowsBy => format!("Your cities grow by {n} citizens at a time."),
            What::LessCorruption => "Less gold and fewer shields are lost to corruption.".into(),
            What::Capital => "Your capital: nothing is lost there, and little near it.".into(),
            What::SecondCapital => "Much less corruption, as if you had a second capital.".into(),
            What::TownDefence => format!("+{n}% defence while the city has size 6 or less."),
            What::CityDefence => {
                format!("+{n}% defence at any size. City Walls do not add to it.")
            }
            What::ShieldsFromGuns(a) => format!(
                "{} must destroy it before they can hit anything else.",
                arm(a, "Guns on land", "Ships", "Aircraft")
            ),
            What::ShootsAtShips => "Shoots at enemy ships that pass by.".into(),
            What::ShootsAtPlanes => format!("Shoots at {n}% of the aircraft that bomb the city."),
            What::StopsNukes => format!("Stops {n}% of all nuclear strikes against you."),
            What::AgainstBarbarians => format!("+{n}% strength against barbarians."),
            What::Trains(a) => {
                let units = arm(a, "land units", "ships", "aircraft");
                format!("New {units} are veterans, and hurt ones are whole again in one turn.")
            }
            What::HealsAbroad => "Your units can heal in enemy land.".into(),
            What::UpgradeCost => format!("Upgrades of units cost {n}% of the price."),
            What::ShipMoves => {
                format!("Your ships go {n} tile further. Two such wonders do not add up.")
            }
            What::FreeUnit(unit) => {
                let unit = &units().units[usize::from(unit)].name;
                format!("A free {unit} every {n} turns.")
            }
            What::LeaderOdds => {
                format!("Elite units bring a Great Leader in 1 of {n} wins when they attack.")
            }
            What::BuildsArmies => "The city can build Armies without a Leader.".into(),
            What::ArmyStrength => "Your Armies fight a little better.".into(),
            What::ArmySize => format!("Your Armies hold {n} units."),
            What::Trade(a) => format!(
                "Goods can go {} to other cities that have it.",
                arm(a, "by land", "by sea", "by air")
            ),
            What::SafeOnSea => "Early ships are safe on the sea, and Harbors trade over it.".into(),
            What::SafeOnOcean => "Ships are safe on the ocean, and Harbors trade over it.".into(),
            What::PaysTradeUpkeep => "Pays the upkeep of all your buildings for trade.".into(),
            What::Interest => {
                format!("Pays {n}% of the gold you have saved each turn, at most 50.")
            }
            What::WealthPrice => format!("Wealth gives 1 gold for {n} shields."),
            What::CitizenPollution => format!("Its citizens cause at most {n} pollution."),
            What::BuildingPollution => format!("Its buildings cause at most {n} pollution."),
            What::Meltdown => format!("In a turn of riots it can melt down, {n}%."),
            What::ActsAs(b) => format!("Counts as a {}{place}.", b.data().name),
            What::FreeAdvances => format!("{n} free advances at once."),
            What::FirstGetsAdvance => "Who has it first in the world gets a free advance.".into(),
            What::LearnsFromOthers => {
                format!("You learn what {n} nations you have met know already.")
            }
            What::SpaceshipPart => {
                format!("One of {n} parts of the spaceship. With all of them you can win.")
            }
            What::SpaceshipAllowed => "Your cities can build the parts of the spaceship.".into(),
            What::NukesAllowed => "Every nation can build nuclear weapons.".into(),
            What::Elections => {
                format!("A vote every {n} turns. More than half of the votes wins the game.")
            }
            What::Spies => "You can send spies to other nations.".into(),
            What::WorkersBuild(work) => {
                let work = match work {
                    Work::Outpost => "Outposts",
                    Work::Fortress => "Fortresses",
                    Work::Barricade => "Barricades",
                    Work::Forest => "forests",
                    Work::Railroad => "railroads",
                    Work::DryField => "fields far from fresh water",
                    Work::Airfield => "Airfields",
                    Work::RadarTower => "Radar Towers",
                };
                format!("Workers can make {work}.")
            }
            What::WorkerSpeed => format!("Workers work at {n}% of the speed."),
            What::Bridges => "A river no longer slows you down on a road.".into(),
            What::NoPlague => "Flood plains no longer make anybody sick.".into(),
            What::SaleIntoWork => {
                format!("{n}% of the shields of a building you sell go into the work at hand.")
            }
            What::SeesWorld => "You see the whole map.".into(),
            What::PrecisionBombing => "Stealth aircraft can aim at single buildings.".into(),
            What::Treaty(treaty) => {
                let treaty = match treaty {
                    Treaty::Embassy => "embassies",
                    Treaty::Alliance => "military alliances",
                    Treaty::Passage => "the right of passage",
                    Treaty::Introduction => "introductions to others",
                    Treaty::Maps => "an exchange of maps",
                    Treaty::DefencePact => "defence pacts",
                    Treaty::Embargo => "embargoes",
                };
                format!("You can agree on {treaty}.")
            }
            What::Draft => "You can draft citizens as soldiers.".into(),
            What::Mobilization => "You can mobilize for war.".into(),
            What::Specialist(Specialist::Policeman) => "Citizens can become policemen.".into(),
            What::Specialist(Specialist::Engineer) => "Citizens can become civil engineers.".into(),
        }
    }
}

/// All the sentences, one after the other.
#[must_use]
pub fn words(effects: &[Effect]) -> String {
    let all: Vec<String> = effects.iter().map(Effect::words).collect();
    all.join(" ")
}

/// What a government is like, in words for people. The values are those of the record itself.
#[must_use]
pub fn government_words(g: &NativeGovernment) -> String {
    let hurry = match g.hurry_method {
        HurryMethod::None => "Nothing can be hurried.",
        HurryMethod::Population => "Work is hurried with citizens.",
        HurryMethod::Gold => "Work is hurried with gold.",
    };
    let corruption = match g.corruption {
        CorruptionClass::Minimal => "Very little is lost to corruption.",
        CorruptionClass::Nuisance => "Little is lost to corruption.",
        CorruptionClass::Problematic => "Some is lost to corruption.",
        CorruptionClass::Rampant => "Much is lost to corruption.",
        CorruptionClass::Catastrophic => "Everything is lost to corruption.",
        CorruptionClass::Communal => "All cities lose the same to corruption.",
    };
    let mut all = vec![hurry.to_owned(), corruption.to_owned()];
    if g.flags.iter().any(|f| f == "CommerceBonus") {
        all.push("+1 commerce on each tile that has some.".into());
    }
    all.push(match g.war_weariness {
        0 => "Nobody minds a long war.".into(),
        1 => "A long war makes citizens unhappy.".into(),
        _ => "A long war makes citizens very unhappy.".to_owned(),
    });
    if g.worker_speed_percent != 100 {
        all.push(format!("Workers work at {}%.", g.worker_speed_percent));
    }
    if g.military_police_limit > 0 {
        let n = g.military_police_limit;
        all.push(format!("Up to {n} units keep order in a city."));
    }
    let free = [
        g.town_free_units,
        g.city_free_units,
        g.metropolis_free_units,
    ];
    let price = g.cost_per_excess_unit_gold;
    if free.iter().any(|n| *n > 0) {
        let [town, city, large] = free;
        all.push(format!(
            "Free units for each city by its size: {town}, {city} or {large}. More cost {price} gold."
        ));
    } else if g.free_units == 0 && price > 0 {
        all.push(format!("Each unit costs {price} gold."));
    }
    all.join(" ")
}

#[cfg(test)]
mod tests {
    use super::super::engine_rules::published_building_effects;
    use super::*;

    /// The sum of the percents or citizens of `what` in the city that has `building`.
    fn sum(building: Building, what: &[What]) -> i32 {
        let all = building_effects(building).iter();
        let all = all.filter(|e| e.scope == Scope::City && what.contains(&e.what));
        all.map(|e| e.amount).sum()
    }

    #[test]
    fn the_values_are_those_the_game_reckons_with() {
        for b in Building::all() {
            let game = published_building_effects(b);
            let shields = [What::Shields, What::FactoryShields, What::PowerShields];
            assert_eq!(sum(b, &[What::Science]), game.science_bonus_pct, "{b:?}");
            assert_eq!(sum(b, &[What::Gold]), game.gold_bonus_pct, "{b:?}");
            assert_eq!(sum(b, &shields), game.shield_bonus_pct, "{b:?}");
            assert_eq!(sum(b, &[What::Content]), game.make_content, "{b:?}");
        }
    }

    #[test]
    fn a_wonder_for_a_continent_stands_for_the_building_the_rules_name() {
        for b in Building::all() {
            let stands = building_effects(b).iter().find_map(|e| match e.what {
                What::ActsAs(other) => Some(other),
                _ => None,
            });
            assert_eq!(stands, b.data().gain_on_continent, "{}", b.data().name);
        }
    }

    #[test]
    fn every_building_does_something_and_says_it() {
        for b in Building::all() {
            let all = building_effects(b);
            assert!(!all.is_empty(), "{}", b.data().name);
            assert!(all.iter().all(|e| e.words().ends_with('.')));
        }
    }
}
