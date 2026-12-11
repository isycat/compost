macro_rules! hero_assets {
    ($( $group:literal => [$(($name:literal, $key:literal, $attack:literal)),* $(,)?] ),* $(,)?) => {
        pub(super) const HERO_GROUPS: &[(&str, &[(&str, &str)])] = &[
            $(($group, &[$(($name, $attack)),*])),*
        ];

        fn hero_asset(name: &str) -> Option<(&'static str, &'static [u8], &'static [u8])> {
            Some(match name {
                $($($name => (
                    concat!("npc_dota_hero_", $key),
                    include_bytes!(concat!("../assets/halp/portrait/", $key, ".png")),
                    include_bytes!(concat!("../assets/halp/horizontal/", $key, ".png")),
                ),)*)*
                _ => return None,
            })
        }
    };
}

hero_assets! {
    "Strength" => [
        ("Alchemist", "alchemist", "Melee"),
        ("Axe", "axe", "Melee"),
        ("Bristleback", "bristleback", "Melee"),
        ("Centaur Warrunner", "centaur", "Melee"),
        ("Chaos Knight", "chaos_knight", "Melee"),
        ("Clockwerk", "rattletrap", "Melee"),
        ("Dawnbreaker", "dawnbreaker", "Melee"),
        ("Doom", "doom_bringer", "Melee"),
        ("Dragon Knight", "dragon_knight", "Melee"),
        ("Earth Spirit", "earth_spirit", "Melee"),
        ("Earthshaker", "earthshaker", "Melee"),
        ("Elder Titan", "elder_titan", "Melee"),
        ("Huskar", "huskar", "Ranged"),
        ("Kunkka", "kunkka", "Melee"),
        ("Largo", "largo", "Melee"),
        ("Legion Commander", "legion_commander", "Melee"),
        ("Lifestealer", "life_stealer", "Melee"),
        ("Lycan", "lycan", "Melee"),
        ("Mars", "mars", "Melee"),
        ("Night Stalker", "night_stalker", "Melee"),
        ("Ogre Magi", "ogre_magi", "Melee"),
        ("Omniknight", "omniknight", "Melee"),
        ("Phoenix", "phoenix", "Ranged"),
        ("Primal Beast", "primal_beast", "Melee"),
        ("Pudge", "pudge", "Melee"),
        ("Slardar", "slardar", "Melee"),
        ("Spirit Breaker", "spirit_breaker", "Melee"),
        ("Sven", "sven", "Melee"),
        ("Tidehunter", "tidehunter", "Melee"),
        ("Timbersaw", "shredder", "Melee"),
        ("Tiny", "tiny", "Melee"),
        ("Treant Protector", "treant", "Melee"),
        ("Tusk", "tusk", "Melee"),
        ("Underlord", "abyssal_underlord", "Melee"),
        ("Undying", "undying", "Melee"),
        ("Wraith King", "skeleton_king", "Melee"),
    ],
    "Agility" => [
        ("Anti-Mage", "antimage", "Melee"),
        ("Bloodseeker", "bloodseeker", "Melee"),
        ("Bounty Hunter", "bounty_hunter", "Melee"),
        ("Broodmother", "broodmother", "Melee"),
        ("Clinkz", "clinkz", "Ranged"),
        ("Drow Ranger", "drow_ranger", "Ranged"),
        ("Ember Spirit", "ember_spirit", "Melee"),
        ("Faceless Void", "faceless_void", "Melee"),
        ("Gyrocopter", "gyrocopter", "Ranged"),
        ("Hoodwink", "hoodwink", "Ranged"),
        ("Juggernaut", "juggernaut", "Melee"),
        ("Kez", "kez", "Melee"),
        ("Lone Druid", "lone_druid", "Ranged"),
        ("Luna", "luna", "Ranged"),
        ("Medusa", "medusa", "Ranged"),
        ("Mirana", "mirana", "Ranged"),
        ("Monkey King", "monkey_king", "Melee"),
        ("Morphling", "morphling", "Ranged"),
        ("Naga Siren", "naga_siren", "Melee"),
        ("Phantom Assassin", "phantom_assassin", "Melee"),
        ("Phantom Lancer", "phantom_lancer", "Melee"),
        ("Razor", "razor", "Ranged"),
        ("Riki", "riki", "Melee"),
        ("Shadow Fiend", "nevermore", "Ranged"),
        ("Slark", "slark", "Melee"),
        ("Sniper", "sniper", "Ranged"),
        ("Spectre", "spectre", "Melee"),
        ("Templar Assassin", "templar_assassin", "Ranged"),
        ("Terrorblade", "terrorblade", "Melee"),
        ("Troll Warlord", "troll_warlord", "Ranged"),
        ("Ursa", "ursa", "Melee"),
        ("Vengeful Spirit", "vengefulspirit", "Ranged"),
        ("Viper", "viper", "Ranged"),
        ("Weaver", "weaver", "Ranged"),
    ],
    "Intelligence" => [
        ("Ancient Apparition", "ancient_apparition", "Ranged"),
        ("Chen", "chen", "Ranged"),
        ("Crystal Maiden", "crystal_maiden", "Ranged"),
        ("Dark Seer", "dark_seer", "Melee"),
        ("Dark Willow", "dark_willow", "Ranged"),
        ("Disruptor", "disruptor", "Ranged"),
        ("Enchantress", "enchantress", "Ranged"),
        ("Grimstroke", "grimstroke", "Ranged"),
        ("Invoker", "invoker", "Ranged"),
        ("Jakiro", "jakiro", "Ranged"),
        ("Keeper of the Light", "keeper_of_the_light", "Ranged"),
        ("Leshrac", "leshrac", "Ranged"),
        ("Lich", "lich", "Ranged"),
        ("Lina", "lina", "Ranged"),
        ("Lion", "lion", "Ranged"),
        ("Muerta", "muerta", "Ranged"),
        ("Necrophos", "necrolyte", "Ranged"),
        ("Oracle", "oracle", "Ranged"),
        ("Outworld Destroyer", "obsidian_destroyer", "Ranged"),
        ("Puck", "puck", "Ranged"),
        ("Pugna", "pugna", "Ranged"),
        ("Queen of Pain", "queenofpain", "Ranged"),
        ("Ringmaster", "ringmaster", "Ranged"),
        ("Rubick", "rubick", "Ranged"),
        ("Shadow Demon", "shadow_demon", "Ranged"),
        ("Shadow Shaman", "shadow_shaman", "Ranged"),
        ("Silencer", "silencer", "Ranged"),
        ("Skywrath Mage", "skywrath_mage", "Ranged"),
        ("Storm Spirit", "storm_spirit", "Ranged"),
        ("Tinker", "tinker", "Ranged"),
        ("Warlock", "warlock", "Ranged"),
        ("Winter Wyvern", "winter_wyvern", "Ranged"),
        ("Witch Doctor", "witch_doctor", "Ranged"),
        ("Zeus", "zuus", "Ranged"),
    ],
    "Universal" => [
        ("Abaddon", "abaddon", "Melee"),
        ("Arc Warden", "arc_warden", "Ranged"),
        ("Bane", "bane", "Ranged"),
        ("Batrider", "batrider", "Ranged"),
        ("Beastmaster", "beastmaster", "Melee"),
        ("Brewmaster", "brewmaster", "Melee"),
        ("Dazzle", "dazzle", "Ranged"),
        ("Death Prophet", "death_prophet", "Ranged"),
        ("Enigma", "enigma", "Ranged"),
        ("Io", "wisp", "Ranged"),
        ("Magnus", "magnataur", "Melee"),
        ("Marci", "marci", "Melee"),
        ("Meepo", "meepo", "Melee"),
        ("Nature's Prophet", "furion", "Ranged"),
        ("Nyx Assassin", "nyx_assassin", "Melee"),
        ("Pangolier", "pangolier", "Melee"),
        ("Sand King", "sand_king", "Melee"),
        ("Snapfire", "snapfire", "Ranged"),
        ("Techies", "techies", "Ranged"),
        ("Venomancer", "venomancer", "Ranged"),
        ("Visage", "visage", "Ranged"),
        ("Void Spirit", "void_spirit", "Melee"),
        ("Windranger", "windrunner", "Ranged"),
    ],
}

pub(super) fn hero_internal_name(name: &str) -> Option<&'static str> {
    hero_asset(name).map(|(internal, _, _)| internal)
}

pub(super) fn portrait(name: &str) -> Option<&'static [u8]> {
    hero_asset(name).map(|(_, portrait, _)| portrait)
}

pub(super) fn horizontal(name: &str) -> Option<&'static [u8]> {
    hero_asset(name).map(|(_, _, horizontal)| horizontal)
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum PokeSpriteBitmap {
    Cdn(&'static [u8]),
    Champion(&'static [u8]),
}

macro_rules! sprite_lookup {
    ($name:ident, $key:ty, $variant:ident, { $($id:literal => $path:literal,)* }) => {
        pub(super) fn $name(key: $key) -> Option<PokeSpriteBitmap> {
            let bytes: &'static [u8] = match key {
                $($id => include_bytes!(concat!("sprite/", $path)),)*
                _ => return None,
            };
            Some(PokeSpriteBitmap::$variant(bytes))
        }
    };
}

macro_rules! champion_names {
    ($($name:literal => $file:literal,)*) => {
        pub(super) fn champion_sprite(name: &str) -> Option<PokeSpriteBitmap> {
            champion_file(match name {
                $($name => $file,)*
                _ => return None,
            })
        }
    };
}

include!("../assets/halp/poke-sprites.rs");

pub(super) fn type_icon(name: &str) -> Option<&'static [u8]> {
    Some(match name {
        "Bug" => include_bytes!("../assets/halp/type_icon/bug.png"),
        "Dark" => include_bytes!("../assets/halp/type_icon/dark.png"),
        "Dragon" => include_bytes!("../assets/halp/type_icon/dragon.png"),
        "Electric" => include_bytes!("../assets/halp/type_icon/electric.png"),
        "Fairy" => include_bytes!("../assets/halp/type_icon/fairy.png"),
        "Fighting" => include_bytes!("../assets/halp/type_icon/fighting.png"),
        "Fire" => include_bytes!("../assets/halp/type_icon/fire.png"),
        "Flying" => include_bytes!("../assets/halp/type_icon/flying.png"),
        "Ghost" => include_bytes!("../assets/halp/type_icon/ghost.png"),
        "Grass" => include_bytes!("../assets/halp/type_icon/grass.png"),
        "Ground" => include_bytes!("../assets/halp/type_icon/ground.png"),
        "Ice" => include_bytes!("../assets/halp/type_icon/ice.png"),
        "Normal" => include_bytes!("../assets/halp/type_icon/normal.png"),
        "Poison" => include_bytes!("../assets/halp/type_icon/poison.png"),
        "Psychic" => include_bytes!("../assets/halp/type_icon/psychic.png"),
        "Rock" => include_bytes!("../assets/halp/type_icon/rock.png"),
        "Steel" => include_bytes!("../assets/halp/type_icon/steel.png"),
        "Water" => include_bytes!("../assets/halp/type_icon/water.png"),
        _ => return None,
    })
}
