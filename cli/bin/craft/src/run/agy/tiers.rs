//! Pure model/effort tier derivation for Antigravity CLI (`agy`) slugs (realm `@nick/craft`,
//! node #1050).

use super::super::models::ModelTable;

/// Split `<base>-<effort>` when `<effort>` is a recognized `agy` effort suffix and `<base>` is
/// non-empty.
fn split_effort(slug: &str) -> Option<(&str, &str)> {
    for effort in ["xhigh", "high", "medium", "low"] {
        if let Some(base) = slug.strip_suffix(effort).and_then(|s| s.strip_suffix('-'))
            && !base.is_empty()
        {
            return Some((base, effort));
        }
    }
    None
}

/// Priority-ordered `(sonnet, haiku)` candidate slugs for `anchor`, or `None` when `anchor` has
/// no lower tiers to derive.
pub(super) fn candidates(anchor: &str) -> Option<(Vec<String>, Vec<String>)> {
    if let Some(rest) = anchor.strip_prefix("claude-opus-") {
        return claude_opus_candidates(rest);
    }
    if let Some(rest) = anchor.strip_prefix("claude-sonnet-") {
        return claude_sonnet_candidates(rest);
    }
    if anchor.starts_with("gemini-") {
        return gemini_candidates(anchor);
    }
    None
}

fn claude_opus_candidates(rest: &str) -> Option<(Vec<String>, Vec<String>)> {
    if rest.is_empty() {
        return None;
    }
    let Some((ver, effort)) = split_effort(rest) else {
        let sonnet = format!("claude-sonnet-{rest}");
        return Some((
            vec![sonnet.clone()],
            vec![format!("claude-haiku-{rest}"), sonnet],
        ));
    };
    let (sonnet, haiku) = match effort {
        "xhigh" | "high" => (
            vec![
                format!("claude-sonnet-{ver}-medium"),
                format!("claude-opus-{ver}-medium"),
            ],
            vec![
                format!("claude-haiku-{ver}-low"),
                format!("claude-sonnet-{ver}-low"),
                format!("claude-opus-{ver}-low"),
            ],
        ),
        "medium" => (
            vec![format!("claude-sonnet-{ver}-medium")],
            vec![
                format!("claude-haiku-{ver}-low"),
                format!("claude-sonnet-{ver}-low"),
                format!("claude-opus-{ver}-low"),
            ],
        ),
        "low" => (
            vec![format!("claude-sonnet-{ver}-low")],
            vec![
                format!("claude-haiku-{ver}-low"),
                format!("claude-sonnet-{ver}-low"),
            ],
        ),
        _ => return None,
    };
    Some((sonnet, haiku))
}

fn claude_sonnet_candidates(rest: &str) -> Option<(Vec<String>, Vec<String>)> {
    if rest.is_empty() {
        return None;
    }
    let Some((ver, effort)) = split_effort(rest) else {
        return Some((Vec::new(), vec![format!("claude-haiku-{rest}")]));
    };
    let (sonnet, haiku) = match effort {
        "xhigh" | "high" => (
            vec![format!("claude-sonnet-{ver}-medium")],
            vec![
                format!("claude-haiku-{ver}-low"),
                format!("claude-sonnet-{ver}-low"),
            ],
        ),
        "medium" => (
            Vec::new(),
            vec![
                format!("claude-haiku-{ver}-low"),
                format!("claude-sonnet-{ver}-low"),
            ],
        ),
        "low" => (Vec::new(), vec![format!("claude-haiku-{ver}-low")]),
        _ => return None,
    };
    Some((sonnet, haiku))
}

fn gemini_candidates(anchor: &str) -> Option<(Vec<String>, Vec<String>)> {
    let (family, effort) = split_effort(anchor)?;
    if family == "gemini" || effort == "low" {
        return None;
    }
    let sonnet = match effort {
        "xhigh" | "high" => vec![format!("{family}-medium")],
        "medium" => Vec::new(),
        _ => return None,
    };
    let mut haiku = Vec::new();
    if let Some(prefix) = family.strip_suffix("-neon") {
        haiku.push(format!("{prefix}-carbon-low"));
    }
    haiku.push(format!("{family}-low"));
    Some((sonnet, haiku))
}

/// Whether `anchor` has any lower-tier candidates among `used_tiers`.
pub(super) fn has_candidates(anchor: &str, used_tiers: &[&str]) -> bool {
    let Some((sonnet, haiku)) = candidates(anchor) else {
        return false;
    };
    (used_tiers.contains(&"sonnet") && !sonnet.is_empty())
        || (used_tiers.contains(&"haiku") && !haiku.is_empty())
}

/// Derive verified `(opus, sonnet, haiku)` tiers for `anchor` from `available`. Any tier without
/// a verified sibling falls back monotonically (`haiku` -> `sonnet` -> `anchor`); if `sonnet`
/// already downgraded out of `claude-opus-*`, `haiku` never jumps back up to `claude-opus-*`.
pub(super) fn derive_tiers(anchor: &str, available: &[String]) -> ModelTable {
    let pick = |list: &[String]| {
        list.iter()
            .find(|c| available.iter().any(|a| a == *c))
            .cloned()
    };
    let (sonnet, haiku) = match candidates(anchor) {
        Some((sonnet_cands, haiku_cands)) => {
            let s = pick(&sonnet_cands).unwrap_or_else(|| anchor.to_owned());
            let keep_opus = s.starts_with("claude-opus-");
            let h = haiku_cands
                .iter()
                .filter(|c| keep_opus || !c.starts_with("claude-opus-"))
                .find(|c| available.iter().any(|a| a == *c))
                .cloned()
                .unwrap_or_else(|| s.clone());
            (s, h)
        }
        None => (anchor.to_owned(), anchor.to_owned()),
    };
    [
        ("opus".to_owned(), anchor.to_owned()),
        ("sonnet".to_owned(), sonnet),
        ("haiku".to_owned(), haiku),
    ]
    .into_iter()
    .collect()
}

/// Distinct derived model slugs across `used_tiers` in order when tiering derived at least one
/// lower tier distinct from `anchor`; empty otherwise.
pub(super) fn distinct_derived(
    anchor: &str,
    table: &ModelTable,
    used_tiers: &[&str],
) -> Vec<String> {
    let mut slugs = Vec::new();
    for tier in used_tiers {
        if let Some(model) = table.get(*tier)
            && !slugs.contains(model)
        {
            slugs.push(model.clone());
        }
    }
    if slugs.len() <= 1 && slugs.first().map(String::as_str) == Some(anchor) {
        Vec::new()
    } else {
        slugs
    }
}
