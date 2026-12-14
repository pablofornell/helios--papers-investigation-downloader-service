//! The small part of LaTeX that BibTeX files use for text: accents, escapes and groups.

/// The accent commands. Each text holds pairs: a letter, and the letter with the accent.
const ACCENTS: &[(char, &str, char)] = &[
    ('`', "aàeèiìoòuùnǹAÀEÈIÌOÒUÙNǸ", '\u{300}'),
    (
        '\'',
        "aáeéiíoóuúyýcćnńsśzźlĺrŕgǵAÁEÉIÍOÓUÚYÝCĆNŃSŚZŹLĹRŔGǴ",
        '\u{301}',
    ),
    (
        '^',
        "aâeêiîoôuûcĉgĝhĥjĵsŝwŵyŷAÂEÊIÎOÔUÛCĈGĜHĤJĴSŜWŴYŶ",
        '\u{302}',
    ),
    ('~', "aãnñoõiĩuũAÃNÑOÕIĨUŨ", '\u{303}'),
    ('=', "aāeēiīoōuūAĀEĒIĪOŌUŪ", '\u{304}'),
    ('u', "aăeĕgğiĭoŏuŭAĂEĔGĞIĬOŎUŬ", '\u{306}'),
    ('.', "cċeėgġzżIİCĊEĖGĠZŻ", '\u{307}'),
    ('"', "aäeëiïoöuüyÿAÄEËIÏOÖUÜYŸ", '\u{308}'),
    ('r', "aåuůAÅUŮ", '\u{30a}'),
    ('H', "oőuűOŐUŰ", '\u{30b}'),
    ('v', "cčdďeěnňrřsštťzžgǧaǎCČDĎEĚNŇRŘSŠTŤZŽGǦAǍ", '\u{30c}'),
    ('c', "cçsştţgģkķlļnņrŗCÇSŞTŢGĢKĶLĻNŅRŖ", '\u{327}'),
    ('k', "aąeęiįuųAĄEĘIĮUŲ", '\u{328}'),
    ('b', "", '\u{331}'),
    ('d', "aạeẹiịoọuụsṣtṭAẠEẸIỊOỌUỤSṢTṬ", '\u{323}'),
];

/// Commands that stand for a character.
const SYMBOLS: &[(&str, &str)] = &[
    ("ss", "ß"),
    ("o", "ø"),
    ("O", "Ø"),
    ("l", "ł"),
    ("L", "Ł"),
    ("ae", "æ"),
    ("AE", "Æ"),
    ("oe", "œ"),
    ("OE", "Œ"),
    ("aa", "å"),
    ("AA", "Å"),
    ("dh", "ð"),
    ("DH", "Ð"),
    ("dj", "đ"),
    ("DJ", "Đ"),
    ("th", "þ"),
    ("TH", "Þ"),
    ("i", "i"),
    ("j", "j"),
    ("textbackslash", "\\"),
    ("textbraceleft", "{"),
    ("textbraceright", "}"),
    ("textasciitilde", "~"),
    ("textasciicircum", "^"),
    ("textendash", "–"),
    ("textemdash", "—"),
    ("textquoteright", "’"),
];

/// What the letters without a pair above become in a BibTeX key.
const ASCII: &[(char, &str)] = &[
    ('ß', "ss"),
    ('ø', "o"),
    ('Ø', "O"),
    ('ł', "l"),
    ('Ł', "L"),
    ('æ', "ae"),
    ('Æ', "AE"),
    ('œ', "oe"),
    ('Œ', "OE"),
    ('đ', "d"),
    ('Đ', "D"),
    ('ð', "d"),
    ('Ð', "D"),
    ('þ', "th"),
    ('Þ', "Th"),
];

fn pairs(text: &str) -> impl Iterator<Item = (char, char)> {
    text.chars().step_by(2).zip(text.chars().skip(1).step_by(2))
}

/// Only the ASCII letters and digits of a text, with letters instead of accented ones.
pub fn to_ascii(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if let Some((_, s)) = ASCII.iter().find(|(from, _)| *from == c) {
            out.push_str(s);
        } else if !c.is_ascii() {
            let all = ACCENTS.iter().flat_map(|(_, letters, _)| pairs(letters));
            out.extend(
                all.filter(|(_, with)| *with == c)
                    .map(|(base, _)| base)
                    .take(1),
            );
        }
    }
    out
}

/// The text of a BibTeX value: accents become letters, groups and unknown commands lose
/// their marks. Math (`$x^2$`) stays as it is.
pub fn to_text(tex: &str) -> String {
    let mut out = String::with_capacity(tex.len());
    let mut rest = tex;
    // Without an end for one `$` there is none for a later one: do not search again.
    let mut math = true;
    while let Some(c) = rest.chars().next() {
        rest = &rest[c.len_utf8()..];
        match c {
            '$' => match math.then_some(rest).and_then(math_end) {
                Some(end) => {
                    out.push('$');
                    out.push_str(&rest[..=end]);
                    rest = &rest[end + 1..];
                }
                None => {
                    math = false;
                    out.push('$');
                }
            },
            '{' | '}' => {}
            '~' => out.push(' '),
            '\\' => rest = command(rest, &mut out),
            _ => out.push(c),
        }
    }
    out
}

/// The place of the `$` that ends the math at the start of `rest`.
fn math_end(rest: &str) -> Option<usize> {
    let bytes = rest.as_bytes();
    (0..bytes.len()).find(|i| bytes[*i] == b'$' && (*i == 0 || bytes[*i - 1] != b'\\'))
}

/// Reads the command after a backslash. Returns what follows it.
fn command<'a>(rest: &'a str, out: &mut String) -> &'a str {
    let letters = rest
        .find(|c: char| !c.is_ascii_alphabetic())
        .unwrap_or(rest.len());
    let (name, after) = match rest.chars().next() {
        None => return rest,
        Some(c) if letters == 0 => rest.split_at(c.len_utf8()),
        Some(_) => rest.split_at(letters),
    };
    let mut chars = name.chars();
    if let (Some(mark), None) = (chars.next(), chars.next())
        && let Some((_, letters, combining)) = ACCENTS.iter().find(|(m, _, _)| *m == mark)
        && let Some((letter, after)) = accented_letter(after, mark.is_ascii_alphabetic())
    {
        match pairs(letters).find(|(base, _)| *base == letter) {
            Some((_, with)) => out.push(with),
            None => out.extend([letter, *combining]),
        }
        return after;
    }
    if letters == 0 {
        // An escaped character, or a line break.
        out.push_str(if name == "\\" { " " } else { name });
        return after;
    }
    if let Some((_, symbol)) = SYMBOLS.iter().find(|(n, _)| *n == name) {
        out.push_str(symbol);
    } else if !after.trim_start().starts_with('{') {
        // `\LaTeX`, `\alpha`; but `\emph{text}` is only its text.
        out.push_str(name);
        return after;
    }
    // The space after a command only ends its name.
    after.trim_start()
}

/// The letter of an accent command: `{u}`, `u`, `{\i}` or `\i`.
fn accented_letter(after: &str, needs_gap: bool) -> Option<(char, &str)> {
    let text = after.trim_start();
    let (inner, braces) = match text.strip_prefix('{') {
        Some(inner) => (inner.trim_start(), true),
        // `\cite` is not an accent, `\c c` is.
        None if needs_gap && text.len() == after.len() && !text.starts_with('\\') => return None,
        None => (text, false),
    };
    let (letter, mut rest) = match inner.strip_prefix('\\') {
        Some(dotless) => {
            let letter = dotless.chars().next().filter(|c| matches!(c, 'i' | 'j'))?;
            (letter, dotless[1..].trim_start())
        }
        None => {
            let letter = inner.chars().next().filter(|c| c.is_alphabetic())?;
            (letter, &inner[letter.len_utf8()..])
        }
    };
    if braces {
        rest = rest.trim_start().strip_prefix('}')?;
    }
    Some((letter, rest))
}

/// Writes a text so that LaTeX shows it as it is. Math (`$x^2$`) stays math.
pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let parts: Vec<&str> = text.split('$').collect();
    let balanced = |t: &str| {
        let mut depth = 0i32;
        t.bytes().all(|b| {
            depth += i32::from(b == b'{') - i32::from(b == b'}');
            depth >= 0
        }) && depth == 0
            && !t.ends_with('\\')
    };
    // Every second part is math, but only when all of them can be.
    let math = parts.len() % 2 == 1
        && parts
            .iter()
            .skip(1)
            .step_by(2)
            .all(|m| !m.is_empty() && balanced(m));
    for (i, part) in parts.iter().enumerate() {
        if math && i % 2 == 1 {
            out.extend(["$", part, "$"]);
            continue;
        }
        if !math && i > 0 {
            out.push_str("\\$");
        }
        for c in part.chars() {
            match c {
                '&' | '%' | '#' | '_' => out.extend(['\\', c]),
                '\\' => out.push_str("\\textbackslash{}"),
                // `\{` would still count as a brace for BibTeX.
                '{' => out.push_str("\\textbraceleft{}"),
                '}' => out.push_str("\\textbraceright{}"),
                '~' => out.push_str("\\textasciitilde{}"),
                '^' => out.push_str("\\textasciicircum{}"),
                _ => out.push(c),
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_accent_table_has_pairs() {
        for (mark, letters, _) in ACCENTS {
            assert_eq!(letters.chars().count() % 2, 0, "{mark}");
            for (base, with) in pairs(letters) {
                assert!(
                    base.is_ascii_alphabetic() && !with.is_ascii(),
                    "{base}{with}"
                );
            }
        }
    }

    #[test]
    fn tex_becomes_text() {
        for (tex, want) in [
            (r#"M{\"u}ller"#, "Müller"),
            (r#"M\"{u}ller"#, "Müller"),
            (r#"M\"uller"#, "Müller"),
            (r"Garc{\'\i}a and Jos\'e", "García and José"),
            (r"Garc{\'{\i}}a", "García"),
            (r"{\v{S}}koda \v{c} \v c", "Škoda č č"),
            (r"Fran\c{c}ois, \c cx", "François, çx"),
            (r"Erd{\H{o}}s", "Erdős"),
            (r"{\L}ukasz Stra{\ss}e S{\o}ren", "Łukasz Straße Søren"),
            (r"\AA ngstr\\om", "Ångstr om"),
            (r"AT\&T 50\% \$5 a\_b", "AT&T 50% $5 a_b"),
            (r"{BERT}: {P}re-training", "BERT: Pre-training"),
            (r"The \emph{best} \LaTeX", "The best LaTeX"),
            (r"$x^{2}$ and {$\alpha$}", r"$x^{2}$ and $\alpha$"),
            ("a~b", "a b"),
            ("5$", "5$"),
            (r"\~{x}", "x\u{303}"),
            ("ends with \\", "ends with "),
            ("Ünïcode", "Ünïcode"),
        ] {
            assert_eq!(to_text(tex), want, "{tex}");
        }
    }

    #[test]
    fn text_survives_escaping() {
        for text in [
            "Plain title",
            "AT&T: 50% of $5 #1 a_b",
            "Braces { in } the \\ middle ~ ^",
            "Unbalanced }{ text",
            "On $x^2$ and $\\alpha_{i}$ & more",
            "An open $x{2$ formula",
            "Müller, Łukasz and Ångström",
        ] {
            let tex = escape(text);
            assert_eq!(to_text(&tex), text, "{tex}");
            let (open, close) = (tex.matches('{').count(), tex.matches('}').count());
            assert_eq!(open, close, "{tex}");
        }
    }

    #[test]
    fn ascii() {
        assert_eq!(
            to_ascii("Müller-Straße Łukasz Øre Š 1"),
            "MullerStrasseLukaszOreS1"
        );
        assert_eq!(to_ascii("李"), "");
    }
}
