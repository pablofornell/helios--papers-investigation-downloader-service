//! Names of files and folders. The text comes from strangers, so these are strict.

use crate::paper::Paper;

/// Longest name without its extension, in bytes.
const MAX_STEM: usize = 180;

/// The folder of a paper below the paper folder: its year.
pub fn folder(paper: &Paper) -> String {
    match paper.year {
        Some(year) if (0..=9999).contains(&year) => format!("{year:04}"),
        _ => "undated".to_owned(),
    }
}

/// `Vaswani 2017 - Attention Is All You Need [1706.03762v7]`, without an extension. The
/// end in brackets is always whole, so two papers never have the same name.
pub fn file_stem(paper: &Paper) -> String {
    let author = paper.authors.first().map(|a| clean(last_name(a)));
    let year = paper.year.map(|y| y.to_string());
    let before: Vec<String> = author
        .into_iter()
        .chain(year)
        .filter(|p| !p.is_empty())
        .collect();
    let title = clean(&paper.title);
    let text = if before.is_empty() || title.is_empty() {
        format!("{}{title}", before.join(" "))
    } else {
        format!("{} - {title}", before.join(" "))
    };
    let id = format!("[{}]", clean(&paper.file_id()));
    let room = MAX_STEM.saturating_sub(id.len() + 1);
    let text = cut(&text, room).trim_end();
    if text.is_empty() {
        id
    } else {
        format!("{text} {id}")
    }
}

fn cut(text: &str, max: usize) -> &str {
    let mut end = max.min(text.len());
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

/// Characters that cannot be seen, or that change the order of the others.
fn is_hidden(c: char) -> bool {
    matches!(c,
        '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}'
        | '\u{2060}'..='\u{206f}' | '\u{feff}' | '\u{fff0}'..='\u{fffb}' | '\u{e0000}'..='\u{e007f}')
}

/// Text for a name on every common file system: no separators and none of the characters
/// that Windows and SMB refuse, no dots at the start, no dots or spaces at the end.
fn clean(text: &str) -> String {
    let kept: String = text
        .chars()
        .filter(|c| !is_hidden(*c))
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => ' ',
            c if c.is_control() => ' ',
            c => c,
        })
        .collect();
    let words: Vec<&str> = kept.split_whitespace().collect();
    words
        .join(" ")
        .trim_start_matches(['.', ' '])
        .trim_end_matches(['.', ' '])
        .to_owned()
}

/// The last name in `Ashish Vaswani`, `Vaswani, Ashish`, `Laurens van der Maaten` or
/// `John Smith Jr.`. The name of a group stays whole.
pub fn last_name(name: &str) -> &str {
    let name = name.trim();
    if let Some((last, _)) = name.split_once(',') {
        return last.trim();
    }
    if name.ends_with("Collaboration") || name.ends_with("Consortium") {
        return name;
    }
    let start_of = |word: &str| word.as_ptr() as usize - name.as_ptr() as usize;
    let mut words: Vec<&str> = name.split_whitespace().collect();
    while words.len() > 1
        && matches!(
            words[words.len() - 1].trim_end_matches('.'),
            "Jr" | "Sr" | "II" | "III" | "IV"
        )
    {
        words.pop();
    }
    let Some(last) = words.pop() else {
        return name;
    };
    let mut start = start_of(last);
    let end = start + last.len();
    // `van der`, `de la`: small words before the last name, but never the first name.
    while words.len() > 1
        && let Some(word) = words.pop()
        && word.chars().all(|c| c.is_lowercase() || c == '\'')
    {
        start = start_of(word);
    }
    &name[start..end]
}

#[cfg(test)]
mod tests {
    use url::Url;

    use super::*;
    use crate::paper::Source;

    fn arxiv(title: &str, author: Option<&str>, year: Option<i32>, id: &str) -> Paper {
        let url = Url::parse("https://arxiv.org/").unwrap();
        Paper {
            key: format!("arxiv:{id}"),
            source: Source::Arxiv,
            authors: author.map(str::to_owned).into_iter().collect(),
            year,
            ..Paper::web(&url, title.to_owned())
        }
    }

    #[test]
    fn last_names() {
        for (name, want) in [
            ("Ashish Vaswani", "Vaswani"),
            ("Vaswani, Ashish", "Vaswani"),
            ("A Vaswani", "Vaswani"),
            ("Laurens van der Maaten", "van der Maaten"),
            ("John Smith Jr.", "Smith"),
            ("de Sitter", "Sitter"),
            ("Plato", "Plato"),
            (
                "LIGO Scientific Collaboration",
                "LIGO Scientific Collaboration",
            ),
            ("", ""),
        ] {
            assert_eq!(last_name(name), want, "{name}");
        }
    }

    #[test]
    fn stems() {
        let title = "Attention Is All You Need";
        for (paper, want) in [
            (
                arxiv(title, Some("Ashish Vaswani"), Some(2017), "1706.03762v7"),
                "Vaswani 2017 - Attention Is All You Need [1706.03762v7]",
            ),
            (
                arxiv("A/B: \"C\"?\n<D>..", None, Some(2000), "cond-mat/0011267v1"),
                "2000 - A B C D [cond-mat_0011267v1]",
            ),
            (
                arxiv("..hidden", None, None, "1706.03762v1"),
                "hidden [1706.03762v1]",
            ),
            (
                arxiv("../../etc/passwd\0x", Some("../.."), None, "1706.03762v1"),
                "etc passwd x [1706.03762v1]",
            ),
            (
                arxiv("a\u{202e}fdp.exe\u{200b}", None, None, "1706.03762v1"),
                "afdp.exe [1706.03762v1]",
            ),
            (arxiv("", None, None, "1706.03762v1"), "[1706.03762v1]"),
        ] {
            assert_eq!(file_stem(&paper), want);
        }
        let web = Paper::web(
            &Url::parse("https://example.org/a.pdf").unwrap(),
            "T".to_owned(),
        );
        let stem = file_stem(&web);
        assert!(stem.starts_with("T [") && stem.len() == 2 + 18, "{stem}");
    }

    #[test]
    fn long_names_are_cut_before_the_id() {
        for title in ["x".repeat(500), "é".repeat(300), "漢字 ".repeat(200)] {
            let paper = arxiv(&title, Some("Ann Other"), Some(2020), "2001.00001v12");
            let stem = file_stem(&paper);
            assert!(
                stem.len() <= MAX_STEM && stem.len() > MAX_STEM - 6,
                "{stem}"
            );
            assert!(stem.ends_with(" [2001.00001v12]"), "{stem}");
        }
    }

    #[test]
    fn folders() {
        assert_eq!(folder(&arxiv("", None, Some(2017), "x")), "2017");
        assert_eq!(folder(&arxiv("", None, None, "x")), "undated");
        assert_eq!(folder(&arxiv("", None, Some(-5), "x")), "undated");
    }
}
