//! Auto clear timing and display text. No Windows calls, so it is all unit tested.

pub const MAX_COUNT: u32 = 999;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Unit {
    Hours,
    Days,
    Weeks,
}

impl Unit {
    pub const ALL: [Unit; 3] = [Unit::Hours, Unit::Days, Unit::Weeks];

    pub fn from_index(index: u32) -> Option<Unit> {
        Self::ALL.get(index as usize).copied()
    }

    pub fn seconds(self) -> u64 {
        match self {
            Unit::Hours => 3600,
            Unit::Days => 86_400,
            Unit::Weeks => 604_800,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Unit::Hours => "hours",
            Unit::Days => "days",
            Unit::Weeks => "weeks",
        }
    }
}

/// Times are seconds since 1970.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Schedule {
    pub enabled: bool,
    pub count: u32,
    pub unit: Unit,
    pub last: u64,
}

impl Schedule {
    pub const OFF: Schedule = Schedule { enabled: false, count: 1, unit: Unit::Weeks, last: 0 };

    pub fn next_due(&self) -> u64 {
        self.last + self.count as u64 * self.unit.seconds()
    }

    pub fn is_due(&self, now: u64) -> bool {
        self.enabled && now >= self.next_due()
    }

    pub fn menu_text(&self) -> String {
        if !self.enabled {
            return "Auto clear: off...".into();
        }
        if self.count == 1 {
            return format!("Auto clear: every {}...", self.unit.name().trim_end_matches('s'));
        }
        format!("Auto clear: every {} {}...", self.count, self.unit.name())
    }

    pub fn countdown(&self, now: u64) -> Option<String> {
        if !self.enabled {
            return None;
        }
        let left = self.next_due().saturating_sub(now);
        let (n, unit) = if left < 3600 {
            (left.div_ceil(60), "minute")
        } else if left < 2 * 86_400 {
            (left.div_ceil(3600), "hour")
        } else {
            (left.div_ceil(86_400), "day")
        };
        Some(match n {
            0 => "Auto clear due now".into(),
            1 => format!("Auto clear in 1 {unit}"),
            _ => format!("Auto clear in {n} {unit}s"),
        })
    }
}

pub fn describe(items: i64, bytes: i64) -> String {
    match items {
        0 => "Recycle Bin: empty".into(),
        1 => format!("Recycle Bin: 1 item, {}", format_size(bytes)),
        _ => format!("Recycle Bin: {} items, {}", thousands(items), format_size(bytes)),
    }
}

fn thousands(n: i64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

fn format_size(bytes: i64) -> String {
    const UNITS: [&str; 5] = ["bytes", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    let decimals = if unit == 0 || value >= 100.0 { 0 } else { 1 };
    format!("{value:.decimals$} {}", UNITS[unit])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn every(count: u32, unit: Unit) -> Schedule {
        Schedule { enabled: true, count, unit, last: 1_000_000 }
    }

    #[test]
    fn due_exactly_after_interval() {
        for (unit, secs) in [(Unit::Hours, 3600), (Unit::Days, 86_400), (Unit::Weeks, 604_800)] {
            let s = every(3, unit);
            assert!(!s.is_due(1_000_000));
            assert!(!s.is_due(1_000_000 + 3 * secs - 1));
            assert!(s.is_due(1_000_000 + 3 * secs));
        }
    }

    #[test]
    fn never_due_when_off() {
        assert!(!Schedule::OFF.is_due(u64::MAX));
        assert_eq!(Schedule::OFF.countdown(0), None);
    }

    #[test]
    fn menu_text() {
        assert_eq!(Schedule::OFF.menu_text(), "Auto clear: off...");
        assert_eq!(every(1, Unit::Days).menu_text(), "Auto clear: every day...");
        assert_eq!(every(12, Unit::Hours).menu_text(), "Auto clear: every 12 hours...");
    }

    #[test]
    fn countdown_text() {
        let s = every(1, Unit::Weeks);
        assert_eq!(s.countdown(s.last).unwrap(), "Auto clear in 7 days");
        assert_eq!(s.countdown(s.next_due() - 7200).unwrap(), "Auto clear in 2 hours");
        assert_eq!(s.countdown(s.next_due() - 30).unwrap(), "Auto clear in 1 minute");
        assert_eq!(s.countdown(s.next_due() + 5).unwrap(), "Auto clear due now");
    }

    #[test]
    fn descriptions() {
        assert_eq!(describe(0, 0), "Recycle Bin: empty");
        assert_eq!(describe(1, 512), "Recycle Bin: 1 item, 512 bytes");
        assert_eq!(describe(12, 356_515_840), "Recycle Bin: 12 items, 340 MB");
        assert_eq!(describe(1_234_567, 2048), "Recycle Bin: 1,234,567 items, 2.0 KB");
    }

    #[test]
    fn unit_indexes() {
        assert_eq!(Unit::from_index(2), Some(Unit::Weeks));
        assert_eq!(Unit::from_index(3), None);
    }
}
