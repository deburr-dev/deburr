use std::{
    collections::BTreeMap,
    path::{Component, Path},
};

use deburr_kernel::admit::select;
use deburr_model::{File, Pack};

/// All roots resolved by the host against the invocation directory, not against each other.
pub struct Layout {
    /// Invocation/project root for unprefixed patterns and relative paths.
    pub project: String,
    /// Root substituted for `{home}`.
    pub home: String,
    /// Root substituted for `{config}`.
    pub config: String,
}

/// Select one admitted definition per tool before matching any paths.
pub(crate) fn selected(packs: &[Pack]) -> BTreeMap<&str, &Pack> {
    let mut selected = BTreeMap::<&str, &Pack>::new();
    for pack in packs {
        selected
            .entry(&pack.manifest().id)
            .and_modify(|best| {
                if select(&[best.admission(), pack.admission()]) == Some(pack.admission()) {
                    *best = pack;
                }
            })
            .or_insert(pack);
    }
    selected
}

/// `*` cannot cross a segment. Prefix/suffix are fixed; intervening nonempty
/// fragments must occur in order, without overlap, somewhere in the remainder.
fn segment(pattern: &str, text: &str) -> bool {
    let Some((prefix, rest)) = pattern.split_once('*') else {
        return pattern == text;
    };
    let Some(mut text) = text.strip_prefix(prefix) else {
        return false;
    };
    let mut fragments = rest.split('*');
    let Some(tail) = fragments
        .next_back()
        .and_then(|suffix| text.strip_suffix(suffix))
    else {
        return false;
    };
    text = tail;
    for part in fragments {
        let Some((_, tail)) = text.split_once(part) else {
            return false;
        };
        text = tail;
    }
    true
}

fn matches(pattern: &str, path: &Path, layout: &Layout) -> bool {
    let (root, pattern) = if let Some(p) = pattern.strip_prefix("{config}/") {
        (&layout.config, p)
    } else if let Some(p) = pattern.strip_prefix("{home}/") {
        (&layout.home, p)
    } else {
        (&layout.project, pattern)
    };
    path.strip_prefix(root)
        .is_ok_and(|relative| matches_relative(pattern, relative))
}

fn matches_relative(pattern: &str, relative: &Path) -> bool {
    let mut components = relative.components();
    for p in pattern.split('/') {
        let Some(Component::Normal(component)) = components.next() else {
            return false;
        };
        if !component.to_str().is_some_and(|text| segment(p, text)) {
            return false;
        }
    }
    components.next().is_none()
}

pub(crate) fn match_file<'a>(
    path: &str,
    layout: &Layout,
    packs: &BTreeMap<&str, &'a Pack>,
) -> Result<Option<(&'a Pack, &'a File)>, String> {
    let absolute = Path::new(&layout.project).join(path);
    unique_match(path, packs, |pattern| matches(pattern, &absolute, layout))
}

/// A plan describes the target home, not the runner's project, HOME, or XDG roots.
pub(crate) fn match_home<'a>(
    relative: &str,
    packs: &BTreeMap<&str, &'a Pack>,
) -> Result<Option<(&'a Pack, &'a File)>, String> {
    unique_match(relative, packs, |pattern| {
        if let Some(p) = pattern.strip_prefix("{home}/") {
            matches_relative(p, Path::new(relative))
        } else if let Some(p) = pattern.strip_prefix("{config}/") {
            relative
                .strip_prefix(".config/")
                .is_some_and(|r| matches_relative(p, Path::new(r)))
        } else {
            false
        }
    })
}

fn unique_match<'a>(
    path: &str,
    packs: &BTreeMap<&str, &'a Pack>,
    matches: impl Fn(&str) -> bool,
) -> Result<Option<(&'a Pack, &'a File)>, String> {
    let mut matched = None;
    for &pack in packs.values() {
        for file in pack.manifest().file.values() {
            if file.patterns.iter().any(|pattern| matches(pattern)) {
                if matched.is_some() {
                    return Err(format!("ambiguous file definitions for {path}"));
                }
                matched = Some((pack, file));
            }
        }
    }
    Ok(matched)
}
