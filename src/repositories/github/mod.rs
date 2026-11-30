//! GitHub REST integration powering the live `/app/github` content.
//!
//! [`client`] holds the authenticated REST client with its memoized
//! payload; [`structs`] holds the DTOs in both directions (GitHub API
//! responses in, curated [`RepoInfo`](crate::repositories::github::structs::RepoInfo)
//! out). See the client for the caching and fail-open contracts.

pub mod client;
pub mod structs;