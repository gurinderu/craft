pub(super) fn field(line: &str) -> Option<&str> {
    let (key, _) = line.split_once(':')?;
    (!key.is_empty()
        && key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b)))
    .then_some(key)
}

fn http_warning(value: &str) -> bool {
    let Some((prefix, text)) = value.split_once('"') else {
        return false;
    };
    let mut words = prefix.split_ascii_whitespace();
    words
        .next()
        .is_some_and(|code| code.len() == 3 && code.bytes().all(|b| b.is_ascii_digit()))
        && words.next().is_some()
        && words.next().is_none()
        && prefix.ends_with([' ', '\t'])
        && text.contains('"')
}

pub(in crate::proxy) fn diagnostic(line: &str) -> bool {
    line.split_once(':').is_some_and(|(key, value)| {
        key.eq_ignore_ascii_case("error")
            || (key.eq_ignore_ascii_case("warning") && !http_warning(value))
    })
}
