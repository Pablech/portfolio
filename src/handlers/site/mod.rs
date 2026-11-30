//! Concrete handlers and embedded content of the site.
//!
//! Submodules split along two axes:
//!
//! - **Handlers with logic**: [`home`] (Askama page render), [`email`]
//!   (SMTP contact form), [`game`] (game-room REST entry points),
//! - **Embedded content**: [`about`], [`help`], [`keys`], [`links`],
//!   [`resume`] — compile-time constants assembled once into the
//!   terminal-ready strings served by
//!   [`crate::handlers::registry::serve`].

pub mod home;
pub mod about;
pub mod help;
pub mod keys;
pub mod resume;
pub mod email;
pub mod game;
pub mod links;