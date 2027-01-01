//! The tree of advances, to reckon with: sets of advances are bits, and every question about the
//! way from here to there is a few operations on them.

use super::effects::{Effect, What, building_effects, tech_effects};
use super::native::{NativeUnit, governments, units};
use super::{Building, Requirement, Tech, TechEra};
use crate::world::{Resource, Terrain};
use std::sync::OnceLock;

/// A set of advances. Bit `n` is the advance with the number `n`, which never changes its meaning,
/// so a set can be kept and compared later.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Advances(u128);

impl Advances {
    pub const NONE: Self = Self(0);

    /// An advance that is none of the catalog, such as "no goal", is left out.
    #[must_use]
    pub fn with(self, tech: Tech) -> Self {
        if tech.is_researchable_advance() && tech.0 < 128 {
            Self(self.0 | 1 << tech.0)
        } else {
            self
        }
    }

    #[must_use]
    pub const fn has(self, tech: Tech) -> bool {
        tech.0 < 128 && self.0 >> tech.0 & 1 == 1
    }

    #[must_use]
    pub const fn and(self, other: Self) -> Self {
        Self(self.0 & other.0)
    }

    #[must_use]
    pub const fn or(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    #[must_use]
    pub const fn without(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }

    #[must_use]
    pub const fn len(self) -> usize {
        self.0.count_ones() as usize
    }

    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Two words of 64 bits, the low one first.
    #[must_use]
    pub const fn words(self) -> [u64; 2] {
        [self.0 as u64, (self.0 >> 64) as u64]
    }

    pub fn iter(self) -> impl Iterator<Item = Tech> {
        (0..128).map(Tech).filter(move |t| self.has(*t))
    }
}

impl FromIterator<Tech> for Advances {
    fn from_iter<I: IntoIterator<Item = Tech>>(all: I) -> Self {
        all.into_iter().fold(Self::NONE, Self::with)
    }
}

fn all() -> impl Iterator<Item = Tech> {
    Tech::all().filter(|t| t.is_researchable_advance())
}

/// For each advance, what must be known at the moment it is begun: what it is built on, and all
/// that the ages before its own ask for.
fn direct(tech: Tech) -> Advances {
    let ages = all().filter(|t| t.era() < tech.era() && t.is_required_for_era());
    ages.chain(tech.prerequisites().iter().copied()).collect()
}

fn tables() -> &'static [[Advances; 2]; 128] {
    static TABLES: OnceLock<Box<[[Advances; 2]; 128]>> = OnceLock::new();
    TABLES.get_or_init(|| {
        let mut tables = Box::new([[Advances::NONE; 2]; 128]);
        for tech in all() {
            let near = direct(tech);
            let (mut whole, mut last) = (near, Advances::NONE);
            while whole != last {
                last = whole;
                whole = last.iter().map(direct).fold(last, Advances::or);
            }
            tables[tech.0] = [near, whole];
        }
        tables
    })
}

/// Everything that has to be known before `tech`, however far back.
#[must_use]
pub fn before(tech: Tech) -> Advances {
    tables().get(tech.0).map_or(Advances::NONE, |t| t[1])
}

/// What must be known at the moment `tech` is begun, and no more.
#[must_use]
pub fn leads_directly(tech: Tech) -> Advances {
    tables().get(tech.0).map_or(Advances::NONE, |t| t[0])
}

/// What a nation that knows `known` may research now.
#[must_use]
pub fn open(known: Advances) -> Advances {
    let ready = |t: &Tech| !known.has(*t) && tables()[t.0][0].without(known).is_empty();
    all().filter(ready).collect()
}

/// What is still missing for `goal`, with the goal itself: its number is the number of steps.
#[must_use]
pub fn missing(known: Advances, goal: Tech) -> Advances {
    before(goal).with(goal).without(known)
}

/// What becomes possible with an advance.
#[derive(Clone, Copy, Debug)]
pub enum Gift {
    Building(Building),
    /// By its place in the catalog of units. `None` of the nations is named if all may build it.
    Unit(usize, &'static NativeUnit),
    /// By its place in the catalog of governments.
    Government(usize),
    /// It shows on the map from then on.
    Resource(Resource),
    Effect(Effect),
}

#[must_use]
pub fn needed_for(building: Building) -> Option<Tech> {
    let needs = building.data().requirements.iter();
    needs.clone().find_map(|(what, _)| match what {
        Requirement::Tech(t) => Some(Tech(*t)),
        _ => None,
    })
}

/// The resources of the land, each once, in the order of their numbers.
#[must_use]
pub fn resources() -> Vec<Resource> {
    let all = Terrain::ALL.iter().flat_map(|t| t.resource_options());
    let mut all: Vec<Resource> = all.copied().collect();
    all.sort_by_key(|r| *r as usize);
    all.dedup();
    all
}

#[must_use]
pub fn gifts(tech: Tech) -> Vec<Gift> {
    let buildings = Building::all().filter(|b| needed_for(*b) == Some(tech));
    let index = |id: &str| super::technologies::runtime_index(id);
    let army = units().units.iter().enumerate();
    let army = army.filter(|(_, u)| index(&u.required_technology) == Some(tech.0));
    let states = governments().governments.iter().enumerate();
    let states = states.filter(|(_, g)| g.technology == Some(tech));
    let ground = resources();
    let ground = ground
        .into_iter()
        .filter(|r| r.visibility_tech() == Some(tech));
    let mut all: Vec<Gift> = buildings.map(Gift::Building).collect();
    all.extend(army.map(|(i, u)| Gift::Unit(i, u)));
    all.extend(states.map(|(i, _)| Gift::Government(i)));
    all.extend(ground.map(Gift::Resource));
    all.extend(tech_effects(tech).iter().copied().map(Gift::Effect));
    all
}

/// One way to have more of something.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Way {
    pub tech: Tech,
    /// What has to be built then; nothing if the advance itself does it.
    pub building: Option<Building>,
    pub effect: Effect,
    /// Advances from here to there, 0 if it is known already.
    pub steps: usize,
}

/// Every way to `what` for a nation that knows `known`, the shortest first. A wonder that stands
/// for a building in many cities counts as a way to what that building does.
#[must_use]
pub fn ways_to(known: Advances, what: What) -> Vec<Way> {
    let steps = |tech| missing(known, tech).len();
    let mut ways = Vec::new();
    for building in Building::all() {
        let Some(tech) = needed_for(building) else {
            continue;
        };
        for effect in building_effects(building) {
            let found = match effect.what {
                What::ActsAs(other) => building_effects(other).iter().find(|o| o.what == what),
                own if own == what => Some(effect),
                _ => None,
            };
            if let Some(found) = found {
                ways.push(Way {
                    tech,
                    building: Some(building),
                    effect: Effect {
                        scope: effect.scope,
                        ..*found
                    },
                    steps: steps(tech),
                });
            }
        }
    }
    for tech in all() {
        let own = tech_effects(tech).iter().filter(|e| e.what == what);
        ways.extend(own.map(|effect| Way {
            tech,
            building: None,
            effect: *effect,
            steps: steps(tech),
        }));
    }
    ways.sort_by_key(|w| (w.steps, w.tech.0));
    ways
}

/// How far each age reaches: an age begins when all that the ones before it ask for is known.
#[must_use]
pub fn age(known: Advances) -> TechEra {
    let begun = |era: &TechEra| {
        let asked = all().filter(|t| t.era() < *era && t.is_required_for_era());
        asked.collect::<Advances>().without(known).is_empty()
    };
    let last = TechEra::ALL.into_iter().rev().find(begun);
    last.unwrap_or(TechEra::Ancient)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(name: &str) -> Tech {
        all().find(|t| t.name() == name).expect(name)
    }

    #[test]
    fn a_set_keeps_what_is_put_in_and_fits_into_two_words() {
        assert!(all().all(|t| t.0 < 128));
        let set: Advances = all().collect();
        assert_eq!((set.len(), set.iter().count()), (83, 83));
        let [low, high] = set.words();
        assert_eq!(low.count_ones() + high.count_ones(), 83);
        assert_eq!(Advances::NONE.with(Tech::UNSET).with(Tech::FUTURE).len(), 0);
    }

    /// Whoever always takes one of what is open learns everything, and needs as many steps as
    /// were missing.
    #[test]
    fn what_is_open_leads_to_everything() {
        let mut known = Advances::NONE;
        let goal = named("Monarchy");
        for _ in 0..83 {
            let next = open(known).iter().next().expect("something is open");
            assert!(before(next).without(known).is_empty());
            let left = missing(known, goal).len();
            known = known.with(next);
            let now = missing(known, goal).len();
            assert_eq!(left - now, usize::from(before(goal).with(goal).has(next)));
        }
        assert!(open(known).is_empty());
        assert_eq!(age(known), TechEra::Modern);
    }

    #[test]
    fn the_next_age_asks_for_the_one_before() {
        assert_eq!(age(Advances::NONE), TechEra::Ancient);
        let asked = all().filter(|t| t.era() == TechEra::Ancient && t.is_required_for_era());
        let asked: Advances = asked.collect();
        assert!(asked.without(before(named("Feudalism"))).is_empty());
        assert_eq!(age(asked), TechEra::MiddleAges);
        assert!(!before(named("Feudalism")).has(named("Monarchy")));
    }

    #[test]
    fn a_question_for_more_science_has_answers_in_order() {
        let ways = ways_to(Advances::NONE, What::Science);
        let first = ways.first().unwrap();
        assert_eq!(first.building, Some(Building::LIBRARY));
        assert_eq!(
            first.steps,
            missing(Advances::NONE, named("Literature")).len()
        );
        assert!(ways.is_sorted_by_key(|w| w.steps));
        // The Internet stands for a Research Lab in each city of its continent.
        let net = ways.iter().find(|w| w.building == Some(Building::INTERNET));
        assert_eq!(
            net.unwrap().effect.scope,
            super::super::effects::Scope::Continent
        );
        let known: Advances = before(named("Literature")).with(named("Literature"));
        assert_eq!(ways_to(known, What::Science)[0].steps, 0);
    }

    #[test]
    fn every_building_and_unit_that_needs_an_advance_is_a_gift_of_it() {
        let all: Vec<Gift> = all().flat_map(gifts).collect();
        let count = |f: fn(&Gift) -> bool| all.iter().filter(|g| f(g)).count();
        let buildings = Building::all().filter(|b| needed_for(*b).is_some());
        assert_eq!(count(|g| matches!(g, Gift::Building(_))), buildings.count());
        assert_eq!(count(|g| matches!(g, Gift::Unit(..))), 82);
        assert_eq!(count(|g| matches!(g, Gift::Resource(_))), 8);
    }
}
