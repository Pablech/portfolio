//! Pablech-dev portfolio site — an Axum-based web server hosting a
//! personal portfolio, discovery files and a real-time games backend.
//!
//! # Architecture
//!
//! The crate is divided into five top-level modules:
//!
//! - [`state`]: shared [`state::AppState`] consumed by all handlers.
//! - [`app`]: router construction, middleware stack and rate limits.
//! - [`handlers`]: HTTP handlers, unified behind a `/app/:kind` dispatch.
//! - [`core`]: cross-cutting infrastructure (env settings, logging,
//!   security headers, scanner tarpit, DDoS protection).
//! - [`repositories`]: outbound clients (GitHub, generic HTTP).
//! - [`games`]: real-time multiplayer game rooms over WebSocket
//!   (Battleship, Connect 4) with seats, tokens and CPU agents.
//!
//! # Design principles
//!
//! All business-facing errors are returned as structured bodies from the
//! backend itself; the frontend never interprets status codes. Dynamic
//! content is cached briefly, static assets for 24h, and embedded statics
//! (help texts, security.txt, sitemap) for the lifetime of the process.
//!
//! The whole API surface is intentionally public — this repository serves
//! as a portfolio. Only `.env` and `/static` are kept out of version
//! control.

#![allow(rustdoc::private_intra_doc_links)]

pub mod state;
pub mod app;
pub mod handlers;
pub mod repositories;
pub mod core;
pub mod games;