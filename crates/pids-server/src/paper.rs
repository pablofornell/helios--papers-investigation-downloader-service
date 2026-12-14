//! One scientific paper, whatever source it comes from.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use url::Url;

use crate::sources::arxiv::ArxivId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    Arxiv,
    Web,
}

/// `Paper` of the API. It is also stored with a job, and beside the PDF as JSON.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Paper {
    /// Identifies the paper in PIDS.
    pub key: String,
    pub source: Source,
    pub arxiv_id: Option<String>,
    pub version: Option<u32>,
    pub title: String,
    pub authors: Vec<String>,
    #[serde(rename = "abstract")]
    pub summary: Option<String>,
    pub published: Option<String>,
    pub updated: Option<String>,
    pub year: Option<i32>,
    pub primary_category: Option<String>,
    pub categories: Vec<String>,
    pub doi: Option<String>,
    pub journal_ref: Option<String>,
    pub comment: Option<String>,
    pub page_url: Option<String>,
    pub pdf_url: String,
}

impl Paper {
    /// A paper that is only a link to a PDF.
    pub fn web(pdf_url: &Url, title: String) -> Self {
        Self {
            key: format!("web:{}", web_hash(pdf_url.as_str())),
            source: Source::Web,
            arxiv_id: None,
            version: None,
            title,
            authors: Vec::new(),
            summary: None,
            published: None,
            updated: None,
            year: None,
            primary_category: None,
            categories: Vec::new(),
            doi: None,
            journal_ref: None,
            comment: None,
            page_url: None,
            pdf_url: pdf_url.to_string(),
        }
    }

    /// The short id that ends the file name: `1706.03762v7`, or the hash of the link.
    pub fn file_id(&self) -> String {
        let id = self.key.split_once(':').map_or(&*self.key, |(_, id)| id);
        id.replace('/', "_")
    }

    /// The id and version of an arXiv paper.
    pub fn arxiv(&self) -> Option<ArxivId> {
        let id = ArxivId::parse(self.arxiv_id.as_deref()?)?;
        Some(ArxivId {
            version: self.version,
            ..id
        })
    }
}

fn web_hash(url: &str) -> String {
    hex::encode(&Sha256::digest(url)[..8])
}

/// Text on one line, with single spaces.
pub fn one_line(text: &str) -> String {
    text.split(|c: char| c.is_whitespace() || c.is_control())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// An `http` or `https` link, or nothing: other links (`javascript:`) are not safe to show.
pub fn web_url(raw: &str) -> Option<Url> {
    Url::parse(raw.trim())
        .ok()
        .filter(|u| matches!(u.scheme(), "http" | "https") && u.host_str().is_some())
}

/// A year in which a paper can have appeared.
pub fn valid_year(year: i32) -> bool {
    (1000..=2100).contains(&year)
}
