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
    let Ok(relative) = path.strip_prefix(root) else {
        return false;
    };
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
    let mut matched = None;
    for &pack in packs.values() {
        for file in pack.manifest().file.values() {
            if file.patterns.iter().any(|p| matches(p, &absolute, layout)) {
                if matched.is_some() {
                    return Err(format!("ambiguous file definitions for {path}"));
                }
                matched = Some((pack, file));
            }
        }
    }
    Ok(matched)
}
