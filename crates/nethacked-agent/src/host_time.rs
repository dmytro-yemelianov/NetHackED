//! The host's local time, which a frontend gives the session at its start:
//! C's night, moon and Friday the 13th. The engine reads no clock.

use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::session::AgentSession;

/// Local time as seconds since 1970-01-01 00:00 of the host's zone (C
/// `getlt`). The zone's offset is what `date +%z` says; where that cannot be
/// asked, UTC. A harness fixes it with `NETHACKED_TIME`, the same seconds: a
/// test of a whole program must not change with the moon.
// C: calendar.c getlt
pub fn local_now() -> i64 {
    let fixed = std::env::var("NETHACKED_TIME").ok();
    if let Some(at) = fixed.and_then(|t| t.parse().ok()) {
        return at;
    }
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    let utc = since.map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(0));
    utc + zone_offset()
}

fn zone_offset() -> i64 {
    let out = Command::new("date").arg("+%z").output().ok();
    let text = out.map(|o| String::from_utf8_lossy(&o.stdout).into_owned());
    text.and_then(|t| offset_of(t.trim())).unwrap_or(0)
}

/// The seconds of `+hhmm` or `-hhmm`.
fn offset_of(text: &str) -> Option<i64> {
    let (sign, digits) = match text.split_at_checked(1)? {
        ("+", rest) => (1, rest),
        ("-", rest) => (-1, rest),
        _ => return None,
    };
    if digits.len() != 4 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let n: i64 = digits.parse().ok()?;
    Some(sign * (n / 100 * 3600 + n % 100 * 60))
}

impl AgentSession {
    /// Starts the session's clock at the host's time: the lines it says.
    pub fn start_host_clock(&mut self) -> Vec<String> {
        self.start_clock(local_now())
    }

    /// A new game for a running client keeps its dev mode, and reads the
    /// host's clock where the old one did.
    pub(crate) fn replacing(mut self, old: &Self) -> Self {
        self.set_dev(old.dev());
        if old.world().clock.now.is_some() {
            self.start_host_clock();
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_zone_is_read_as_date_writes_it() {
        assert_eq!(offset_of("+0230"), Some(9000));
        assert_eq!(offset_of("-0500"), Some(-18000));
        assert_eq!(offset_of("UTC"), None);
    }

    #[test]
    fn a_new_game_reads_the_clock_only_where_the_old_one_did() {
        let mut old = AgentSession::new(3).unwrap();
        let fresh = |old: &AgentSession| AgentSession::new(4).unwrap().replacing(old);
        assert!(fresh(&old).world().clock.now.is_none());
        old.start_host_clock();
        assert!(fresh(&old).world().clock.now.is_some());
    }
}
