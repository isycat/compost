use std::{collections::HashMap, sync::LazyLock};

use super::{DatabaseEntry, PokemonDetailReferences, indexed_pokemon_relations, poke_search};

struct UsageSet {
    top_moves: Vec<(&'static str, f64)>,
    remaining_moves: Vec<&'static str>,
    abilities: HashMap<&'static str, f64>,
}

static SETS: LazyLock<HashMap<&str, UsageSet>> = LazyLock::new(|| {
    fn weighted(field: &'static str) -> impl Iterator<Item = (&'static str, f64)> {
        field
            .split('|')
            .filter(|item| !item.is_empty())
            .map(|item| {
                let (name, value) = item.rsplit_once('=').expect("bundled usage entry");
                (name, value.parse().expect("bundled usage percentage"))
            })
    }

    include_str!("../assets/halp/usage-sets.tsv")
        .lines()
        .map(|line| {
            let mut fields = line.split('\t');
            let name = fields.next().expect("bundled usage set");
            let mut moves = weighted(fields.next().expect("bundled moves"));
            let top_moves = moves.by_ref().take(10).collect();
            let remaining_moves = moves.map(|(name, _)| name).collect();
            let abilities = weighted(fields.next().expect("bundled abilities")).collect();
            (
                name,
                UsageSet {
                    top_moves,
                    remaining_moves,
                    abilities,
                },
            )
        })
        .collect()
});

static FORM_SETS: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| {
    include_str!("../assets/halp/usage-forms.tsv")
        .lines()
        .map(|line| line.split_once('\t').expect("bundled usage form"))
        .collect()
});

type AbilitySlot = (&'static str, bool, Option<f64>);

static ABILITIES: LazyLock<HashMap<&str, Vec<AbilitySlot>>> = LazyLock::new(|| {
    let mut result = HashMap::new();
    for &entry in super::DATABASE_ENTRIES
        .iter()
        .filter(|entry| entry.kind == 1)
    {
        let set = FORM_SETS.get(entry.name).and_then(|name| SETS.get(name));
        let cached = super::cached_pokemon_references(entry);
        let abilities = indexed_pokemon_relations(entry, 3)
            .iter()
            .map(|&name| {
                let usage = set
                    .and_then(|set| set.abilities.get(poke_search::name_key(name).as_str()))
                    .copied();
                let hidden = cached.is_some_and(|references| {
                    references
                        .abilities
                        .iter()
                        .any(|&(ability, hidden, _)| ability == name && hidden)
                });
                (name, hidden, usage)
            })
            .collect();
        result.insert(entry.name, abilities);
    }
    result
});

pub(super) fn detail_references(entry: DatabaseEntry) -> PokemonDetailReferences {
    let set = FORM_SETS.get(entry.name).and_then(|name| SETS.get(name));
    let abilities = ABILITIES
        .get(entry.name)
        .map(Vec::as_slice)
        .unwrap_or_default();
    PokemonDetailReferences {
        abilities,
        top_moves: set.map(|set| set.top_moves.as_slice()).unwrap_or_default(),
        remaining_usage_moves: set
            .map(|set| set.remaining_moves.as_slice())
            .unwrap_or_default(),
        learned_moves: if set.is_some_and(|set| !set.top_moves.is_empty()) {
            indexed_pokemon_relations(entry, 2)
        } else {
            super::cached_pokemon_references(entry)
                .map(|detail| detail.learned_moves)
                .unwrap_or_default()
        },
    }
}
