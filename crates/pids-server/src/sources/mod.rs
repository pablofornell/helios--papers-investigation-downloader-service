//! Where papers come from: one module per source. They turn their answers into
//! [`Paper`](crate::paper::Paper)s or into entries from which the client makes one.

pub mod arxiv;
pub mod bibtex;
pub mod import;
mod latex;
pub mod scholar;

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use axum::http::StatusCode;
use reqwest::Response;

use crate::net;

/// Why a source gave no answer. The messages never contain text of the source.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SourceError {
    #[error("{0}")]
    Invalid(String),
    #[error("{message}")]
    RateLimited { message: String, retry_after: u64 },
    #[error("{0}")]
    Unavailable(String),
    #[error("SerpApi does not accept the key.")]
    KeyRefused,
}

/// Longest text of one search field, in characters.
const MAX_TEXT: usize = 300;
/// Largest answer of an API that is read.
const MAX_ANSWER: usize = 16 * 1024 * 1024;

/// The name and the message when a request got no answer. Says nothing about the URL,
/// which can hold a key.
fn transport_error(name: &str, e: &reqwest::Error) -> SourceError {
    SourceError::Unavailable(if e.is_timeout() {
        format!("{name} did not answer in time.")
    } else {
        format!("Could not reach {name}.")
    })
}

fn status_error(name: &str, status: StatusCode) -> SourceError {
    SourceError::Unavailable(format!("{name} answered with status {}.", status.as_u16()))
}

fn unusable(name: &str) -> SourceError {
    SourceError::Unavailable(format!("{name} gave an answer that is not usable."))
}

/// The body of an answer as text, with a size limit.
async fn read_text(name: &str, mut response: Response) -> Result<String, SourceError> {
    let mut body = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|e| transport_error(name, &e))?
    {
        if body.len() + chunk.len() > MAX_ANSWER {
            return Err(unusable(name));
        }
        body.extend_from_slice(&chunk);
    }
    String::from_utf8(body).map_err(|_| unusable(name))
}

fn check_text(name: &str, text: &str) -> Result<(), SourceError> {
    if text.chars().count() > MAX_TEXT {
        return Err(SourceError::Invalid(format!(
            "{name} has more than {MAX_TEXT} characters."
        )));
    }
    Ok(())
}

fn check_years(from: Option<i32>, to: Option<i32>) -> Result<(), SourceError> {
    if from.iter().chain(&to).any(|y| !(1900..=2100).contains(y)) {
        return Err(SourceError::Invalid(
            "A year must be between 1900 and 2100.".to_owned(),
        ));
    }
    if from.zip(to).is_some_and(|(from, to)| from > to) {
        return Err(SourceError::Invalid(
            "The first year is after the last one.".to_owned(),
        ));
    }
    Ok(())
}

/// A bounded cache. When it is full, the oldest entry goes.
struct Cache<V> {
    ttl: Duration,
    max: usize,
    entries: Mutex<HashMap<String, (Instant, V)>>,
}

impl<V: Clone> Cache<V> {
    fn new(ttl: Duration, max: usize) -> Self {
        Self {
            ttl,
            max,
            entries: Mutex::default(),
        }
    }

    fn get(&self, key: &str) -> Option<V> {
        let entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
        entries
            .get(key)
            .filter(|(at, _)| at.elapsed() < self.ttl)
            .map(|(_, v)| v.clone())
    }

    fn put(&self, key: String, value: V) {
        let mut entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
        if entries.len() >= self.max && !entries.contains_key(&key) {
            let oldest = entries.iter().min_by_key(|(_, (at, _))| *at);
            if let Some(oldest) = oldest.map(|(k, _)| k.clone()) {
                entries.remove(&oldest);
            }
        }
        entries.insert(key, (Instant::now(), value));
    }
}

/// The wait after a 429 or 503 of an API.
fn pause_of(response: &Response) -> Option<u64> {
    let limited = matches!(response.status().as_u16(), 429 | 503);
    limited.then(|| net::retry_after(response.headers()).unwrap_or(0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cache_is_bounded_and_forgets() {
        let cache = Cache::new(Duration::from_secs(60), 2);
        for key in ["a", "b", "c"] {
            cache.put(key.to_owned(), key);
            std::thread::sleep(Duration::from_millis(2));
        }
        assert_eq!(
            [cache.get("a"), cache.get("b"), cache.get("c")],
            [None, Some("b"), Some("c")]
        );
        let cache = Cache::new(Duration::ZERO, 2);
        cache.put("a".to_owned(), 1);
        assert_eq!(cache.get("a"), None);
    }
}
