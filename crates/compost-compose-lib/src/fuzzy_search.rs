/// Scores a case-insensitive subsequence match, or returns no score when the query does not match.
pub fn fuzzy_score(query: &str, target: &str) -> Option<i32> {
    let query = query.trim();
    if query.is_empty() {
        return Some(0);
    }
    if query.is_ascii() && target.is_ascii() {
        let fold = |ch: u8| ch.to_ascii_lowercase();
        let original = target.as_bytes();
        return subsequence(query.bytes().map(fold), target.bytes().map(fold), |index| {
            let previous = original[index - 1];
            matches!(previous, b' ' | b'-' | b'_' | b'.' | b'/')
                || (previous.is_ascii_lowercase() && original[index].is_ascii_uppercase())
        })
        .map(|score| score - ((target.len() - query.len()) / 8) as i32);
    }

    let original: Vec<_> = target.encode_utf16().collect();
    let lower = target.to_lowercase();
    let query = query.to_lowercase();
    subsequence(query.encode_utf16(), lower.encode_utf16(), |index| {
        original
            .get(index - 1)
            .zip(original.get(index))
            .is_some_and(|(&previous, &current)| {
                char::from_u32(u32::from(previous)).is_some_and(|previous| {
                    matches!(previous, ' ' | '-' | '_' | '.' | '/')
                        || (previous.is_lowercase()
                            && char::from_u32(u32::from(current)).is_some_and(char::is_uppercase))
                })
            })
    })
    .map(|score| score - ((lower.encode_utf16().count() - query.encode_utf16().count()) / 8) as i32)
}

fn subsequence<T: PartialEq>(
    mut query: impl Iterator<Item = T>,
    target: impl Iterator<Item = T>,
    word_boundary: impl Fn(usize) -> bool,
) -> Option<i32> {
    let mut next = query.next()?;
    let mut previous = None;
    let mut score = 0;
    for (index, ch) in target.enumerate() {
        if next != ch {
            continue;
        }
        score += 16;
        if index == 0 {
            score += 12;
        } else if word_boundary(index) {
            score += 8;
        }
        if let Some(previous) = previous {
            let gap = index - previous - 1;
            score += if gap == 0 { 8 } else { -(gap as i32) };
        }
        previous = Some(index);
        let Some(unit) = query.next() else {
            return Some(score);
        };
        next = unit;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::fuzzy_score;

    #[test]
    fn supplementary_characters_use_both_utf16_units_in_match_scoring() {
        assert_eq!(fuzzy_score("😀", "😀"), Some(52));
        assert_eq!(fuzzy_score("ab", "a😀b"), Some(42));
    }
}
