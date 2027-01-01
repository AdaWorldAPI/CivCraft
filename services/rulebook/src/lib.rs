//! The rules of CivCraft as relations in lance-graph's resident cube.
//!
//! [`facts`](civcraft_rules::rules::facts) gives every thing of the rules an address of two bytes.
//! Here each kind is a tile and each number a place in it, so an address is a coordinate of the
//! cube as it stands, and nothing is translated. Questions about the way from here to there are
//! lance-graph's own: a walk along one relation, held inside a set.

use civcraft_rules::rules::facts::{Address, Fact, Kind, Relation, facts};
use civcraft_rules::rules::tree::Advances;
use civcraft_rules::rules::{Tech, effects::What};
use std::collections::{HashMap, hash_map::Entry};

use lance_graph_dt64::dr::{LocalMap, MapTable, TileId, Width};
use lance_graph_xlog::cube::{Cube, CubeRefusal, RelId, SetExpr, SetId};

const SIDE: usize = 256;

fn id(at: Address) -> u32 {
    u32::from(at.0) << 8 | u32::from(at.1)
}

pub struct Rulebook {
    table: MapTable,
    cube: Cube,
    facts: Vec<Fact>,
    every_advance: SetId,
    nothing: SetId,
    /// A set of its own for each advance and each effect, by address. So a question is put
    /// together from sets that are there, and the cube does not grow with every one.
    alone: HashMap<Address, SetId>,
}

impl Rulebook {
    /// # Errors
    /// lance-graph refuses the relations, which no rules of this game have caused yet.
    pub fn open() -> Result<Self, CubeRefusal> {
        let facts = facts();
        let tiles: Vec<TileId> = (0..=Kind::LAST).map(TileId::from).collect();
        let mut table = MapTable::new(1, 1);
        let maps = tiles.iter().map(|&tile| {
            let places = (0..=u8::MAX).map(|n| id(Address(tile as u8, n)).into());
            let places: Vec<u64> = places.collect();
            let map = LocalMap::prepare(Width::W256, &places).expect("256 places fit");
            (tile, Some(map))
        });
        table.advance(1, 1, maps.collect());
        let relations: Vec<Vec<(u32, u32)>> = Relation::ALL
            .iter()
            .map(|r| {
                let of = facts.iter().filter(|f| f.relation == *r);
                let mut pairs: Vec<_> = of.map(|f| (id(f.from), id(f.to))).collect();
                pairs.sort_unstable();
                pairs.dedup();
                pairs
            })
            .collect();
        let relations: Vec<&[(u32, u32)]> = relations.iter().map(Vec::as_slice).collect();
        let mut cube = Cube::new_tiled(&table, &table.seal(), &tiles, &relations)?;
        let all = Tech::all().filter(|t| t.is_researchable_advance());
        let all: Vec<u32> = all.map(|t| id(Address::of(t))).collect();
        let every_advance = cube.add_set(&table, &all)?;
        let nothing = cube.add_set(&table, &[])?;
        let mut alone = HashMap::new();
        let advances = Tech::all().filter(|t| t.is_researchable_advance());
        let effects = facts.iter().filter(|f| f.relation == Relation::Does);
        for at in advances.map(Address::of).chain(effects.map(|f| f.to)) {
            if let Entry::Vacant(free) = alone.entry(at) {
                free.insert(cube.add_set(&table, &[id(at)])?);
            }
        }
        Ok(Self {
            table,
            cube,
            facts,
            every_advance,
            nothing,
            alone,
        })
    }

    const fn relation(relation: Relation) -> RelId {
        relation as RelId - 1
    }

    fn set(&self, all: impl Iterator<Item = Address>) -> SetExpr {
        let sets = all.filter_map(|at| self.alone.get(&at)).copied();
        let sets = sets.map(SetExpr::Set);
        sets.reduce(SetExpr::or)
            .unwrap_or(SetExpr::Set(self.nothing))
    }

    fn advances(mask: &[u64]) -> Advances {
        let from = Kind::Advance as usize * SIDE / 64;
        let words = mask.get(from..from + SIDE / 64).unwrap_or(&[]);
        let there = |t: &Tech| {
            words
                .get(t.0 / 64)
                .is_some_and(|w| w >> (t.0 % 64) & 1 == 1)
        };
        Tech::all().filter(there).collect()
    }

    /// What is still missing for `goal`, with the goal itself: the walk from it along
    /// [`Relation::Needs`], through what is not known.
    ///
    /// # Errors
    /// The cube refuses the question.
    pub fn missing(&self, known: Advances, goal: Tech) -> Result<Advances, CubeRefusal> {
        if known.has(goal) {
            return Ok(Advances::NONE);
        }
        let goal = self.set(std::iter::once(Address::of(goal)));
        let known = self.set(known.iter().map(Address::of));
        let unknown = SetExpr::and_not(SetExpr::Set(self.every_advance), known);
        let needs = Self::relation(Relation::Needs);
        let (mask, _) = self.cube.reach(&self.table, needs, &goal, &unknown)?;
        Ok(Self::advances(&mask))
    }

    /// The advances that bring something with this effect, whatever it is: back from the effect
    /// along [`Relation::Does`], and from there along [`Relation::Gives`].
    ///
    /// # Errors
    /// The cube refuses the question.
    pub fn brings(&self, what: What) -> Result<Advances, CubeRefusal> {
        let effect = self.set(std::iter::once(Address::new(
            Kind::Effect,
            usize::from(what.code().0),
        )));
        let column = |r: Relation, n: u8| SetExpr::column(Self::relation(r), n);
        // Each walk is one step: its steps may only land on what stands on the other side, and
        // nothing there leads on.
        let doers = SetExpr::reach_back(
            Self::relation(Relation::Does),
            effect,
            column(Relation::Does, 0),
        );
        let givers = SetExpr::reach_back(
            Self::relation(Relation::Gives),
            doers,
            column(Relation::Gives, 0),
        );
        Ok(Self::advances(&self.cube.set_mask(&self.table, &givers)?))
    }

    #[must_use]
    pub fn facts(&self) -> &[Fact] {
        &self.facts
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use civcraft_rules::rules::tree;

    fn all() -> impl Iterator<Item = Tech> {
        Tech::all().filter(|t| t.is_researchable_advance())
    }

    /// Two ways to the same answer that share nothing but the facts: bits in `tree`, and the walk
    /// in lance-graph. For every goal, from nothing and from eight places on the way.
    #[test]
    fn lance_graph_finds_the_same_way_to_every_advance() {
        let book = Rulebook::open().unwrap();
        let mut known = Advances::NONE;
        let mut asked = 0;
        for step in 0..=80 {
            if step % 10 == 0 {
                for goal in all() {
                    let here = tree::missing(known, goal);
                    assert_eq!(book.missing(known, goal).unwrap(), here, "{}", goal.name());
                    asked += here.len();
                }
            }
            let open = tree::open(known);
            // Not always the first, so that the ways differ.
            let next = open.iter().nth(step % open.len().max(1));
            known = next.map_or(known, |t| known.with(t));
        }
        assert!(asked > 1000, "these were no questions");
    }

    #[test]
    fn lance_graph_finds_what_brings_more_science() {
        let book = Rulebook::open().unwrap();
        let found = book.brings(What::Science).unwrap();
        // The bits also count the Internet, which only stands for a Research Lab.
        let ways = tree::ways_to(Advances::NONE, What::Science);
        let own = ways.iter().filter(|w| {
            let does = w
                .building
                .map(civcraft_rules::rules::effects::building_effects);
            does.is_some_and(|all| all.iter().any(|e| e.what == What::Science))
        });
        let own: Advances = own.map(|w| w.tech).collect();
        assert_eq!(found, own);
        assert!(found.len() >= 5);
        assert!(book.brings(What::SeesWorld).unwrap().len() == 1);
    }
}
