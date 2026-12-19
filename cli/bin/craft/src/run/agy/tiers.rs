//! Pure model/effort tier derivation for Antigravity CLI (`agy`) slugs (realm `@nick/craft`,
//! node #1050).

use super::super::models::{ModelTable, TIERS};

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

/// Derive verified `(opus, sonnet, haiku)` tiers for `anchor` from `available`. Any tier without
/// a verified sibling falls back monotonically (`haiku` -> `sonnet` -> `anchor`).
pub(super) fn derive_tiers(anchor: &str, available: &[String]) -> ModelTable {
    let pick = |list: &[String]| {
        list.iter()
            .find(|c| available.iter().any(|a| a == *c))
            .cloned()
    };
    let (sonnet, haiku) = match candidates(anchor) {
        Some((sonnet_cands, haiku_cands)) => {
            let s = pick(&sonnet_cands).unwrap_or_else(|| anchor.to_owned());
            let h = pick(&haiku_cands).unwrap_or_else(|| s.clone());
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

/// Distinct derived model slugs in `[opus, sonnet, haiku]` order when tiering derived at least
/// one lower tier distinct from `anchor`; empty otherwise.
pub(super) fn distinct_derived(anchor: &str, table: &ModelTable) -> Vec<String> {
    let mut slugs = Vec::new();
    for tier in TIERS {
        if let Some(model) = table.get(tier)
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
