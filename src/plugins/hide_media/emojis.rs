//! Finds emojis in text.

/// `text` without its emojis, or `None` if it has none.
pub(super) fn without_emojis(text: &str) -> Option<String> {
    /// Follows a character shown as an emoji, or a digit in a keycap.
    const SHOWN_AS_EMOJI: char = '\u{FE0F}';
    let mut rest = text;
    let mut words = String::new();
    let mut found = false;
    while let Some(next) = rest.chars().next() {
        let after = &rest[next.len_utf8()..];
        if let Some(length) = custom_emoji(rest) {
            found = true;
            rest = &rest[length..];
            continue;
        }
        if emoji(next) || after.starts_with(SHOWN_AS_EMOJI) {
            found = true;
            // With what joins or colors it.
            rest = after.trim_start_matches(|next: char| {
                emoji(next)
                    || matches!(
                        next,
                        SHOWN_AS_EMOJI | '\u{200D}' | '\u{20E3}' | '\u{E0020}'..='\u{E007F}'
                    )
            });
            continue;
        }
        words.push(next);
        rest = after;
    }
    found.then_some(words)
}

/// The length of the custom emoji `text` starts with, like `<a:name:123>`.
pub(super) fn custom_emoji(text: &str) -> Option<usize> {
    let inside = text
        .strip_prefix("<a:")
        .or_else(|| text.strip_prefix("<:"))?;
    let (inside, _) = inside.split_once('>')?;
    let (name, id) = inside.split_once(':')?;
    let named = !name.is_empty()
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_');
    let numbered = !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_digit());
    (named && numbered).then(|| inside.as_ptr().addr() - text.as_ptr().addr() + inside.len() + 1)
}

/// Whether `next` is an emoji without anything after it to say so.
pub(super) fn emoji(next: char) -> bool {
    matches!(next,
        '\u{1F000}'..='\u{1FAFF}'
        | '\u{231A}' | '\u{231B}' | '\u{23E9}'..='\u{23F3}' | '\u{25FD}' | '\u{25FE}'
        | '\u{2600}'..='\u{27BF}' | '\u{2B1B}' | '\u{2B1C}' | '\u{2B50}' | '\u{2B55}')
}
