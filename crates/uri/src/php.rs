//! PHP functions the port needs: `preg_match()`'s `$matches` and string
//! helpers.
//!
//! Upstream: none

use php2rs_compatibility_tools::regex::Pcre;

/// `preg_match($pattern, $subject, $matches)`: `None` without a match
/// (or when the pattern cannot run), else `$matches` by group number.
/// As in PHP, the list ends at the last group that took part; a group
/// before it that did not take part is `""`.
pub fn preg_match<'a>(pattern: Option<&Pcre>, subject: &'a str) -> Option<Vec<&'a str>> {
    let groups = pattern?.captures_from(subject.as_bytes(), 0).ok()??;
    let last = groups.iter().rposition(Option::is_some)?;
    Some(
        groups[..=last]
            .iter()
            .map(|group| group.map_or("", |(start, end)| subject.get(start..end).unwrap_or("")))
            .collect(),
    )
}

/// `isset($matches[$group])`.
pub fn group<'a>(matches: &[&'a str], group: usize) -> Option<&'a str> {
    matches.get(group).copied()
}

/// `(int) $digits` for a string of ASCII digits: saturates like PHP.
pub fn int_of_digits(digits: &str) -> i64 {
    digits.bytes().fold(0_i64, |n, d| {
        n.saturating_mul(10).saturating_add(i64::from(d - b'0'))
    })
}
