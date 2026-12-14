use std::{rc::Rc, sync::LazyLock};

use compost_components::{
    alignment::CrossAxisAlignment,
    boxed::boxed,
    column::column,
    md3::{
        modifier::ModifierExt as _,
        ripple_state::RippleState,
        surface::surface,
        text::{TextOverflow, text},
        text_input::{TextInputController, TextInputValue},
        theme::MaterialTheme,
    },
    modifier::ModifierExt as _,
    row::row,
    spacer::spacer,
};
use compost_foundation::modifier::{ClickableArgs, InteractionState, ModifierExt as _};
use compost_ui::{
    Callback, Color, Dp, KeyboardInput, Modifier, PxPosition, State, compost,
    modifier::{
        CursorModifierExt as _, FocusModifierExt as _, KeyboardInputModifierNode,
        ModifierCapabilityExt as _,
    },
    popup::{PopupPositionInput, PopupPositionPolicy, popup},
    remember, remember_with_key,
    winit::{
        keyboard::{Key, NamedKey},
        window::CursorIcon,
    },
};

use super::{
    DATABASE_ENTRIES, DatabaseEntry, badges, indexed_hidden_ability, indexed_pokemon_relations,
    material_click_args, move_detail_fixture,
};

pub(super) use super::halp_query_terms as query_terms;

fn stat_index(key: &str) -> Option<usize> {
    match key {
        "hp" => Some(0),
        "attack" | "atk" => Some(1),
        "defense" | "def" => Some(2),
        "spatk" | "spa" | "specialattack" => Some(3),
        "spdef" | "spd" | "specialdefense" => Some(4),
        "speed" | "spe" => Some(5),
        "bst" | "total" => Some(6),
        _ => None,
    }
}

pub(super) fn partition_query(query: &str) -> (Vec<String>, String) {
    let (filters, words): (Vec<_>, Vec<_>) = query_terms(query).into_iter().partition(|term| {
        if (term.starts_with('!') && term.len() > 1)
            || matches!(
                term.as_str(),
                "physical"
                    | "special"
                    | "status"
                    | "hidden"
                    | "flinch"
                    | "confusion"
                    | "infatuation"
                    | "attract"
                    | "drowsy"
                    | "trap"
            )
        {
            return true;
        }
        term.split_once(':').is_some_and(|(key, _)| {
            matches!(
                key,
                "type"
                    | "gen"
                    | "stage"
                    | "ability"
                    | "knows"
                    | "by"
                    | "can"
                    | "flag"
                    | "classification"
                    | "range"
                    | "weakto"
                    | "weak"
                    | "resists"
                    | "resist"
                    | "status"
                    | "condition"
                    | "dc"
                    | "class"
                    | "category"
            )
        }) || comparison(term)
            .is_some_and(|(key, _, _)| stat_index(key).is_some() || matches!(key, "pow" | "power"))
    });
    (filters, words.join(" "))
}

fn generation(value: &str) -> Option<i32> {
    value.parse().ok().or_else(|| {
        ["i", "ii", "iii", "iv", "v", "vi", "vii", "viii", "ix"]
            .iter()
            .position(|&generation| generation == value)
            .map(|index| index as i32 + 1)
    })
}

fn comparison(term: &str) -> Option<(&str, fn(&i32, &i32) -> bool, i32)> {
    let offset = term.find(['<', '>', ':'])?;
    let (key, predicate) = term.split_at(offset);
    for (symbol, compare) in [
        (">=", i32::ge as fn(&i32, &i32) -> bool),
        ("<=", i32::le),
        (">", i32::gt),
        ("<", i32::lt),
        (":", i32::eq),
    ] {
        if let Some(value) = predicate
            .strip_prefix(symbol)
            .filter(|value| value.bytes().all(|byte| byte.is_ascii_digit()))
            .and_then(|value| value.parse::<i32>().ok())
        {
            return Some((key, compare, value));
        }
    }
    None
}

fn stat_match(entry: super::DatabaseEntry, term: &str) -> Option<bool> {
    let (key, compare, value) = comparison(term)?;
    let index = stat_index(key)?;
    let actual = entry
        .stats
        .get(index)
        .copied()
        .unwrap_or_else(|| entry.total());
    Some(compare(&i32::from(actual), &value))
}

fn damage_class(term: &str) -> Option<&'static str> {
    let value = match term.split_once(':') {
        Some(("dc" | "class" | "category", value)) => value,
        None if matches!(term, "physical" | "special" | "status") => term,
        _ => return None,
    };
    match value {
        "physical" | "phy" | "phys" => Some("physical"),
        "special" | "spec" | "spcl" => Some("special"),
        "status" | "sta" | "stat" => Some("status"),
        _ => None,
    }
}

fn known_move_flag(value: &str) -> bool {
    move_flag(value).is_some()
}

fn move_flag(value: &str) -> Option<&'static str> {
    Some(match name_key(value).as_str() {
        "contact" => "contact",
        "sound" => "sound",
        "bomb" | "ball" | "bullet" => "bullet",
        "punch" | "punching" => "punch",
        "bite" | "biting" => "bite",
        "pulse" => "pulse",
        "powder" => "powder",
        "dance" | "dancing" => "dance",
        "slice" | "slicing" => "slicing",
        "wind" => "wind",
        _ => return None,
    })
}

fn known_move_range(value: &str) -> bool {
    move_range(value).is_some()
}

fn move_range(value: &str) -> Option<&'static [&'static str]> {
    Some(match name_key(value).as_str() {
        "single" => &["normal", "any", "adjacentFoe"],
        "spread" => &["allAdjacentFoes", "allAdjacent"],
        "allopponents" => &["allAdjacentFoes"],
        "alladjacent" => &["allAdjacent"],
        "self" => &["self"],
        "ally" => &["adjacentAlly", "adjacentAllyOrSelf"],
        "field" => &["all", "allySide", "foeSide", "allyTeam"],
        _ => return None,
    })
}

fn ailment(value: &str) -> Option<&str> {
    Some(match value.trim() {
        "poison" | "psn" | "poisoned" | "toxic" | "tox" => "poison",
        "burn" | "brn" | "burned" => "burn",
        "paralysis" | "par" | "para" | "paralyze" | "paralyzed" | "paralyse" => "paralysis",
        "sleep" | "slp" | "asleep" => "sleep",
        "freeze" | "frz" | "frozen" | "frostbite" => "freeze",
        "confusion" | "confuse" | "confused" | "cfn" => "confusion",
        "infatuation" | "attract" | "infatuated" => "infatuation",
        "trap" | "trapped" | "bound" => "trap",
        "leech-seed" | "leechseed" | "seed" => "leech-seed",
        "" | "none" => return None,
        _ => value,
    })
}

fn query_ailment(term: &str) -> Option<&str> {
    match term.split_once(':') {
        Some(("status" | "condition", value)) => ailment(value),
        None if matches!(
            term,
            "flinch" | "confusion" | "infatuation" | "attract" | "drowsy" | "trap"
        ) =>
        {
            ailment(term)
        }
        _ => None,
    }
}

fn move_stat_name(value: &str) -> Option<(&'static str, bool)> {
    let letters: String = value.chars().filter(|ch| ch.is_alphabetic()).collect();
    Some(match letters.as_str() {
        "atk" | "attack" | "att" => ("attack", true),
        "def" | "defense" | "defence" => ("defense", true),
        "spa" | "spatk" | "spattack" | "specialattack" | "specialatk" => ("special attack", false),
        "spd" | "spdef" | "spdefense" | "specialdefense" | "specialdefence" => {
            ("special defense", false)
        }
        "spe" | "speed" => ("speed", false),
        "acc" | "accuracy" => ("accuracy", false),
        "eva" | "evasion" | "evasiveness" => ("evasion", false),
        _ => return None,
    })
}

fn move_affects_stat(effect: &str, stat: &str, plain_stat: bool, raise: bool) -> bool {
    let effect = effect.to_lowercase();
    let directions = if raise {
        ["rais", "increas", "boost"]
    } else {
        ["lower", "reduc", "decreas"]
    };
    (directions.into_iter().any(|word| effect.contains(word))
        || (!raise && effect.contains("drop")))
        && effect
            .match_indices(stat)
            .any(|(index, _)| !plain_stat || !effect[..index].ends_with("special "))
}

fn entry_slug(entry: DatabaseEntry) -> String {
    if let Some(slug) = super::POKEMON_FORMS
        .slug_by_name
        .get(entry.name)
        .filter(|_| entry.kind == 1)
    {
        return (*slug).to_owned();
    }
    entry.sort_name.to_lowercase().replace(' ', "-")
}

pub(super) fn pokemon_by_query_name(name: &str) -> Option<DatabaseEntry> {
    super::POKEMON_FORMS
        .by_slug
        .get(name.trim().to_lowercase().replace(' ', "-").as_str())
        .copied()
}

#[derive(Clone, Copy)]
struct Evolution {
    stage: u8,
    evolves: bool,
    baby: bool,
}

impl Evolution {
    fn matches(self, stage: &str) -> bool {
        match stage {
            "baby" => self.baby,
            "max" => !self.evolves,
            _ => stage.parse::<u8>() == Ok(self.stage),
        }
    }
}

fn evolution_of(entry: DatabaseEntry) -> Option<Evolution> {
    static FORMS: LazyLock<std::collections::HashMap<&str, Evolution>> = LazyLock::new(|| {
        include_str!("../assets/halp/evolution.tsv")
            .lines()
            .map(|line| {
                let mut fields = line.split('\t');
                let name = fields.next().expect("bundled evolution form");
                let stage = fields
                    .next()
                    .and_then(|n| n.parse().ok())
                    .expect("bundled evolution stage");
                let evolves = fields.next() == Some("true");
                let baby = fields.next() == Some("true");
                (
                    name,
                    Evolution {
                        stage,
                        evolves,
                        baby,
                    },
                )
            })
            .collect()
    });
    FORMS.get(entry.name).copied()
}

fn pokemon_has_reference(pokemon: DatabaseEntry, kind: usize, name: &str) -> bool {
    let key = name_key(name);
    indexed_pokemon_relations(pokemon, kind)
        .into_iter()
        .any(|candidate| name_key(candidate) == key)
}

enum MoveEffect<'a> {
    Stat(&'static str, bool, bool),
    Targets(&'static [&'static str]),
    Flag(&'static str),
    Ailment(&'a str),
}

impl<'a> MoveEffect<'a> {
    fn parse(value: &'a str) -> Option<Self> {
        let value = value.trim();
        if let Some(name) = value.strip_prefix(['+', '-']) {
            let (stat, plain) = move_stat_name(name)?;
            return Some(Self::Stat(stat, plain, value.starts_with('+')));
        }
        move_range(value)
            .map(Self::Targets)
            .or_else(|| move_flag(value).map(Self::Flag))
            .or_else(|| ailment(value).map(Self::Ailment))
    }

    fn matches(&self, entry: DatabaseEntry) -> bool {
        match *self {
            Self::Stat(stat, plain, raise) => move_affects_stat(entry.effect, stat, plain, raise),
            Self::Targets(targets) => move_detail_fixture(entry)
                .and_then(|stats| stats.target)
                .is_some_and(|target| targets.contains(&target)),
            Self::Flag(flag) => move_detail_fixture(entry)
                .is_some_and(|stats| stats.flags.split(',').any(|value| value == flag)),
            Self::Ailment(condition) => {
                move_detail_fixture(entry)
                    .and_then(|stats| stats.ailment)
                    .and_then(ailment)
                    == Some(condition)
            }
        }
    }
}

pub(super) struct ResolvedLearners<'a>(
    std::collections::HashMap<&'a str, std::collections::HashSet<u16>>,
);

impl<'a> ResolvedLearners<'a> {
    pub(super) fn new(terms: &'a [String]) -> Self {
        use std::collections::HashMap;

        static BY_MOVE: LazyLock<HashMap<String, Vec<u16>>> = LazyLock::new(|| {
            let mut index = HashMap::<_, Vec<_>>::new();
            for line in include_str!("../assets/halp/learnsets.tsv").lines() {
                let (sid, moves) = line.split_once('\t').expect("bundled species learnset");
                let sid = sid.parse().expect("bundled species number");
                for name in moves.split('|').filter(|name| !name.is_empty()) {
                    index.entry(name_key(name)).or_default().push(sid);
                }
            }
            index
        });
        let mut learners = HashMap::new();
        for term in terms {
            let term = term.strip_prefix('!').unwrap_or(term);
            if learners.contains_key(term) {
                continue;
            }
            let ids = if let Some(value) = term.strip_prefix("knows:") {
                BY_MOVE
                    .get(&name_key(value))
                    .into_iter()
                    .flatten()
                    .copied()
                    .collect()
            } else if let Some(effect) = term.strip_prefix("can:").and_then(MoveEffect::parse) {
                DATABASE_ENTRIES
                    .iter()
                    .copied()
                    .filter(|entry| entry.kind == 2 && effect.matches(*entry))
                    .filter_map(|entry| BY_MOVE.get(&name_key(entry.name)))
                    .flatten()
                    .copied()
                    .collect()
            } else {
                continue;
            };
            learners.insert(term, ids);
        }
        Self(learners)
    }
}

pub(super) fn entry_matches_terms(
    entry: DatabaseEntry,
    terms: &[String],
    category: usize,
    learners: &ResolvedLearners<'_>,
) -> bool {
    if terms.is_empty() {
        return true;
    }
    let move_stats = move_detail_fixture(entry);
    let valid_stage = |value: &str| matches!(value, "1" | "2" | "3" | "baby" | "max");
    let mut stages = terms
        .iter()
        .filter_map(|term| term.strip_prefix("stage:"))
        .filter(|value| valid_stage(value))
        .peekable();
    if stages.peek().is_some()
        && (entry.kind != 1
            || !evolution_of(entry).is_some_and(|evo| stages.any(|stage| evo.matches(stage))))
    {
        return false;
    }
    let main_by = terms.iter().rev().find_map(|term| term.strip_prefix("by:"));
    let entry_matches_type = |value: &str| {
        entry
            .affinity
            .split('/')
            .any(|kind| kind.eq_ignore_ascii_case(value))
    };
    if entry.kind == 2 {
        let mut types = terms
            .iter()
            .filter_map(|term| term.strip_prefix("type:"))
            .filter(|value| {
                badges::TYPES
                    .iter()
                    .any(|kind| kind.eq_ignore_ascii_case(value))
            })
            .peekable();
        if types.peek().is_some() && !types.any(entry_matches_type) {
            return false;
        }
    }
    let mut positive_generations = terms
        .iter()
        .filter_map(|term| term.strip_prefix("gen:").and_then(generation))
        .peekable();
    if positive_generations.peek().is_some()
        && (entry.kind != 1
            || !positive_generations
                .any(|generation| i32::try_from(entry.generation) == Ok(generation)))
    {
        return false;
    }
    let mut positive_classes = terms
        .iter()
        .filter_map(|term| damage_class(term))
        .peekable();
    if positive_classes.peek().is_some()
        && (entry.kind == 3
            || (entry.kind == 2 && !positive_classes.any(|class| entry.damage_class == class)))
    {
        return false;
    }
    let mut positive_ailments = terms
        .iter()
        .filter_map(|term| query_ailment(term))
        .peekable();
    if positive_ailments.peek().is_some()
        && (entry.kind == 3
            || (entry.kind == 2
                && !move_stats
                    .and_then(|stats| stats.ailment)
                    .and_then(ailment)
                    .is_some_and(|condition| positive_ailments.any(|value| value == condition))))
    {
        return false;
    }
    terms.iter().all(|term| {
        let (negated, term) = term
            .strip_prefix('!')
            .map_or((false, term.as_str()), |term| (true, term));
        let (key, value) = term.split_once(':').unwrap_or(("", term));
        let on_pokemon = |matched| (entry.kind == 1, entry.kind == 1 && matched);
        let on_move = |matched| {
            (
                entry.kind == 2,
                entry.kind == 1 || (entry.kind == 2 && matched),
            )
        };
        if let Some(matched) = stat_match(entry, term) {
            return entry.kind == 1 && (matched != negated);
        }
        if let Some(class) = damage_class(term) {
            return !negated || entry.kind == 1 || (entry.kind == 2 && entry.damage_class != class);
        }
        if let Some((key, compare, value)) = comparison(term)
            && matches!(key, "power" | "pow")
        {
            let matched = move_stats
                .and_then(|stats| stats.power)
                .is_some_and(|power| compare(&i32::from(power), &value));
            return entry.kind == 2 && (matched != negated);
        }
        let (tests_entry, matched) = match key {
            "type" | "weakto" | "weak" | "resists" | "resist"
                if !badges::TYPES
                    .iter()
                    .any(|kind| kind.eq_ignore_ascii_case(value)) =>
            {
                return true;
            }
            "type" => (
                entry.kind != 3,
                entry.kind != 3 && (entry.kind == 2 && !negated || entry_matches_type(value)),
            ),
            "gen" if !negated => return true,
            "gen" if generation(value).is_none() => return true,
            "gen" => on_pokemon(
                generation(value)
                    .is_some_and(|generation| i32::try_from(entry.generation) == Ok(generation)),
            ),
            "weakto" | "weak" | "resists" | "resist" => {
                let [quad, double, half, quarter, immune] =
                    badges::defensive_matchups(entry.affinity);
                let buckets = if matches!(key, "weakto" | "weak") {
                    [quad, double]
                } else {
                    [half, [quarter, immune].concat()]
                };
                on_pokemon(
                    buckets
                        .iter()
                        .flatten()
                        .any(|kind| kind.eq_ignore_ascii_case(value)),
                )
            }
            "dc" | "class" | "category" => return true,
            "stage" if !negated || !valid_stage(value) => return true,
            "status" | "condition" if matches!(value.trim(), "" | "none") => return true,
            "flag" | "classification" if !known_move_flag(value) => return true,
            "range" if !known_move_range(value) => return true,
            _ if term == "hidden" => (
                entry.kind == 3,
                entry.kind == 1 || (entry.kind == 3 && indexed_hidden_ability(entry.name)),
            ),
            "ability" => on_pokemon(entry.kind == 1 && pokemon_has_reference(entry, 3, value)),
            "knows" | "can" => {
                let Some(ids) = learners.0.get(term) else {
                    return true;
                };
                on_pokemon(ids.contains(&entry.id))
            }
            "stage" => on_pokemon(evolution_of(entry).is_some_and(|evo| evo.matches(value))),
            "flag" | "classification" => (
                entry.kind == 2,
                move_stats.is_some_and(|stats| {
                    move_flag(value)
                        .is_some_and(|flag| stats.flags.split(',').any(|value| value == flag))
                }),
            ),
            "range" => (
                entry.kind == 2,
                move_stats
                    .and_then(|stats| stats.target)
                    .is_some_and(|target| {
                        move_range(value).is_some_and(|range| range.contains(&target))
                    }),
            ),
            _ if let Some(condition) = query_ailment(term) => {
                if !negated {
                    return true;
                }
                on_move(
                    move_stats.and_then(|stats| stats.ailment).and_then(ailment) == Some(condition),
                )
            }
            "by" if !negated && main_by != Some(value) => return true,
            "by" => (
                entry.kind != 1,
                entry.kind == 1
                    || (negated || category == entry.kind)
                        && pokemon_by_query_name(value).is_some_and(|pokemon| {
                            pokemon_has_reference(pokemon, entry.kind, entry.name)
                        }),
            ),
            _ if negated => return !entry.name.to_lowercase().contains(term),
            _ => {
                return entry.name.to_lowercase().contains(term)
                    || entry.affinity.to_lowercase().contains(term);
            }
        };
        if negated && tests_entry {
            !matched
        } else {
            matched
        }
    })
}

#[derive(Clone, PartialEq)]
struct Suggestion {
    label: String,
    replacement: String,
    kind: &'static str,
    value_next: bool,
}

fn token_start(query: &str, cursor: usize) -> usize {
    let mut quoted = false;
    let mut start = 0;
    for (index, ch) in query[..cursor].char_indices() {
        if ch == '"' {
            quoted = !quoted;
        } else if ch.is_whitespace() && !quoted {
            start = index + ch.len_utf8();
        }
    }
    start
}

fn suggestions(query: &str, cursor: usize) -> Vec<Suggestion> {
    const TAGS: [&str; 14] = [
        "type:",
        "gen:",
        "stage:",
        "ability:",
        "knows:",
        "by:",
        "can:",
        "status:",
        "weakto:",
        "resists:",
        "dc:",
        "flag:",
        "classification:",
        "range:",
    ];
    const STATS: [(&str, &str); 17] = [
        ("hp", "hp"),
        ("atk", "attack"),
        ("attack", "attack"),
        ("def", "defense"),
        ("defense", "defense"),
        ("spa", "spatk"),
        ("spatk", "spatk"),
        ("specialattack", "spatk"),
        ("spd", "spdef"),
        ("spdef", "spdef"),
        ("specialdefense", "spdef"),
        ("spe", "speed"),
        ("speed", "speed"),
        ("bst", "bst"),
        ("total", "bst"),
        ("pow", "power"),
        ("power", "power"),
    ];
    const DAMAGE: [&str; 3] = ["physical", "special", "status"];
    const FLAGS: [&str; 10] = [
        "contact", "sound", "bomb", "punch", "bite", "pulse", "powder", "dance", "slicing", "wind",
    ];
    const AILMENTS: [(&str, &str); 18] = [
        ("burn", "burn"),
        ("burned", "burn"),
        ("brn", "burn"),
        ("poison", "poison"),
        ("toxic", "poison"),
        ("psn", "poison"),
        ("paralysis", "paralysis"),
        ("paralyze", "paralysis"),
        ("para", "paralysis"),
        ("sleep", "sleep"),
        ("asleep", "sleep"),
        ("slp", "sleep"),
        ("freeze", "freeze"),
        ("frozen", "freeze"),
        ("frostbite", "freeze"),
        ("confusion", "confuse"),
        ("confuse", "confuse"),
        ("flinch", "flinch"),
    ];
    let cursor = query.floor_char_boundary(cursor.min(query.len()));
    let token = &query[token_start(query, cursor)..cursor];
    let (negation, token) = token
        .strip_prefix('!')
        .map_or(("", token), |term| ("!", term));
    if token.trim().is_empty() {
        return Vec::new();
    }
    let token = token.to_lowercase();
    let mut result = Vec::new();
    let mut offer = |label: String, replacement: String, kind, value_next| {
        let replacement = format!("{negation}{replacement}");
        if result.len() < 8
            && !result
                .iter()
                .any(|entry: &Suggestion| entry.replacement == replacement)
        {
            result.push(Suggestion {
                label: format!("{negation}{label}"),
                replacement,
                kind,
                value_next,
            });
        }
    };
    if let Some((tag, value)) = token.split_once(':') {
        let value = value.strip_prefix('"').unwrap_or(value);
        let mut offer_values = |values: &[&str], kind| {
            for item in values
                .iter()
                .filter(|item| item.to_lowercase().starts_with(value))
            {
                offer(
                    format!("{tag}:{item}"),
                    format!("{tag}:{}", item.to_lowercase()),
                    kind,
                    false,
                );
            }
        };
        match tag {
            "type" | "weakto" | "weak" | "resists" | "resist" => {
                offer_values(&badges::TYPES, "type")
            }
            "gen" => offer_values(&["1", "2", "3", "4", "5", "6", "7", "8", "9"], "gen"),
            "stage" => offer_values(&["1", "2", "3", "baby", "max"], "stage"),
            "dc" | "class" | "category" => offer_values(&DAMAGE, "class"),
            "flag" | "classification" => offer_values(&FLAGS, "flag"),
            "range" => offer_values(&["single", "spread", "self", "ally", "field"], "range"),
            "status" | "condition" | "can" => {
                for (alias, canonical) in AILMENTS {
                    if alias.starts_with(value) {
                        let term = format!("{tag}:{canonical}");
                        offer(
                            term.clone(),
                            term,
                            if tag == "can" { "can" } else { "status" },
                            false,
                        );
                    }
                }
                if tag == "can" {
                    for term in [
                        "-atk", "-def", "-spa", "-spd", "-spe", "+atk", "+def", "+spa", "+spd",
                        "+spe", "contact", "sound", "bomb", "punch", "bite", "pulse", "powder",
                        "dance", "slice", "wind", "spread",
                    ]
                    .into_iter()
                    .filter(|term| term.starts_with(value))
                    {
                        let term = format!("can:{term}");
                        offer(term.clone(), term, "can", false);
                    }
                }
            }
            "ability" | "knows" | "by" => {
                let (kind, tag_label) = match tag {
                    "ability" => (3, "ability"),
                    "knows" => (2, "move"),
                    _ => (1, "Pokémon"),
                };
                for entry in matching_entries(kind, value) {
                    offer(
                        format!("{tag}:{}", entry.name),
                        format!("{tag}:{}", entry_slug(entry)),
                        tag_label,
                        false,
                    );
                }
            }
            _ => {}
        }
    } else {
        for key in TAGS.into_iter().filter(|key| key.starts_with(&token)) {
            offer(key.into(), key.into(), "tag", true);
        }
        for (alias, stat) in STATS {
            if alias.starts_with(&token) {
                let term = format!("{stat}>=");
                offer(term.clone(), term, "stat", true);
            }
        }
        for item in DAMAGE
            .into_iter()
            .chain(["hidden"])
            .filter(|item| item.starts_with(&token))
        {
            offer(item.into(), item.into(), "filter", false);
        }
        for entry in matching_entries(1, &token) {
            let replacement = if entry.name.contains(' ') {
                format!("\"{}\"", entry.name)
            } else {
                entry.name.to_owned()
            };
            offer(entry.name.into(), replacement, "Pokémon", false);
        }
    }
    result
}

pub(super) fn name_key(value: &str) -> String {
    value
        .chars()
        .flat_map(char::to_lowercase)
        .filter(|ch| ch.is_alphanumeric())
        .collect()
}

fn matching_entries(kind: usize, prefix: &str) -> impl Iterator<Item = super::DatabaseEntry> {
    static PREFIX_INDEX: LazyLock<[Vec<(String, super::DatabaseEntry)>; 3]> = LazyLock::new(|| {
        std::array::from_fn(|index| {
            let mut entries: Vec<_> = DATABASE_ENTRIES
                .iter()
                .copied()
                .filter(|entry| entry.kind == index + 1 && entry.has_dex_metadata)
                .map(|entry| (name_key(entry.name), entry))
                .collect();
            if index == 0 {
                entries.sort_by_key(|(_, entry)| entry.sort_name);
            } else {
                entries
                    .sort_by_cached_key(|(_, entry)| entry.name.to_lowercase().replace(' ', "-"));
            }
            entries
        })
    });
    let prefix = name_key(prefix);
    PREFIX_INDEX[kind - 1]
        .iter()
        .filter(move |(key, _)| key.starts_with(&prefix))
        .map(|(_, entry)| *entry)
        .take(8)
}

fn apply_suggestion(value: State<TextInputValue>, query: State<String>, suggestion: &Suggestion) {
    let current = value.get();
    let original = current.text;
    let cursor = original.floor_char_boundary(current.caret.min(original.len()));
    let start = token_start(&original, cursor);
    let prefix = format!(
        "{}{}{}",
        &original[..start],
        suggestion.replacement,
        if suggestion.value_next { "" } else { " " },
    );
    let complete = format!("{prefix}{}", &original[cursor..]);
    query.set_if_changed(complete.clone());
    value.set(TextInputValue {
        text: complete,
        anchor: prefix.len(),
        caret: prefix.len(),
        composition: None,
    });
}

#[derive(Clone)]
struct SuggestionKeys {
    value: State<TextInputValue>,
    query: State<String>,
    controller: State<TextInputController>,
    selected: State<usize>,
    dismissed: State<bool>,
    suggestions: Rc<[Suggestion]>,
}

impl KeyboardInputModifierNode for SuggestionKeys {
    fn on_keyboard_input(&self, input: KeyboardInput<'_>) {
        input.keyboard_events.retain(|event| {
            if !event.state.is_pressed()
                || self.dismissed.get()
                || !self.controller.with(TextInputController::is_focused)
            {
                return true;
            }
            let last = self.suggestions.len() - 1;
            match event.logical_key {
                Key::Named(NamedKey::ArrowDown) => {
                    self.selected.with_mut(|i| *i = (*i + 1).min(last))
                }
                Key::Named(NamedKey::ArrowUp) => {
                    self.selected.with_mut(|i| *i = i.saturating_sub(1))
                }
                Key::Named(NamedKey::Enter | NamedKey::Tab) => {
                    apply_suggestion(
                        self.value,
                        self.query,
                        &self.suggestions[self.selected.get().min(last)],
                    );
                }
                Key::Named(NamedKey::Escape) => self.dismissed.set(true),
                _ => return true,
            }
            false
        });
    }
}

#[derive(Clone, PartialEq)]
struct BelowSearchField;

impl PopupPositionPolicy for BelowSearchField {
    fn position(&self, input: &PopupPositionInput) -> PxPosition {
        let bounds = input.anchor.window_bounds();
        PxPosition::from_f32_xy(bounds.x, bounds.y + bounds.height + 4.0)
    }
}

#[compost]
pub(super) fn database_search_field(
    value: State<TextInputValue>,
    query: State<String>,
    modifier: Option<Modifier>,
    controller: Option<State<TextInputController>>,
) {
    suggesting_search_field(value, query, SearchDomain::Database)
        .modifier_optional(modifier)
        .controller_optional(controller);
}

#[compost]
pub(super) fn team_search_field(
    value: State<TextInputValue>,
    query: State<String>,
    controller: Option<State<TextInputController>>,
) {
    suggesting_search_field(value, query, SearchDomain::Teams).controller_optional(controller);
}

#[derive(Clone, Copy, Hash, PartialEq)]
enum SearchDomain {
    Database,
    Teams,
}

fn team_suggestions(query: &str, cursor: usize) -> Vec<Suggestion> {
    let cursor = query.floor_char_boundary(cursor.min(query.len()));
    let token = &query[token_start(query, cursor)..cursor];
    let (negation, token) = token
        .strip_prefix('!')
        .map_or(("", token), |term| ("!", term));
    if token.trim().is_empty() {
        return Vec::new();
    }

    let token = token.to_lowercase();
    let suggestion = |label: &str, replacement: &str, kind, value_next| Suggestion {
        label: format!("{negation}{label}"),
        replacement: format!("{negation}{replacement}"),
        kind,
        value_next,
    };
    if let Some(tier) = token.strip_prefix("tournament:") {
        return ["worlds", "international", "national", "regional", "other"]
            .into_iter()
            .filter(|option| option.starts_with(tier))
            .map(|option| {
                let value = format!("tournament:{option}");
                suggestion(&value, &value, "event", false)
            })
            .collect();
    }
    if token.contains([':', '<', '>', '=']) {
        return Vec::new();
    }

    let keys = [
        "elo>=",
        "wr>=",
        "matches>=",
        "tournament:",
        "after:",
        "before:",
    ]
    .into_iter()
    .filter(|key| key.starts_with(&token))
    .map(|key| suggestion(key, key, "filter", true));
    keys.chain(matching_entries(1, &token).map(|entry| {
        let name = entry.name;
        let replacement = if name.contains(' ') {
            format!("\"{name}\"")
        } else {
            name.to_owned()
        };
        suggestion(name, &replacement, "Pokémon", false)
    }))
    .take(8)
    .collect()
}

#[compost]
fn suggesting_search_field(
    value: State<TextInputValue>,
    query: State<String>,
    domain: SearchDomain,
    modifier: Option<Modifier>,
    controller: Option<State<TextInputController>>,
) {
    let style = compost_ui::use_context::<MaterialTheme>()
        .expect("Poké Material theme")
        .with(|theme| theme.typography.body_medium);
    let controller = match controller {
        Some(controller) => controller,
        None => remember(|| TextInputController::new(style.font_size, style.line_height)),
    };
    let selected = remember(|| 0_usize);
    let dismissed = remember(|| false);
    let width = remember(|| Dp::ZERO);
    let current = value.get();
    let text = current.text;
    compost_ui::launch(text.clone(), async move {
        selected.set(0);
        dismissed.set(false);
    });
    let focused = controller.with(TextInputController::is_focused);
    let cursor = text.floor_char_boundary(current.caret.min(text.len()));
    let is_dismissed = dismissed.get();
    let visible = remember_with_key(
        (&text, cursor, focused, is_dismissed, domain),
        || -> Rc<[Suggestion]> {
            if !focused || is_dismissed {
                return Rc::from([]);
            }
            match domain {
                SearchDomain::Database => suggestions(&text, cursor).into(),
                SearchDomain::Teams => team_suggestions(&text, cursor).into(),
            }
        },
    )
    .get();
    let frame = modifier
        .unwrap_or_default()
        .fill_max_width()
        .on_content_layout_coordinates(move |coords: compost_ui::LayoutCoordinates| {
            let new_width = Dp::from(coords.local_size.width);
            if width.get() != new_width {
                width.set(new_width);
            }
        });
    let search_modifier = if visible.is_empty() {
        Modifier::new()
    } else {
        Modifier::new().push_keyboard_preview_input(SuggestionKeys {
            value,
            query,
            controller,
            selected,
            dismissed,
            suggestions: visible.clone(),
        })
    };
    let accent = compost_ui::use_context::<MaterialTheme>()
        .expect("Poké Material theme")
        .with(|theme| theme.color_scheme.primary);
    let placeholder = match domain {
        SearchDomain::Database => {
            "Search… (type:poison, spe>=100, knows:\"flare blitz\", can:brn, flag:sound, range:spread, status:slp)"
        }
        SearchDomain::Teams => {
            "Search… (charizard garchomp, elo>=1800, wr>50, matches>=10, tournament:regional, after:2026-01-01)"
        }
    };
    boxed().modifier(frame).children(move || {
        compost_compose_lib::search_field(value, placeholder)
            .accent(accent)
            .controller(controller)
            .on_value_change(move |next: TextInputValue| {
                query.set_if_changed(next.text);
            })
            .modifier(search_modifier.clone());

        if !visible.is_empty() {
            let visible = visible.clone();
            popup(BelowSearchField)
                .preserve_focus_on_pointer_press(true)
                .dismiss_on_escape(false)
                .dismiss_on_back(false)
                .on_dismiss_request(move || dismissed.set(true))
                .child(move || {
                    let scheme = compost_ui::use_context::<MaterialTheme>()
                        .expect("Poké Material theme")
                        .with(|theme| theme.color_scheme.clone());
                    surface()
                        .shape(badges::rounded(8.0))
                        .style(scheme.surface.into())
                        .clip_content(true)
                        .elevation(Dp(8.0))
                        .tonal_elevation(Dp(2.0))
                        .modifier(Modifier::new().width(width.get()))
                        .child({
                            let visible = visible.clone();
                            move || {
                                column().children({
                                    let visible = visible.clone();
                                    move || {
                                        for (index, suggestion) in visible.iter().enumerate() {
                                            search_suggestion_row(
                                                suggestion.clone(),
                                                index == selected.get().min(visible.len() - 1),
                                            )
                                            .on_pick({
                                                let suggestion = suggestion.clone();
                                                move || {
                                                    apply_suggestion(value, query, &suggestion);
                                                }
                                            });
                                        }
                                    }
                                });
                            }
                        });
                });
        }
    });
}

#[compost]
fn search_suggestion_row(suggestion: Suggestion, selected: bool, on_pick: Option<Callback>) {
    let theme = compost_ui::use_context::<MaterialTheme>()
        .expect("Poké Material theme")
        .get();
    let scheme = theme.color_scheme;
    let interaction = remember(InteractionState::new);
    let ripple = remember(RippleState::new);
    let color = if selected {
        scheme.on_secondary_container
    } else {
        scheme.on_surface
    };
    let mut style = theme.typography.body_medium;
    style.font_weight = if selected { 600 } else { 400 };
    let frame = Modifier::new()
        .fill_max_width()
        .background(if selected {
            scheme.secondary_container
        } else {
            Color::TRANSPARENT
        })
        .clickable(ClickableArgs {
            label: Some(suggestion.label.clone()),
            focus_properties: Some(
                compost_ui::FocusProperties::new()
                    .can_focus(false)
                    .can_request_focus(false),
            ),
            ..material_click_args(on_pick.unwrap_or_else(Callback::noop), interaction, ripple)
        })
        .ripple_indication(interaction, ripple, scheme.on_surface)
        .hover_cursor_icon(CursorIcon::Pointer)
        .padding_symmetric(Dp(10.0), Dp(6.0));
    row()
        .modifier(frame)
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .children(move || {
            text(suggestion.label.clone())
                .max_lines(1)
                .overflow(TextOverflow::Ellipsis)
                .style(style.clone())
                .color(color)
                .modifier(Modifier::new().weight(1.0));
            spacer().modifier(Modifier::new().width(Dp(8.0)));
            text(suggestion.kind)
                .style(theme.typography.label_small.clone())
                .color(scheme.on_surface_variant);
        });
}

#[cfg(test)]
mod tests {
    use compost_ui::{
        MOUSE_POINTER_ID, PressKeyEventType, PxPosition,
        accesskit::{Action, Node, NodeId, Role, Toggled},
        testing::UiTest,
        winit::keyboard::NamedKey,
    };

    fn database_editor(ui: &UiTest<'_>) -> (NodeId, Node) {
        ui.accessibility_snapshot()
            .expect("published Database accessibility")
            .nodes
            .into_iter()
            .find(|(_, node)| node.role() == Role::TextInput && !node.is_hidden())
            .expect("placed Database editor")
    }

    #[test]
    fn form_suggestions_insert_the_species_key_and_keep_the_display_label() {
        for (prefix, label, key) in [
            (
                "by:megacharizardx",
                "by:Mega Charizard X",
                "by:charizard-mega-x",
            ),
            (
                "by:galarianfarfetch",
                "by:Galarian Farfetchd",
                "by:farfetchd-galar",
            ),
        ] {
            let result = super::suggestions(prefix, prefix.len());
            let result = result.iter().find(|result| result.label == label).unwrap();
            assert_eq!(result.replacement, key);
            assert_eq!(
                super::pokemon_by_query_name(&key[3..]).unwrap().name,
                &label[3..]
            );
        }
    }

    #[test]
    fn search_index_and_pokedex_table_use_their_respective_records() {
        let selection = compost_compose_lib::FilterSelection::default();
        let results = |query, category, table| {
            super::super::database_results(
                query,
                category,
                table,
                &selection,
                &selection,
                &Default::default(),
            )
        };
        let shows_frillish = |table| {
            results("Frillish", 1, table)
                .iter()
                .any(|entry| entry.name == "Frillish")
        };
        assert!(shows_frillish(true));
        assert!(!shows_frillish(false));
        assert!(
            results("Nihil Light", 2, false)
                .iter()
                .any(|entry| entry.name == "Nihil Light")
        );
        assert!(
            !results("pow>0 Nihil Light", 2, false)
                .iter()
                .any(|entry| entry.name == "Nihil Light")
        );
        assert!(super::matching_entries(2, "nihillight").next().is_none());
        assert_eq!(
            super::matching_entries(3, "auraguard").next().unwrap().name,
            "Aura Guard"
        );
    }

    #[test]
    fn database_stage_filters_combine_alternatives_and_exclude_matching_species() {
        let matches = |kind, name, query| {
            let entry = super::super::find_entry(kind, name).unwrap();
            let (terms, _) = super::partition_query(query);
            super::entry_matches_terms(entry, &terms, 0, &super::ResolvedLearners::new(&terms))
        };
        assert!(matches(1, "Pichu", "stage:1 stage:2"));
        assert!(matches(1, "Pikachu", "stage:1 stage:2"));
        assert!(!matches(1, "Raichu", "stage:1 stage:2"));
        assert!(matches(1, "Pichu", "stage:baby !stage:max"));
        assert!(!matches(1, "Pikachu", "stage:baby"));
        assert!(matches(1, "Raichu", "stage:max !stage:baby"));
        assert!(!matches(2, "Blizzard", "!stage:baby"));
    }

    #[test]
    fn a_mega_form_uses_its_own_number_and_regulations_and_can_learn_base_moves() {
        let mega = super::super::find_entry(1, "Mega Abomasnow").unwrap();
        let base = super::super::find_entry(1, "Abomasnow").unwrap();
        assert_eq!(base.dex_number, 460);
        assert_eq!(mega.dex_number, 10060);
        assert!(base.allowed_in_format("Reg H", &[460]));
        assert!(!mega.allowed_in_format("Reg H", &[460]));
        assert!(mega.allowed_in_format("M-A", &[460]));
        let references = super::super::pokemon_detail_fixture(mega)
            .unwrap()
            .references
            .unwrap();
        assert!(references.learned_moves.contains(&"Blizzard"));
        assert_eq!(
            references.abilities,
            &[("Snow Warning", false, Some(100.0))]
        );
        assert_eq!(
            references.top_moves.first(),
            Some(&("Blizzard", 94.77053777720747))
        );
        assert_eq!(base.usage_pct(), Some(0.43601999999999996));
        let z_form = super::super::find_entry(1, "Mega Absol Z").unwrap();
        assert!(!z_form.allowed_in_format("M-B", &[359]));
        assert!(z_form.allowed_in_format("M-C", &[359]));
        let dragonite = super::super::find_entry(1, "Mega Dragonite").unwrap();
        assert!(dragonite.allowed_in_format("M-A", &[149]));
        let golisopod = super::super::find_entry(1, "Mega Golisopod").unwrap();
        assert!(!golisopod.allowed_in_format("M-B", &[768]));
        assert!(golisopod.allowed_in_format("M-C", &[768]));
    }

    #[test]
    fn filtering_then_opening_a_move_displays_its_stats_range_and_classification() {
        let mut ui = UiTest::new()
            .viewport(1186, 762)
            .auto_advance(false)
            .content(super::super::poke_window);
        ui.frames(2);
        let (search, _) = database_editor(&ui);
        assert!(ui.accessibility_action(search, Action::Focus));
        ui.inject_text("range:spread flag:wind heat wave");
        ui.frames(2);
        ui.advance(std::time::Duration::from_millis(210));
        ui.frames(2);
        let result = center(&ui, "Heat Wave");
        ui.click_at(result);
        ui.frames(3);
        for label in [
            "Power",
            "95",
            "90%",
            "PP",
            "10",
            "Range",
            "All Opponents",
            "Wind",
        ] {
            assert!(has_text(&ui, label), "missing move detail {label}");
        }
        assert!(!has_text(&ui, "Priority"));
        ui.press_key(NamedKey::Escape);
        ui.frames(2);
        assert!(has_text(&ui, "All Opponents"));
        assert_ne!(ui.inspect_accessibility().unwrap().focus(), search);
    }

    #[test]
    fn mini_move_stats_render_signed_priority_and_hide_absent_range_and_flags() {
        use super::super::{DatabaseEntry, MoveDetailStats, material_theme, move_mini, poke_theme};
        let fixture = MoveDetailStats {
            accuracy: Some(95),
            pp: Some(8),
            priority: -2,
            target: Some("scripted"),
            flags: "unknown",
            ..Default::default()
        };
        let mut ui = UiTest::new().viewport(480, 360).content(move || {
            material_theme().theme(poke_theme).child(move || {
                super::super::column().children(move || {
                    move_mini(DatabaseEntry::reference(2, "Example Move")).stats(fixture);
                });
            });
        });
        ui.frames(2);
        for value in [
            "Example Move",
            "Power",
            "—",
            "Accuracy",
            "95%",
            "PP",
            "8",
            "Priority",
            "-2",
        ] {
            assert!(has_text(&ui, value), "missing move tooltip {value}");
        }
        assert!(!has_text(&ui, "Range"));
        assert!(!has_text(&ui, "unknown"));
    }

    #[test]
    fn usage_headlines_format_small_percentages_seasons_and_regulations() {
        use super::super::{
            column, database_usage_headline, material_theme, poke_theme, usage_percent,
        };
        let mut ui = UiTest::new().viewport(480, 360).content(|| {
            material_theme().theme(poke_theme).child(|| {
                column().children(|| {
                    database_usage_headline(0.01, "gen9championsvgcregmc", "2026-09");
                    database_usage_headline(12.25, "Custom", "2026-10");
                    usage_percent(50.5);
                });
            });
        });
        ui.frames(2);
        for value in [
            "<0.1% usage · Reg M-C 2026-09",
            "12.3% usage · Custom 2026-10",
            "51%",
        ] {
            assert!(has_text(&ui, value), "missing usage label {value}");
        }
    }

    #[test]
    fn suggestions_fit_the_search_content_inside_its_end_padding() {
        use super::super::{column, material_theme, poke_theme};
        use compost_components::md3::text_input::TextInputValue;
        use compost_foundation::modifier::ModifierExt as _;
        use compost_ui::{Dp, Insets, Modifier};

        let view = UiTest::new().viewport(480, 360).auto_advance(false);
        let value = view.state(TextInputValue::default());
        let query = view.state(String::new());
        let mut ui = view.content(move || {
            material_theme().theme(poke_theme).child(move || {
                column()
                    .modifier(Modifier::new().fill_max_size())
                    .children(move || {
                        super::suggesting_search_field(value, query, super::SearchDomain::Database)
                            .modifier(Modifier::new().width(Dp(300.0)).padding(Insets::new(
                                Dp::ZERO,
                                Dp::ZERO,
                                Dp(12.0),
                                Dp::ZERO,
                            )));
                    });
            });
        });
        ui.frames(2);
        let (search, _) = database_editor(&ui);
        assert!(ui.accessibility_action(search, Action::Focus));
        ui.inject_text("typ");
        ui.frames(3);
        let snapshot = ui.inspect_accessibility().unwrap();
        let (_, row) = snapshot
            .reading_order()
            .find(|(_, node)| node.role() == Role::Button && node.label() == Some("type:"))
            .unwrap();
        let bounds = row.bounds().unwrap();
        assert_eq!(bounds.x1 - bounds.x0, 288.0);
    }

    #[test]
    fn database_accepts_suggestions_then_clears_and_restores_focus_at_window_level() {
        let mut ui = UiTest::new()
            .viewport(1186, 762)
            .auto_advance(false)
            .content(super::super::poke_window);
        ui.frames(2);
        let (search, _) = database_editor(&ui);
        assert!(ui.accessibility_action(search, Action::Focus));
        ui.inject_text("typ");
        ui.frames(2);
        ui.on_node_matching("Type filter suggestion", |node| {
            node.role() == Role::Button && node.label() == Some("type:")
        })
        .assert_exists();
        ui.press_key(NamedKey::Tab);
        ui.frames(2);
        ui.on_node_matching("Focused database search", |node| {
            node.role() == Role::TextInput && node.value() == Some("type:")
        })
        .assert_focused();
        ui.on_node_matching("First type suggestion", |node| {
            node.role() == Role::Button && node.label() == Some("type:Normal")
        })
        .assert_exists();
        ui.press_key(NamedKey::Escape);
        ui.frames(2);
        let snapshot = ui.inspect_accessibility().expect("database accessibility");
        assert!(!snapshot.reading_order().any(|(_, node)| {
            !node.is_hidden() && node.role() == Role::Button && node.label() == Some("type:Normal")
        }));
        let (search, node) = database_editor(&ui);
        assert_eq!(node.value(), Some("type:"));
        assert_ne!(snapshot.focus(), search);

        assert!(ui.accessibility_action(search, Action::Focus));
        ui.frames(2);
        ui.on_node_matching("Refocused database search", |node| {
            node.role() == Role::TextInput && node.value() == Some("type:")
        })
        .assert_focused();
        ui.on_node_matching("Type suggestions after refocus", |node| {
            node.role() == Role::Button && node.label() == Some("type:Normal")
        })
        .assert_exists();
    }

    #[test]
    fn database_suggestion_press_keeps_the_editor_focused_through_release() {
        let mut ui = UiTest::new()
            .viewport(1186, 762)
            .auto_advance(false)
            .content(super::super::poke_window);
        ui.frames(2);
        let (search, _) = database_editor(&ui);
        assert!(ui.accessibility_action(search, Action::Focus));
        ui.inject_text("typ");
        ui.frames(2);

        let (_, suggestion) = ui.accessibility_node("type:");
        let bounds = suggestion.bounds().expect("suggestion bounds");
        let center = PxPosition::from_f32_xy(
            ((bounds.x0 + bounds.x1) / 2.0) as f32,
            ((bounds.y0 + bounds.y1) / 2.0) as f32,
        );
        ui.pointer_press(MOUSE_POINTER_ID, center, PressKeyEventType::Left);
        ui.frame();
        ui.on_node_matching("Focused database search", |node| {
            node.role() == Role::TextInput && node.value() == Some("typ")
        })
        .assert_focused();
        ui.pointer_release(MOUSE_POINTER_ID, center, PressKeyEventType::Left);
        ui.frames(2);
        ui.on_node_matching("Focused database search", |node| {
            node.role() == Role::TextInput && node.value() == Some("type:")
        })
        .assert_focused();

        let outside = PxPosition::from_f32_xy(2.0, 2.0);
        ui.pointer_press(MOUSE_POINTER_ID, outside, PressKeyEventType::Left);
        ui.frame();
        let snapshot = ui.inspect_accessibility().expect("database accessibility");
        assert!(!snapshot.reading_order().any(|(_, node)| {
            !node.is_hidden() && node.role() == Role::Button && node.label() == Some("type:Normal")
        }));
        assert_ne!(snapshot.focus(), search);
    }

    fn has_text(ui: &UiTest<'_>, expected: &str) -> bool {
        ui.inspect_accessibility()
            .expect("PokéHALP accessibility")
            .reading_order()
            .any(|(_, node)| {
                !node.is_hidden()
                    && [node.label(), node.value()]
                        .into_iter()
                        .flatten()
                        .any(|text| text == expected)
            })
    }

    fn center(ui: &UiTest<'_>, label: &str) -> PxPosition {
        let (_, node) = ui.accessibility_node(label);
        let bounds = node.bounds().expect("placed interactive node");
        PxPosition::from_f32_xy(
            ((bounds.x0 + bounds.x1) / 2.0) as f32,
            ((bounds.y0 + bounds.y1) / 2.0) as f32,
        )
    }

    fn click_control(ui: &mut UiTest<'_>, title: &str, role: Role) {
        let snapshot = ui.inspect_accessibility().expect("published tabs");
        let (id, tab) = snapshot
            .reading_order()
            .find(|(id, node)| {
                node.role() == role
                    && snapshot
                        .subtree(*id)
                        .any(|(_, descendant)| descendant.label() == Some(title))
            })
            .unwrap_or_else(|| panic!("missing {role:?} control {title:?}"));
        assert!(tab.supports_action(Action::Click));
        assert!(ui.accessibility_action(id, Action::Click));
    }

    #[test]
    fn settings_caption_is_static_and_only_the_switch_toggles_without_moving() {
        let mut ui = UiTest::new()
            .viewport(1186, 762)
            .auto_advance(false)
            .content(super::super::poke_window);
        ui.frames(2);
        click_control(&mut ui, "Settings", Role::Tab);
        ui.frames(2);

        let caption = "Show Pokédex number (detail view + table column)";
        let (_, text) = ui.accessibility_node(caption);
        assert_eq!(text.role(), Role::Label);
        assert_eq!(text.value(), Some(caption));
        assert!(!text.supports_action(Action::Click));
        let layout = |ui: &UiTest<'_>| {
            let snapshot = ui.inspect_accessibility().expect("Settings accessibility");
            let (_, switch) = snapshot
                .reading_order()
                .find(|(_, node)| !node.is_hidden() && node.role() == Role::Switch)
                .expect("placed Pokédex switch");
            assert_eq!(switch.label(), None);
            (switch.bounds().expect("switch bounds"), switch.toggled())
        };
        let (bounds, toggled) = layout(&ui);
        assert_eq!(toggled, Some(Toggled::False));

        let caption_center = center(&ui, caption);
        ui.click_at(caption_center);
        assert_eq!(layout(&ui), (bounds, Some(Toggled::False)));
        assert_eq!(center(&ui, caption), caption_center);

        let switch_center = PxPosition::from_f32_xy(
            ((bounds.x0 + bounds.x1) / 2.0) as f32,
            ((bounds.y0 + bounds.y1) / 2.0) as f32,
        );
        ui.click_at(switch_center);
        assert_eq!(layout(&ui), (bounds, Some(Toggled::True)));
        assert_eq!(center(&ui, caption), caption_center);
        ui.click_at(switch_center);
        assert_eq!(layout(&ui), (bounds, Some(Toggled::False)));
    }

    #[test]
    fn database_starts_with_an_empty_detail_and_showdown_displays_its_empty_source() {
        let mut ui = UiTest::new()
            .viewport(1186, 762)
            .content(super::super::poke_window);
        ui.frames(2);
        assert!(has_text(&ui, "Select an entry to see details."));
        click_control(&mut ui, "Teams", Role::Tab);
        ui.frames(2);
        click_control(&mut ui, "Showdown", Role::Button);
        ui.frames(2);
        assert!(has_text(&ui, "0 teams"));
        assert!(has_text(&ui, "No teams match."));
    }

    #[test]
    fn mouse_history_crosses_tabs_while_the_primary_button_is_held() {
        let mut ui = UiTest::new()
            .viewport(1186, 762)
            .auto_advance(false)
            .content(super::super::poke_window);
        ui.frames(3);
        click_control(&mut ui, "Teams", Role::Tab);
        ui.frames(3);
        click_control(&mut ui, "Settings", Role::Tab);
        ui.frames(3);
        let caption = "Show Pokédex number (detail view + table column)";
        let pointer = center(&ui, caption);
        ui.pointer_press(MOUSE_POINTER_ID, pointer, PressKeyEventType::Left);
        ui.frame();
        for (button, expected) in [
            (PressKeyEventType::Back, "Tournament"),
            (PressKeyEventType::Forward, caption),
        ] {
            ui.pointer_press(MOUSE_POINTER_ID, pointer, button);
            ui.frames(2);
            assert!(has_text(&ui, expected));
            ui.pointer_release(MOUSE_POINTER_ID, pointer, button);
            ui.frame();
        }
        ui.pointer_release(MOUSE_POINTER_ID, pointer, PressKeyEventType::Left);
        ui.frames(2);
        assert!(has_text(&ui, caption));
    }

    fn team_action_center(ui: &UiTest<'_>, title: &str) -> PxPosition {
        let snapshot = ui.inspect_accessibility().expect("Team accessibility");
        let viewport = ui.physical_size();
        let bounds = snapshot
            .reading_order()
            .find_map(|(_, node)| {
                if node.role() != Role::Button
                    || node.is_hidden()
                    || !node.supports_action(Action::Click)
                {
                    return None;
                }
                let named = node.label() == Some(title)
                    || node.children().iter().any(|id| {
                        snapshot.get(*id).is_some_and(|label| {
                            label.role() == Role::Label && label.value() == Some(title)
                        })
                    });
                if !named {
                    return None;
                }
                let bounds = node.bounds()?;
                (bounds.x0 >= 0.0
                    && bounds.y0 >= 0.0
                    && bounds.x1 <= f64::from(viewport.width)
                    && bounds.y1 <= f64::from(viewport.height))
                .then_some(bounds)
            })
            .unwrap_or_else(|| panic!("missing visible team action {title:?}"));
        PxPosition::from_f32_xy(
            ((bounds.x0 + bounds.x1) / 2.0) as f32,
            ((bounds.y0 + bounds.y1) / 2.0) as f32,
        )
    }

    #[test]
    fn nested_team_actions_open_their_own_detail_and_mouse_back_returns_to_the_team() {
        let mut ui = UiTest::new()
            .viewport(1186, 762)
            .auto_advance(false)
            .content(super::super::poke_window);
        ui.frames(2);
        click_control(&mut ui, "Teams", Role::Tab);
        ui.frames(3);
        click_control(&mut ui, "Tournament", Role::Button);
        ui.frames(2);
        let move_position = team_action_center(&ui, "Wave Crash");
        ui.click_at(move_position);
        ui.frames(3);
        assert!(
            has_text(&ui, "Power"),
            "the nested move must open move detail"
        );
        assert!(
            !has_text(&ui, "Weakness/Resistance"),
            "the parent card must not also activate"
        );

        ui.pointer_press(MOUSE_POINTER_ID, move_position, PressKeyEventType::Back);
        ui.frame();
        ui.pointer_release(MOUSE_POINTER_ID, move_position, PressKeyEventType::Back);
        ui.frames(2);
        team_action_center(&ui, "Wave Crash");

        let ability_position = team_action_center(&ui, "Torrent");
        ui.click_at(ability_position);
        ui.frames(3);
        assert!(
            has_text(&ui, "Effect"),
            "the nested ability must open ability detail"
        );
        assert!(
            !has_text(&ui, "Weakness/Resistance"),
            "the parent card must not also activate"
        );
        ui.pointer_press(MOUSE_POINTER_ID, ability_position, PressKeyEventType::Back);
        ui.frame();
        ui.pointer_release(MOUSE_POINTER_ID, ability_position, PressKeyEventType::Back);
        ui.frames(2);
        team_action_center(&ui, "Torrent");
    }
}
