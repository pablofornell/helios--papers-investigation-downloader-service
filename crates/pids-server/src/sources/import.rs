//! Reads what people bring from Google Scholar and from their libraries: BibTeX, and arXiv
//! ids or links, one per line. It is tolerant: a bad entry never hides the others.

use serde::Serialize;
use url::Url;

use super::SourceError;
use super::arxiv::ArxivId;
use super::latex;
use crate::paper::{one_line, valid_year, web_url};

pub const MAX_TEXT: usize = 1024 * 1024;
pub const MAX_ENTRIES: usize = 200;
const MAX_INPUT: usize = 300;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Entry {
    pub title: Option<String>,
    pub authors: Vec<String>,
    pub year: Option<i32>,
    pub doi: Option<String>,
    pub arxiv_id: Option<String>,
    pub page_url: Option<String>,
    pub pdf_url: Option<String>,
    /// The BibTeX key, or the line.
    pub input: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Import {
    pub entries: Vec<Entry>,
    /// Lines outside BibTeX that were not understood.
    pub ignored: usize,
}

pub fn read(text: &str) -> Result<Import, SourceError> {
    let invalid = |m: String| Err(SourceError::Invalid(m));
    if text.len() > MAX_TEXT {
        return invalid("The text is larger than 1 MiB.".to_owned());
    }
    let mut import = Import::default();
    let mut rest = text.trim_start_matches('\u{feff}').trim_start();
    while !rest.is_empty() {
        if let Some((kind, close, body)) = entry_start(rest) {
            let (body, after) = split_entry(body, close);
            if !matches!(&*kind, "comment" | "preamble" | "string") {
                import.entries.extend(read_entry(body));
            }
            rest = after;
        } else {
            let (line, after) = rest.split_once('\n').unwrap_or((rest, ""));
            match read_line(line.trim().trim_end_matches([',', ';'])) {
                Some(entry) => import.entries.push(entry),
                None => import.ignored += 1,
            }
            rest = after;
        }
        // Commas between entries are common in hand-made files.
        rest = rest.trim_start_matches(|c: char| c.is_whitespace() || c == ',');
        if import.entries.len() > MAX_ENTRIES {
            return invalid(format!("The text has more than {MAX_ENTRIES} entries."));
        }
    }
    if import.entries.is_empty() {
        return invalid("No paper was found in the text.".to_owned());
    }
    Ok(import)
}

// ---- lines ----

fn read_line(line: &str) -> Option<Entry> {
    let input: String = line.chars().take(MAX_INPUT).collect();
    if let Some(id) = ArxivId::parse(line) {
        return Some(Entry {
            arxiv_id: Some(id.to_string()),
            input,
            ..Entry::default()
        });
    }
    let url = web_url(line).filter(is_pdf_link)?;
    Some(Entry {
        pdf_url: Some(url.to_string()),
        input,
        ..Entry::default()
    })
}

/// Whether a link looks like one to a PDF file. Only a guess: the download checks it.
pub fn is_pdf_link(url: &Url) -> bool {
    let path = url.path().trim_end_matches('/').to_ascii_lowercase();
    path.ends_with(".pdf") || path.split('/').any(|s| matches!(s, "pdf" | "pdfdirect"))
}

// ---- BibTeX ----

/// `@article{` at the start of the text: the kind, the brace that ends it, and what follows.
fn entry_start(text: &str) -> Option<(String, char, &str)> {
    let text = text.strip_prefix('@')?;
    let end = text.find(|c: char| !c.is_ascii_alphabetic())?;
    let rest = text[end..].trim_start();
    let close = match rest.chars().next()? {
        '{' => '}',
        '(' => ')',
        _ => return None,
    };
    (end > 0).then(|| (text[..end].to_ascii_lowercase(), close, &rest[1..]))
}

/// Splits after the brace that ends the entry. When it is missing, the entry ends before
/// the next one that starts on a new line.
fn split_entry(body: &str, close: char) -> (&str, &str) {
    let mut depth = 0usize;
    let mut escaped = false;
    // Only spaces since the last line end.
    let mut line_start = false;
    for (i, c) in body.char_indices() {
        let at_start = std::mem::replace(&mut line_start, false);
        match c {
            _ if escaped => {
                escaped = false;
                continue;
            }
            '\\' => escaped = true,
            _ if c == close && depth == 0 => return (&body[..i], &body[i + 1..]),
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            '\n' => line_start = true,
            '@' if at_start && entry_start(&body[i..]).is_some() => return body.split_at(i),
            _ => line_start = at_start && c.is_whitespace(),
        }
    }
    (body, "")
}

fn read_entry(body: &str) -> Option<Entry> {
    let (key, mut rest) = body.split_once(',').unwrap_or((body, ""));
    let mut fields: Vec<(String, &str)> = Vec::new();
    while let Some((name, after)) = rest.split_once('=') {
        let (value, after) = read_value(after);
        // After a broken field the name can have more before it.
        let name = name.rsplit([',', '\n']).next().unwrap_or_default().trim();
        fields.push((name.to_ascii_lowercase(), value));
        rest = after;
    }
    let field = |names: &[&str]| {
        let mut values = names
            .iter()
            .filter_map(|n| fields.iter().find(|(name, _)| name == n));
        values.find_map(|(_, v)| Some(*v).filter(|v| !v.trim().is_empty()))
    };
    let text = |names: &[&str]| {
        field(names)
            .map(|v| one_line(&latex::to_text(v)))
            .filter(|t| !t.is_empty())
    };
    let urls: Vec<Url> = ["url", "pdf", "link", "howpublished", "note", "ee"]
        .iter()
        .filter_map(|n| field(&[n]).and_then(find_url))
        .collect();
    let pdf = urls.iter().find(|u| is_pdf_link(u));
    let page = urls.iter().find(|u| !is_pdf_link(u));
    let year = text(&["year", "date"]).and_then(|y| {
        let digits: String = y.chars().filter(char::is_ascii_digit).take(4).collect();
        digits.parse().ok().filter(|y| valid_year(*y))
    });
    let entry = Entry {
        title: text(&["title"]),
        authors: field(&["author", "editor"])
            .map(split_authors)
            .unwrap_or_default(),
        year,
        doi: field(&["doi"]).map(plain_link).and_then(|d| clean_doi(&d)),
        arxiv_id: find_arxiv(&fields, &urls).map(|id| id.to_string()),
        page_url: page.map(Url::to_string),
        pdf_url: pdf.map(Url::to_string),
        input: one_line(key).chars().take(MAX_INPUT).collect(),
    };
    let useful = entry.title.is_some() || entry.arxiv_id.is_some() || entry.pdf_url.is_some();
    useful.then_some(entry)
}

/// The value after a `=`, without its marks, and what follows its comma.
fn read_value(text: &str) -> (&str, &str) {
    let text = text.trim_start();
    let quoted = text.starts_with('"');
    let mut depth = 0usize;
    let mut escaped = false;
    let mut end = text.len();
    for (i, c) in text.char_indices() {
        match c {
            _ if escaped => {
                escaped = false;
                continue;
            }
            '\\' => escaped = true,
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            '"' if quoted && i > 0 && depth == 0 => {
                end = i + 1;
                break;
            }
            ',' if !quoted && depth == 0 => {
                end = i;
                break;
            }
            _ => {}
        }
    }
    let value = text[..end].trim();
    let inner = match value.as_bytes() {
        [b'{', .., b'}'] | [b'"', .., b'"'] => &value[1..value.len() - 1],
        _ => value.trim_start_matches(['{', '"']),
    };
    (inner, &text[end..])
}

/// Splits at each ` and ` outside braces.
fn split_authors(value: &str) -> Vec<String> {
    let mut names = vec![String::new()];
    let mut depth = 0i32;
    for word in value.split_whitespace() {
        if depth == 0 && word.eq_ignore_ascii_case("and") {
            names.push(String::new());
            continue;
        }
        let count = |brace| word.matches(brace).count() as i32;
        depth = (depth + count('{') - count('}')).max(0);
        if let Some(name) = names.last_mut() {
            name.push(' ');
            name.push_str(word);
        }
    }
    names
        .iter()
        .map(|n| one_line(&latex::to_text(n)))
        .filter(|n| !n.is_empty() && n != "others")
        .collect()
}

/// A link or DOI is raw text, but many programs escape it as if it were not.
fn plain_link(value: &str) -> String {
    value
        .replace(['{', '}'], "")
        .replace("\\_", "_")
        .replace("\\%", "%")
        .replace("\\&", "&")
        .replace("\\#", "#")
        .replace("\\~", "~")
}

fn clean_doi(doi: &str) -> Option<String> {
    let start = doi.find("10.")?;
    let doi = doi[start..].split_whitespace().next()?;
    (doi.contains('/') && doi.len() <= 300).then(|| doi.to_owned())
}

/// The first link in a value such as `\url{https://example.org}`.
fn find_url(value: &str) -> Option<Url> {
    let value = plain_link(value);
    let start = value.find("http://").or_else(|| value.find("https://"))?;
    web_url(value[start..].split_whitespace().next()?)
}

fn find_arxiv(fields: &[(String, &str)], urls: &[Url]) -> Option<ArxivId> {
    let value = |name: &str| {
        let field = fields.iter().find(|(n, _)| n == name);
        field.map(|(_, v)| plain_link(v).trim().to_owned())
    };
    let prefix = value("archiveprefix").or_else(|| value("eprinttype"));
    if prefix.is_none_or(|p| p.is_empty() || p.eq_ignore_ascii_case("arxiv"))
        && let Some(id) = value("eprint").and_then(|v| ArxivId::parse(&v))
    {
        return Some(id);
    }
    let named = ["arxivid", "arxiv", "doi"];
    if let Some(id) = named
        .iter()
        .find_map(|n| value(n).and_then(|v| ArxivId::parse(&v)))
    {
        return Some(id);
    }
    // `arXiv preprint arXiv:1706.03762`, `arXiv preprint hep-th/9711200`
    let places = ["journal", "volume", "note", "howpublished", "publisher"];
    let said = places.iter().filter_map(|n| value(n)).find_map(|text| {
        let about_arxiv = text.to_ascii_lowercase().contains("arxiv");
        let mut words = text.split([' ', ',', ';', '(', ')', '[', ']']);
        about_arxiv.then(|| words.find_map(|w| ArxivId::parse(w.trim_end_matches('.'))))?
    });
    said.or_else(|| urls.iter().find_map(ArxivId::from_url))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paper::Paper;
    use crate::sources::bibtex;

    fn one(text: &str) -> Entry {
        let import = read(text).unwrap();
        assert_eq!((import.entries.len(), import.ignored), (1, 0), "{text}");
        import.entries.into_iter().next().unwrap()
    }

    #[test]
    fn the_bibtex_of_scholar() {
        let entry = one(
            "@article{vaswani2017attention,\n  title={Attention is all you need},\n  \
             author={Vaswani, Ashish and Shazeer, Noam and others},\n  \
             journal={arXiv preprint arXiv:1706.03762},\n  year={2017}\n}\n",
        );
        assert_eq!(
            entry,
            Entry {
                title: Some("Attention is all you need".to_owned()),
                authors: vec!["Vaswani, Ashish".to_owned(), "Shazeer, Noam".to_owned()],
                year: Some(2017),
                arxiv_id: Some("1706.03762".to_owned()),
                input: "vaswani2017attention".to_owned(),
                ..Entry::default()
            }
        );
    }

    #[test]
    fn many_ways_to_write_an_entry() {
        let entry = one(
            "@InProceedings ( key1 , Title = \"The {\\\"U}ber \\\"{o} \\& {B}ERT {\\\"}\",\n\
             AUTHOR = {M{\\\"u}ller, J{\\\"o}rg AND {Smith and Sons}}, year = 1999,\n month = jan,\n\
             url = {https://example.org/a\\_b.pdf}, doi = \"https://doi.org/10.1000/a_b\" )",
        );
        assert_eq!(entry.title.as_deref(), Some("The Über ö & BERT \""));
        assert_eq!(entry.authors, ["Müller, Jörg", "Smith and Sons"]);
        assert_eq!(entry.year, Some(1999));
        assert_eq!(
            entry.pdf_url.as_deref(),
            Some("https://example.org/a_b.pdf")
        );
        assert_eq!(entry.doi.as_deref(), Some("10.1000/a_b"));
        assert_eq!(entry.input, "key1");
    }

    #[test]
    fn arxiv_ids_in_fields() {
        for (fields, want) in [
            (
                "eprint={1706.03762v2}, archivePrefix={arXiv}",
                Some("1706.03762v2"),
            ),
            ("eprint={1706.03762}", Some("1706.03762")),
            ("eprint={1234567}, archiveprefix={pubmed}", None),
            (
                "journal={arXiv preprint hep-th/9711200}",
                Some("hep-th/9711200"),
            ),
            (
                "journal={CoRR}, volume={abs/1706.03762}, url={http://arxiv.org/abs/1706.03762}",
                Some("1706.03762"),
            ),
            ("doi={10.48550/arXiv.1706.03762}", Some("1706.03762")),
            (
                "howpublished={\\url{https://arxiv.org/pdf/1706.03762.pdf}}",
                Some("1706.03762"),
            ),
            ("journal={Nature}, volume={1706.03762}", None),
            (
                "note=\"Draft (2017), arXiv:1706.03762.\"",
                Some("1706.03762"),
            ),
        ] {
            let entry = one(&format!("@misc{{k, title={{T}}, {fields}}}"));
            assert_eq!(entry.arxiv_id.as_deref(), want, "{fields}");
        }
    }

    #[test]
    fn lines_and_entries_mixed() {
        let import = read(
            "\u{feff}1706.03762\r\n\r\nhttps://arxiv.org/abs/cond-mat/0011267v1\n\
             @comment{ignored {x} text}\n@string{a = \"b\"}\nnot a paper\n\
             https://example.org/paper.PDF?x=1\nhttps://example.org/page\n\
             @misc{a, title={One}}, @misc{b, title={Two}} https://openreview.net/pdf?id=1\n\
             javascript:alert(1)//.pdf\n@misc{empty}\n",
        )
        .unwrap();
        let found: Vec<&str> = import.entries.iter().map(|e| &*e.input).collect();
        assert_eq!(
            found,
            [
                "1706.03762",
                "https://arxiv.org/abs/cond-mat/0011267v1",
                "https://example.org/paper.PDF?x=1",
                "a",
                "b",
                "https://openreview.net/pdf?id=1",
            ]
        );
        assert_eq!(import.ignored, 3);
    }

    #[test]
    fn a_broken_entry_does_not_hide_the_next() {
        let import = read(
            "@misc{a, title={Open {brace}, year={2001}\n\n@misc{b, title={Two}, year=2002}\n\
             @misc{c, title = , year = {2003}, title={x}\n@misc{d, title=\"Four",
        )
        .unwrap();
        let found: Vec<_> = import.entries.iter().map(|e| (&*e.input, e.year)).collect();
        assert!(found.contains(&("b", Some(2002))), "{found:?}");
        assert!(found.contains(&("d", None)), "{found:?}");
        assert!(found.iter().any(|(k, _)| *k == "a"), "{found:?}");
    }

    #[test]
    fn limits() {
        assert!(read("").is_err());
        assert!(read("nothing here\n").is_err());
        assert!(read(&"1706.03762\n".repeat(MAX_ENTRIES)).is_ok());
        assert!(read(&"1706.03762\n".repeat(MAX_ENTRIES + 1)).is_err());
        assert!(read(&" ".repeat(MAX_TEXT + 1)).is_err());
        // Strange input must end, and fast.
        for text in [
            "@",
            "@a{",
            "@misc{a, title={",
            "@misc{a,=,=,=",
            "\\",
            "{{{{",
        ] {
            let _ = read(&text.repeat(5000));
        }
    }

    #[test]
    fn the_time_grows_with_the_length_only() {
        let start = std::time::Instant::now();
        let open = "@misc{a, title={x} y";
        for (first, text) in [
            (open, "\n"),
            (open, "\n \t"),
            (open, "\n@"),
            (open, "\n@a"),
            (open, "\n@string{"),
            (open, "=,"),
            (open, "="),
            (open, "{"),
            ("@misc{a, title={", "$\\\\"),
            ("@misc{a, title={", "\\'{"),
            ("@misc{a, title={", "\\x "),
            ("@misc{a, author={", "a and {"),
            ("@misc{a, note={", "arxiv "),
            ("", "@"),
            ("", "@a "),
            ("", "\n@a{\n"),
        ] {
            let count = (MAX_TEXT - first.len()) / text.len();
            let _ = read(&format!("{first}{}", text.repeat(count)));
        }
        // One of these took minutes when the time was quadratic.
        assert!(start.elapsed().as_secs() < 60, "{:?}", start.elapsed());
    }

    #[test]
    fn exported_entries_come_back() {
        let url = Url::parse("https://example.org/x_y%20z.pdf?a=1&b=2").unwrap();
        let mut web = Paper::web(&url, "50% of $x^2$ {sets} & \\ ~ #1_a".to_owned());
        web.authors = vec![
            "Jörg Müller".to_owned(),
            "The ATLAS Collaboration".to_owned(),
            "Smith and Sons".to_owned(),
        ];
        web.year = Some(2020);
        web.doi = Some("10.1000/a_b(1)<2>".to_owned());
        let mut arxiv = web.clone();
        arxiv.source = crate::paper::Source::Arxiv;
        arxiv.arxiv_id = Some("cond-mat/0011267".to_owned());
        arxiv.page_url = Some("https://arxiv.org/abs/cond-mat/0011267v1".to_owned());
        let import = read(&bibtex::write([&web, &arxiv])).unwrap();
        assert_eq!((import.entries.len(), import.ignored), (2, 0));
        for entry in &import.entries {
            assert_eq!(entry.title.as_deref(), Some(&*web.title));
            assert_eq!(entry.authors, web.authors);
            assert_eq!((entry.year, &entry.doi), (web.year, &web.doi));
        }
        assert_eq!(import.entries[0].pdf_url.as_deref(), Some(url.as_str()));
        assert_eq!(import.entries[0].arxiv_id, None);
        assert_eq!(
            import.entries[1].arxiv_id.as_deref(),
            Some("cond-mat/0011267")
        );
    }
}
