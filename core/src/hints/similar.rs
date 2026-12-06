//! How close two names are, for ranking candidates by the hints (spec §5.3, point 3).

/// A name as it's compared: lower case, accents and punctuation gone, "&" read as "and", a leading "The" dropped.
pub(crate) fn normalize(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars().flat_map(char::to_lowercase) {
        match c {
            '&' | '+' => out.push_str(" and "),
            c if c.is_alphanumeric() => out.push(fold(c)),
            '\'' | '’' => {}
            _ => out.push(' '),
        }
    }
    let words: Vec<&str> = out.split_whitespace().collect();
    let words = match words.split_first() {
        Some((&"the", rest)) if !rest.is_empty() => rest,
        _ => &words[..],
    };
    words.join(" ")
}

/// The letter without its accent, for the accents in Western European names.
fn fold(c: char) -> char {
    match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => 'a',
        'ç' => 'c',
        'è' | 'é' | 'ê' | 'ë' => 'e',
        'ì' | 'í' | 'î' | 'ï' => 'i',
        'ñ' => 'n',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' => 'o',
        'ù' | 'ú' | 'û' | 'ü' => 'u',
        'ý' | 'ÿ' => 'y',
        c => c,
    }
}

/// How alike two names are, 0 to 100: 100 when they read the same, at least 80 when one holds the other's words in
/// order ("The Wall" in "The Wall (Live)"), otherwise the share of letter pairs they have in common.
pub fn similarity(a: &str, b: &str) -> u8 {
    let (a, b) = (normalize(a), normalize(b));
    if a.is_empty() || b.is_empty() {
        return 0;
    }
    if a == b {
        return 100;
    }
    let dice = dice(&a, &b);
    let (short, long) = if a.len() <= b.len() {
        (&a, &b)
    } else {
        (&b, &a)
    };
    let held = format!(" {long} ").contains(&format!(" {short} "));
    if held {
        dice.max(80)
    } else {
        dice
    }
}

/// Sørensen–Dice over letter pairs, spaces left out, 0 to 100.
fn dice(a: &str, b: &str) -> u8 {
    let pairs = |s: &str| -> Vec<(char, char)> {
        let chars: Vec<char> = s.chars().filter(|c| !c.is_whitespace()).collect();
        chars.windows(2).map(|w| (w[0], w[1])).collect()
    };
    let (pa, mut pb) = (pairs(a), pairs(b));
    let total = pa.len() + pb.len();
    if total == 0 {
        // Single letters: alike only when equal, which `similarity` has caught already.
        return 0;
    }
    let mut shared = 0;
    for p in &pa {
        if let Some(at) = pb.iter().position(|q| q == p) {
            pb.swap_remove(at);
            shared += 1;
        }
    }
    (200 * shared / total) as u8
}
