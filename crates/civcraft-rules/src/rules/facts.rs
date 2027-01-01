//! The rules as facts between numbered things, without a word of text: what a program reasons
//! over that knows neither our types nor our names.
//!
//! A thing has an address of two bytes, its [`Kind`] and its number in the catalog of that kind.
//! Both never change their meaning; new ones go to the end. A fact is twelve bytes, six pairs:
//!
//! | pair | |
//! | --- | --- |
//! | 0 | the thing it is about: kind, number |
//! | 1 | the [`Relation`], and the scope of an effect |
//! | 2 | the other thing: kind, number |
//! | 3 | how much, and 0 |
//! | 4 | what an effect is about, such as a building it stands for: kind, number |
//! | 5 | 0, 0 |
//!
//! Kind 0 is no kind, so a pair of zeros says nothing.

use super::effects::{Effect, What, building_effects, tech_effects};
use super::native::units;
use super::tree::{Gift, gifts, leads_directly};
use super::{Building, Requirement, Tech};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Kind {
    Advance = 1,
    Building = 2,
    Unit = 3,
    Government = 4,
    Resource = 5,
    /// What changes, see [`What::code`].
    Effect = 6,
    /// What else an effect can be about.
    Arm = 7,
    Work = 8,
    Treaty = 9,
    Specialist = 10,
}

impl Kind {
    /// The highest number a kind has.
    pub const LAST: u8 = Self::Specialist as u8;
}

/// A thing: its kind and its number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Address(pub u8, pub u8);

impl Address {
    pub const NONE: Self = Self(0, 0);

    /// # Panics
    /// The number is not one of a byte. No catalog is that long.
    #[must_use]
    pub fn new(kind: Kind, number: usize) -> Self {
        Self(
            kind as u8,
            u8::try_from(number).expect("a catalog of less than 256"),
        )
    }

    #[must_use]
    pub fn of(tech: Tech) -> Self {
        Self::new(Kind::Advance, tech.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Relation {
    /// An advance can be begun only after the other.
    Needs = 1,
    /// An advance makes the other thing possible, or shows it.
    Gives = 2,
    /// A thing has this effect.
    Does = 3,
    /// A building or unit cannot be made without the other, besides its advance.
    Requires = 4,
    /// An advance ends the effects of a building.
    Ends = 5,
}

impl Relation {
    pub const ALL: [Self; 5] = [
        Self::Needs,
        Self::Gives,
        Self::Does,
        Self::Requires,
        Self::Ends,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Fact {
    pub from: Address,
    pub relation: Relation,
    pub to: Address,
    /// Of an effect; 0 for every other relation.
    pub scope: u8,
    pub amount: u8,
    pub about: Address,
}

impl Fact {
    const fn plain(from: Address, relation: Relation, to: Address) -> Self {
        Self {
            from,
            relation,
            to,
            scope: 0,
            amount: 0,
            about: Address::NONE,
        }
    }

    fn effect(from: Address, effect: Effect) -> Self {
        let (number, about) = effect.what.code();
        let kind = match effect.what {
            What::ContentWith(_) | What::ActsAs(_) => Kind::Building,
            What::FreeUnit(_) => Kind::Unit,
            What::ShieldsFromGuns(_) | What::Trains(_) | What::Trade(_) => Kind::Arm,
            What::WorkersBuild(_) => Kind::Work,
            What::Treaty(_) => Kind::Treaty,
            What::Specialist(_) => Kind::Specialist,
            _ => Kind::Effect,
        };
        Self {
            scope: effect.scope as u8,
            amount: u8::try_from(effect.amount).expect("no effect is larger than a byte"),
            about: if kind == Kind::Effect {
                Address::NONE
            } else {
                Address(kind as u8, about)
            },
            ..Self::plain(from, Relation::Does, Address(Kind::Effect as u8, number))
        }
    }

    #[must_use]
    pub const fn bytes(self) -> [u8; 12] {
        let (from, to, about) = (self.from, self.to, self.about);
        [
            from.0,
            from.1,
            self.relation as u8,
            self.scope,
            to.0,
            to.1,
            self.amount,
            0,
            about.0,
            about.1,
            0,
            0,
        ]
    }
}

/// Every fact of the rules, in a fixed order.
#[must_use]
pub fn facts() -> Vec<Fact> {
    let mut all = Vec::new();
    for tech in Tech::all().filter(|t| t.is_researchable_advance()) {
        let from = Address::of(tech);
        for need in leads_directly(tech).iter() {
            all.push(Fact::plain(from, Relation::Needs, Address::of(need)));
        }
        for gift in gifts(tech) {
            let to = match gift {
                Gift::Building(b) => Address::new(Kind::Building, b.0),
                Gift::Unit(i, _) => Address::new(Kind::Unit, i),
                Gift::Government(i) => Address::new(Kind::Government, i),
                Gift::Resource(r) => Address::new(Kind::Resource, r as usize),
                Gift::Effect(_) => continue,
            };
            all.push(Fact::plain(from, Relation::Gives, to));
        }
        let effects = tech_effects(tech).iter();
        all.extend(effects.map(|e| Fact::effect(from, *e)));
    }
    for building in Building::all() {
        let from = Address::new(Kind::Building, building.0);
        let effects = building_effects(building).iter();
        all.extend(effects.map(|e| Fact::effect(from, *e)));
        for (need, present) in building.data().requirements {
            let to = match *need {
                Requirement::Improvement(b) => Address::new(Kind::Building, b),
                Requirement::Resource(r) => Address::new(Kind::Resource, r),
                Requirement::Government(g) => Address::new(Kind::Government, g),
                _ => continue,
            };
            if *present {
                all.push(Fact::plain(from, Relation::Requires, to));
            }
        }
        for (end, _) in building.data().obsolete {
            if let Requirement::Tech(t) = *end {
                all.push(Fact::plain(Address::of(Tech(t)), Relation::Ends, from));
            }
        }
    }
    for (i, unit) in units().units.iter().enumerate() {
        let from = Address::new(Kind::Unit, i);
        for resource in super::tree::resources() {
            if unit.required_resources.iter().any(|r| r == resource.name()) {
                let to = Address::new(Kind::Resource, resource as usize);
                all.push(Fact::plain(from, Relation::Requires, to));
            }
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn no_fact_is_told_twice_and_none_leads_to_nothing() {
        let all = facts();
        let different: HashSet<[u8; 12]> = all.iter().map(|f| f.bytes()).collect();
        assert_eq!(different.len(), all.len());
        for f in &all {
            assert!((1..=Kind::LAST).contains(&f.from.0), "{f:?}");
            assert!((1..=Kind::LAST).contains(&f.to.0), "{f:?}");
        }
    }

    /// Who has kept facts reads them again after an update. So these numbers stay.
    #[test]
    fn addresses_and_codes_keep_their_meaning() {
        let library = Address::new(Kind::Building, Building::LIBRARY.0);
        let science = facts().into_iter().find(|f| f.from == library).unwrap();
        assert_eq!(science.bytes(), [2, 12, 3, 0, 6, 0, 50, 0, 0, 0, 0, 0]);
        let pyramids = Address::new(Kind::Building, Building::PYRAMIDS.0);
        let stands = facts().into_iter().find(|f| f.from == pyramids).unwrap();
        assert_eq!(stands.bytes(), [2, 47, 3, 2, 6, 45, 0, 0, 2, 9, 0, 0]);
        let last = What::Specialist(super::super::effects::Specialist::Engineer);
        assert_eq!(last.code(), (64, 1));
    }
}
