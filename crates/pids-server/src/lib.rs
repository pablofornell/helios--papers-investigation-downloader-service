//! PIDS server library: finds scientific papers and downloads them to a folder.

pub mod api;
pub mod auth;
pub mod config;
pub mod db;
pub mod download;
pub mod events;
pub mod key;
pub mod logging;
pub mod names;
pub mod net;
pub mod paper;
pub mod queue;
pub mod routes;
pub mod sources;
pub mod storage;
pub mod web;
