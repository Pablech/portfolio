//! Process-local blocklist backing the scanner tarpit.
//!
//! [`TarpitState`] holds IPs that were caught probing sensitive paths,
//! each blocked for a fixed window. State is in-memory only: restarting
//! the service clears it, which is acceptable for a single-node
//! portfolio — a multi-node setup would need shared storage.

use std::collections::HashMap;
use std::sync::RwLock;
use std::time::Instant;

/// Blocking state, keyed by client IP as extracted by
/// [`crate::core::extract::ip::get_ip`].
pub struct TarpitState {
    blocked_ips: RwLock<HashMap<String, Instant>>,
}

/// How long a blocked IP stays blocked.
const BLOCK_DURATION_SECS: u64 = 3600;

impl Default for TarpitState {
    fn default() -> Self {
        Self::new()
    }
}

impl TarpitState {
    /// Creates an empty blocklist.
    pub fn new() -> Self {
        Self { blocked_ips: RwLock::new(HashMap::new()) }
    }

    /// Checks whether `ip` is currently inside the block window.
    ///
    /// Entries older than [`BLOCK_DURATION_SECS`] remain in the map (they
    /// are pruned lazily by [`TarpitState::block`]) but report as
    /// unblocked.
    ///
    /// # Panics
    ///
    /// Panics if the lock is poisoned (a writer panicked while holding it).
    pub fn is_blocked(&self, ip: &str) -> bool {
        let map = self.blocked_ips.read().unwrap();
        match map.get(ip) {
            Some(t) => t.elapsed().as_secs() < BLOCK_DURATION_SECS,
            None => false,
        }
    }

    /// Blocks `ip` for another full [`BLOCK_DURATION_SECS`] window.
    ///
    /// Expired entries are pruned on each call, keeping the map bounded
    /// by the number of distinct attackers within one hour.
    ///
    /// # Panics
    ///
    /// Panics if the lock is poisoned.
    pub fn block(&self, ip: &str) {
        let mut map = self.blocked_ips.write().unwrap();
        map.retain(|_, t| t.elapsed().as_secs() < BLOCK_DURATION_SECS);
        map.insert(ip.to_string(), Instant::now());
    }
}