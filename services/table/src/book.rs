//! The book of the game: what every advance, unit, building, government and resource is, and what
//! leads to it. It is the same for everybody, so a page asks for it once.
//!
//! Everything comes from the rules: what is needed for what from `rules::tree`, and what a thing
//! does from the values in `rules::effects`, which a program reasons over and which say their own
//! sentence here.

use civcraft_rules::rules::effects::{building_effects, government_words, tech_effects, words};
use civcraft_rules::rules::native::{NativeUnit, governments, units};
use civcraft_rules::rules::{Genus, Requirement, TechEra};
use civcraft_sim::agent_api::{Building, Tech, Terrain, UnitKind};
use std::collections::BTreeMap;
use std::sync::OnceLock;

fn needs(requirements: &[(Requirement, bool)]) -> String {
    let building = |index: usize| {
        let found = Building::all().find(|b| b.0 == index);
        found.map_or("", |b| b.data().name)
    };
    let resource = |index: usize| {
        let all = Terrain::ALL.iter().flat_map(|t| t.resource_options());
        let mut all = all.copied();
        let found = all.find(|r| *r as usize == index);
        found.map_or("", |r| r.name())
    };
    let words = requirements.iter().filter_map(|(what, present)| {
        Some(match *what {
            Requirement::Tech(_) => return None,
            Requirement::Improvement(b) => format!("a {} in the city", building(b)),
            Requirement::River => "a river beside the city".into(),
            Requirement::FreshWater if !present => "a city without fresh water".into(),
            Requirement::FreshWater => "fresh water beside the city".into(),
            Requirement::Sea => "a city on the coast".into(),
            Requirement::Water => "a city beside water".into(),
            Requirement::MinSize(size) => format!("a city of size {size}"),
            Requirement::OwnerHalfOptimalCities => "a nation with many cities".into(),
            Requirement::Government(g) => {
                let all = &governments().governments;
                format!("{} as the government", all.get(g).map_or("", |g| &g.name))
            }
            Requirement::OwnerArmyCount(n) => format!("{n} Armies"),
            Requirement::OwnerBuildingCount(n, b) => format!("{n} times {}", building(b)),
            Requirement::Resource(r) => resource(r).into(),
            Requirement::ResourceInCityRadius(r) => format!("{} near the city", resource(r)),
            Requirement::OwnerArmyVictory => "a battle won with an Army".into(),
        })
    });
    words.collect::<Vec<_>>().join(", ")
}

/// What a unit can do that its three numbers do not say.
fn skills(u: &NativeUnit) -> String {
    let can = |skill: &str| u.capabilities.iter().any(|c| c == skill);
    let mut words = Vec::new();
    let mut say = |so: bool, what: String| {
        if so {
            words.push(what);
        }
    };
    say(can("FoundCity"), "Founds cities.".into());
    say(can("Worker"), "Builds roads, mines and fields.".into());
    say(can("JoinCity"), "Can join a city.".into());
    let (people, health) = (u.population_cost, u.hit_point_bonus);
    say(people > 0, format!("Takes {people} from the city's size."));
    say(health != 0, format!("{health:+} health."));
    let (strength, reach, shots) = (u.bombard_strength, u.bombard_range, u.rate_of_fire);
    let far = if reach > 0 {
        format!(", {reach} tiles far")
    } else {
        String::new()
    };
    let strikes = format!("Bombards with strength {strength}{far}, {shots} shots.");
    say(strength > 0, strikes);
    let load = u.capacity;
    say(load > 0, format!("Carries {load} units."));
    say(can("Blitz"), "Can attack several times a turn.".into());
    say(can("Amphibious"), "Can attack from a ship.".into());
    say(can("Paradrop"), "Can jump by parachute.".into());
    say(can("IgnoreTerrain"), "No terrain slows it down.".into());
    say(can("HiddenNationality"), "Hides whose it is.".into());
    say(can("Nuclear"), "A nuclear weapon.".into());
    words.join(" ")
}

/// A line for each entry, its fields between tabs:
///
/// | | |
/// | --- | --- |
/// | `t` | number, name, era, whether the next era needs it, numbers of what leads to it, text |
/// | `u` | number, advance or nothing, its nation or nothing, resources, unit it becomes, text |
/// | `b` | number, advance or nothing, kind, upkeep, culture, needs, what ends it, text |
/// | `g` | name, advance or nothing, text |
/// | `r` | number, the advance that shows it or nothing |
#[must_use]
pub fn book() -> &'static str {
    static BOOK: OnceLock<String> = OnceLock::new();
    BOOK.get_or_init(write)
}

/// The tree of advances as a page of Mermaid diagrams, one for each age: `docs/ADVANCES.md`.
///
/// An arrow goes from what is needed to what it leads to. Dashed are the advances that the next
/// age does not ask for.
#[must_use]
pub fn advances_page() -> String {
    let all: Vec<Tech> = Tech::all()
        .filter(|t| t.is_researchable_advance())
        .collect();
    let mut page = String::from(
        "# The advances\n\nMade from the rules by `book::advances_page`, and a test compares it. \
         An arrow goes from what is\nneeded to what it leads to. The next age asks for everything \
         but the dashed ones.\n",
    );
    for age in TechEra::ALL {
        page += &format!("\n## {}\n\n```mermaid\nflowchart LR\n", age.name());
        let here: Vec<Tech> = all.iter().copied().filter(|t| t.era() == age).collect();
        for t in &here {
            let gives = Building::all().filter(|b| {
                let needs = b.data().requirements.iter();
                needs.clone().any(|(n, _)| *n == Requirement::Tech(t.0))
            });
            let units = UnitKind::all().filter(|k| k.is_common() && k.required_tech() == Some(*t));
            let gives = gives
                .map(|b| b.data().name)
                .chain(units.map(UnitKind::name));
            let gives = gives.collect::<Vec<_>>().join(", ");
            let more = if gives.is_empty() { "" } else { "<br>" };
            page += &format!("    t{}[\"<b>{}</b>{more}{gives}\"]\n", t.0, t.name());
        }
        for t in &here {
            for from in t.prerequisites() {
                page += &format!("    t{} --> t{}\n", from.0, t.0);
            }
        }
        let extra = here.iter().filter(|t| t.optional_for_era());
        let extra: Vec<String> = extra.map(|t| format!("t{}", t.0)).collect();
        if !extra.is_empty() && age != TechEra::Modern {
            page += "    classDef extra stroke-dasharray: 5 4\n";
            page += &format!("    class {} extra\n", extra.join(","));
        }
        page += "```\n";
    }
    page
}

fn write() -> String {
    let mut lines = String::new();
    let number = |tech: Option<Tech>| tech.map_or_else(String::new, |t| t.0.to_string());
    for t in Tech::all().filter(|t| t.is_researchable_advance()) {
        let before: Vec<_> = t.prerequisites().iter().map(|p| p.0.to_string()).collect();
        lines += &format!(
            "t\t{}\t{}\t{}\t{}\t{}\t{}\n",
            t.0,
            t.name(),
            t.era().index(),
            u8::from(t.is_required_for_era()),
            before.join(","),
            words(tech_effects(t)),
        );
    }
    let all: BTreeMap<&str, &NativeUnit> =
        units().units.iter().map(|u| (u.name.as_str(), u)).collect();
    for (i, kind) in UnitKind::all().enumerate() {
        let Some(u) = all.get(kind.name()) else {
            continue;
        };
        let whose = match &u.restricted_to {
            some if !some.is_empty() => some.join(", "),
            _ => u.unique_civilization.clone(),
        };
        let next = UnitKind::all().position(|k| {
            let other = all.get(k.name());
            !u.upgrade_to.is_empty() && other.is_some_and(|o| o.id == u.upgrade_to)
        });
        lines += &format!(
            "u\t{i}\t{}\t{whose}\t{}\t{}\t{}\n",
            number(kind.required_tech()),
            u.required_resources.join(", "),
            next.map_or_else(String::new, |n| n.to_string()),
            skills(u),
        );
    }
    for b in Building::all() {
        let data = b.data();
        let advance = |list: &[(Requirement, bool)]| {
            list.iter().find_map(|(what, _)| match what {
                Requirement::Tech(t) => Some(t.to_string()),
                _ => None,
            })
        };
        let kind = match data.genus {
            Genus::Improvement => "Building",
            Genus::SmallWonder => "Small wonder, one for each nation",
            Genus::GreatWonder => "Great wonder, one in the whole world",
            Genus::Special => "Part of the spaceship",
            Genus::Convert => "No building",
        };
        lines += &format!(
            "b\t{}\t{}\t{kind}\t{}\t{}\t{}\t{}\t{}\n",
            b.0,
            advance(data.requirements).unwrap_or_default(),
            data.upkeep,
            data.culture_per_turn,
            needs(data.requirements),
            advance(data.obsolete).unwrap_or_default(),
            words(building_effects(b)),
        );
    }
    for g in &governments().governments {
        let (name, text) = (&g.name, government_words(g));
        lines += &format!("g\t{name}\t{}\t{text}\n", number(g.technology));
    }
    let all = Terrain::ALL.iter().flat_map(|t| t.resource_options());
    let all: BTreeMap<usize, _> = all.map(|&r| (r as usize, r)).collect();
    for (i, resource) in all {
        lines += &format!("r\t{i}\t{}\n", number(resource.visibility_tech()));
    }
    lines
}
