use compost_compose_lib::FilterSelection;

use super::FORMAT_IDS;

const SOURCE: &str = "teams.filter.source";
const FORMATS: &str = "teams.filter.formats";

fn captured(key: &str) -> Option<&'static str> {
    include_str!("../assets/halp/team-preferences.properties")
        .lines()
        .filter_map(|line| line.split_once('='))
        .find_map(|(name, value)| (name == key).then_some(value))
}

pub(super) fn source() -> usize {
    usize::from(read(SOURCE).as_deref().or_else(|| captured(SOURCE)) == Some("TOURNAMENT"))
}

pub(super) fn save_source(index: usize) {
    write(SOURCE, if index == 0 { "SHOWDOWN" } else { "TOURNAMENT" });
}

pub(super) fn formats() -> FilterSelection {
    let value = read(FORMATS).unwrap_or_else(|| {
        format!(
            "{}\n{}",
            captured(FORMATS).unwrap_or(""),
            captured("teams.filter.formats.excluded").unwrap_or("")
        )
    });
    decode_formats(&value)
}

fn decode_formats(value: &str) -> FilterSelection {
    let (included, excluded) = value.split_once('\n').unwrap_or((value, ""));
    let mut selection = FilterSelection::default();
    for (index, id) in FORMAT_IDS.iter().enumerate() {
        if excluded.split(',').any(|entry| entry.trim() == *id) {
            selection.toggle(index, true);
        } else if included.split(',').any(|entry| entry.trim() == *id) {
            selection.toggle(index, false);
        }
    }
    selection
}

fn encode_formats(selection: &FilterSelection) -> String {
    let ids = |indices: &std::collections::BTreeSet<usize>| {
        indices
            .iter()
            .filter_map(|&index| FORMAT_IDS.get(index).copied())
            .collect::<Vec<_>>()
            .join(",")
    };
    format!(
        "{}\n{}",
        ids(selection.included()),
        ids(selection.excluded())
    )
}

pub(super) fn save_formats(selection: FilterSelection) {
    write(FORMATS, &encode_formats(&selection));
}

#[cfg(not(target_family = "wasm"))]
fn directory() -> Option<std::path::PathBuf> {
    std::env::var_os("COMPOST_HALP_PREFERENCES_DIR")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::home_dir().map(|home| home.join(".compost-pokehalp")))
}

#[cfg(not(target_family = "wasm"))]
fn read(key: &str) -> Option<String> {
    std::fs::read_to_string(directory()?.join(key)).ok()
}

#[cfg(not(target_family = "wasm"))]
fn write(key: &str, value: &str) {
    use std::{
        fs,
        io::Write as _,
        sync::atomic::{AtomicU64, Ordering},
    };

    static SEQUENCE: AtomicU64 = AtomicU64::new(0);
    let Some(directory) = directory() else { return };
    let id = SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let temp = directory.join(format!(".{key}.{}.{id}.tmp", std::process::id()));
    let result = (|| -> std::io::Result<()> {
        fs::create_dir_all(&directory)?;
        let mut file = fs::File::create_new(&temp)?;
        file.write_all(value.as_bytes())?;
        drop(file);
        fs::rename(&temp, directory.join(key))
    })();
    if let Err(error) = result {
        let _ = fs::remove_file(temp);
        eprintln!("Could not save PokéHALP! preference {key}: {error}");
    }
}

#[cfg(target_family = "wasm")]
fn read(key: &str) -> Option<String> {
    web_sys::window()?
        .local_storage()
        .ok()??
        .get_item(&format!("compost.pokehalp.{key}"))
        .ok()?
}

#[cfg(target_family = "wasm")]
fn write(key: &str, value: &str) {
    if let Some(storage) =
        web_sys::window().and_then(|window| window.local_storage().ok().flatten())
    {
        let _ = storage.set_item(&format!("compost.pokehalp.{key}"), value);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_preferences_restore_includes_and_exclusions_by_regulation_id() {
        let selection = decode_formats("reg-m-b,unknown\nreg-m-d");
        assert_eq!(encode_formats(&selection), "reg-m-b\nreg-m-d");
        assert_eq!(encode_formats(&decode_formats("\n")), "\n");
    }
}
