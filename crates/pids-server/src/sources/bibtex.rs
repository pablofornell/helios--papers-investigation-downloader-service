//! Writes BibTeX.

use std::collections::HashSet;

use super::latex;
use crate::names::last_name;
use crate::paper::{Paper, Source};

/// Writes entries with keys that are unique in the whole text.
pub fn write<'a>(papers: impl IntoIterator<Item = &'a Paper>) -> String {
    let mut keys = HashSet::new();
    let mut out = String::new();
    for paper in papers {
        if !out.is_empty() {
            out.push('\n');
        }
        let base = key(paper);
        let mut unique = base.clone();
        let mut n = 1;
        while !keys.insert(unique.clone()) {
            n += 1;
            unique = format!("{base}-{n}");
        }
        entry(&mut out, &unique, paper);
    }
    out
}

/// `vaswani2017attention`, like the keys of Google Scholar.
fn key(paper: &Paper) -> String {
    const SMALL: [&str; 8] = ["a", "an", "the", "on", "in", "of", "for", "to"];
    let author = paper.authors.first().map(|a| last_name(a));
    let words = paper.title.split(|c: char| !c.is_alphanumeric());
    let word = words
        .map(|w| latex::to_ascii(w).to_lowercase())
        .find(|w| !w.is_empty() && !SMALL.contains(&&**w));
    let year = paper.year.map(|y| y.to_string());
    let key = [
        latex::to_ascii(author.unwrap_or_default()).to_lowercase(),
        year.unwrap_or_default(),
        word.unwrap_or_default(),
    ]
    .concat();
    if key.is_empty() {
        "paper".to_owned()
    } else {
        key
    }
}

fn entry(out: &mut String, key: &str, paper: &Paper) {
    let authors: Vec<String> = paper.authors.iter().map(|a| author(a)).collect();
    let arxiv = paper.source == Source::Arxiv;
    // For a paper from the web the link to the file is the one that can be lost.
    let url = match &paper.page_url {
        Some(page) if arxiv => page,
        _ => &paper.pdf_url,
    };
    let mut fields = vec![
        // The second braces keep the case of the title.
        ("title", format!("{{{}}}", latex::escape(&paper.title))),
        ("author", authors.join(" and ")),
        (
            "year",
            paper.year.map(|y| y.to_string()).unwrap_or_default(),
        ),
    ];
    if arxiv {
        fields.extend([
            ("eprint", paper.arxiv_id.clone().unwrap_or_default()),
            ("archiveprefix", "arXiv".to_owned()),
            (
                "primaryclass",
                paper.primary_category.clone().unwrap_or_default(),
            ),
        ]);
    }
    let note = paper.journal_ref.as_deref().unwrap_or_default();
    fields.extend([
        ("doi", raw(paper.doi.as_deref().unwrap_or_default())),
        ("note", latex::escape(note)),
        ("url", raw(url)),
    ]);
    out.push_str(&format!("@misc{{{key},\n"));
    for (name, value) in fields.iter().filter(|(_, v)| !v.is_empty()) {
        out.push_str(&format!("  {name} = {{{value}}},\n"));
    }
    out.push_str("}\n");
}

/// One name. Braces keep a name of a group, or with an "and", in one piece.
fn author(name: &str) -> String {
    let text = latex::escape(name);
    let lower = name.to_lowercase();
    let group = ["collaboration", "consortium", "team", "group"]
        .iter()
        .any(|g| lower.ends_with(g));
    if group || lower.split_whitespace().any(|w| w == "and") {
        format!("{{{text}}}")
    } else {
        text
    }
}

/// Links and DOIs are not escaped, but they must not end the value.
fn raw(value: &str) -> String {
    value
        .replace('{', "%7B")
        .replace('}', "%7D")
        .replace('\\', "%5C")
}

#[cfg(test)]
mod tests {
    use url::Url;

    use super::*;

    fn web(title: &str, authors: &[&str], year: Option<i32>) -> Paper {
        let url = Url::parse("https://example.org/a_b%20c.pdf?x={1}").unwrap();
        let mut paper = Paper::web(&url, title.to_owned());
        paper.authors = authors.iter().map(|a| (*a).to_owned()).collect();
        paper.year = year;
        paper
    }

    #[test]
    fn keys_are_unique() {
        let a = web("The Best & Only", &["Jörg Müller"], Some(2020));
        let text = write([&a, &a, &web("", &[], None), &web("李", &[], None), &a]);
        let keys: Vec<&str> = text
            .lines()
            .filter_map(|l| l.strip_prefix("@misc{")?.strip_suffix(','))
            .collect();
        assert_eq!(
            keys,
            [
                "muller2020best",
                "muller2020best-2",
                "paper",
                "paper-2",
                "muller2020best-3"
            ]
        );
    }

    #[test]
    fn entries() {
        let paper = web(
            "50% of $x^2$ {sets}",
            &["Ada Lovelace", "The ATLAS Collaboration", "Smith and Sons"],
            Some(1843),
        );
        assert_eq!(
            write([&paper]),
            "@misc{lovelace184350,\n  \
             title = {{50\\% of $x^2$ \\textbraceleft{}sets\\textbraceright{}}},\n  \
             author = {Ada Lovelace and {The ATLAS Collaboration} and {Smith and Sons}},\n  \
             year = {1843},\n  \
             url = {https://example.org/a_b%20c.pdf?x=%7B1%7D},\n}\n"
        );
    }
}
