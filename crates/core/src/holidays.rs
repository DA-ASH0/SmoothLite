//! Belgian civil dates. No locale inference, calendar imports or user events.
//! Source links, scope and refresh checklist in docs/DESIGN.md.
use crate::date::Date;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Public,
    Bank,
    RegionalWeekend,
    Confirmed,
    Estimate,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Public => "Public holiday",
            Self::Bank => "Bank closure",
            Self::RegionalWeekend => "Regional bank day",
            Self::Confirmed => "EMB confirmed",
            Self::Estimate => "Tentative",
        }
    }
}

pub type Entry = (Kind, &'static str);

// Gregorian Easter (Meeus/Jones/Butcher). Compare dates, never UTC instants.
fn easter(y: i32) -> Date {
    let a = y % 19;
    let (b, c) = (y / 100, y % 100);
    let g = (b - (b + 8) / 25 + 1) / 3;
    let h = (19 * a + b - b / 4 - g + 15) % 30;
    let l = (32 + 2 * (b % 4) + 2 * (c / 4) - h - c % 4) % 7;
    let n = h + l - 7 * ((a + 11 * h + 22 * l) / 451) + 114;
    Date::new(y, (n / 31) as u8, (n % 31 + 1) as u8)
}

fn public(d: Date) -> Option<&'static str> {
    if !(1974..=9999).contains(&d.y) {
        return None;
    }
    Some(match (d.m, d.d) {
        (1, 1) => "New Year’s Day",
        (5, 1) => "Labour Day",
        (7, 21) => "National Day",
        (8, 15) => "Assumption",
        (11, 1) => "All Saints’ Day",
        (11, 11) => "Armistice Day",
        (12, 25) => "Christmas Day",
        _ => return None,
    })
}

fn movable(d: Date) -> Option<&'static str> {
    if !(1974..=9999).contains(&d.y) {
        return None;
    }
    match d.days() - easter(d.y).days() {
        1 => Some("Easter Monday"),
        39 => Some("Ascension Day"),
        50 => Some("Whit Monday"),
        _ => None,
    }
}

pub fn coverage(y: i32) -> Option<&'static str> {
    match y {
        2026 | 2027 => None,
        2028 => Some("Islamic dates unavailable"),
        1974..=9999 => Some("Public holidays only"),
        _ => Some("Holiday data unavailable"),
    }
}

pub fn entries(d: Date) -> Vec<Entry> {
    use Kind::*;
    let mut result = Vec::new();
    if let Some(name) = public(d) {
        result.push((Public, name));
    }
    if let Some(name) = movable(d) {
        result.push((Public, name));
    }
    let md = u16::from(d.m) * 100 + u16::from(d.d);
    if let Some(bank) = branch(d.y, md) {
        result.push(bank);
    }
    if let Some(entry) = observance(d.y, md) {
        result.push(entry);
    }
    result
}

fn branch(year: i32, md: u16) -> Option<Entry> {
    use Kind::*;

    // Febelfin branch dates, not employer substitutions or digital outages.
    Some(match (year, md) {
        (2026, 403) | (2027, 326) | (2028, 414) => (Bank, "Good Friday"),
        (2026, 515) | (2027, 507) | (2028, 526) => (Bank, "Day after Ascension"),
        (2028, 1226) => (Bank, "Boxing Day"),
        (2026 | 2027, 711) => (RegionalWeekend, "Dutch area only · No fixed substitute"),
        (2026, 927) => (RegionalWeekend, "French area only · No fixed substitute"),
        (2028, 711) => (Bank, "Dutch-language area only · Brussels open"),
        (2027 | 2028, 927) => (Bank, "French-language area only · Brussels open"),
        (2026, 101 | 406 | 501 | 514 | 525 | 721 | 1111 | 1225)
        | (2027, 101 | 329 | 506 | 517 | 721 | 1101 | 1111)
        | (2028, 417 | 501 | 525 | 605 | 721 | 815 | 1101 | 1225) => (Bank, "Branches closed nationwide"),
        _ => return None,
    })
}

fn observance(year: i32, md: u16) -> Option<Entry> {
    use Kind::*;
    Some(match (year, md) {
        (2026, 219) => (Confirmed, "Ramadan begins"),
        (2026, 320) => (Confirmed, "Eid al-Fitr"),
        (2026, 527) => (Confirmed, "Eid al-Adha"),
        (2027, 208) => (Estimate, "Ramadan begins"),
        (2027, 310) => (Estimate, "Eid al-Fitr"),
        (2027, 516) => (Estimate, "Eid al-Adha"),
        (2026, 616) | (2027, 606) => (Estimate, "Islamic New Year"),
        (2026, 625) | (2027, 615) => (Estimate, "Ashura"),
        (2026, 825) | (2027, 814) => (Estimate, "Mawlid"),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use Kind::*;

    #[test]
    fn statutory_rules_preserve_weekends_without_inventing_substitutes() {
        for y in 2000..=2100 {
            let first = Date::new(y, 1, 1);
            let days = Date::new(y + 1, 1, 1).days() - first.days();
            assert_eq!((0..days).flat_map(|i| entries(first.add(i))).filter(|e| e.0 == Public).count(), 10);
        }
        assert_eq!(movable(Date::new(2027, 3, 29)), Some("Easter Monday"));
        assert_eq!(movable(Date::new(2027, 5, 6)), Some("Ascension Day"));
        assert_eq!(movable(Date::new(2027, 5, 17)), Some("Whit Monday"));
        assert_eq!(entries(Date::new(2027, 5, 1)), [(Public, "Labour Day")]);
        assert!(entries(Date::new(2027, 5, 3)).is_empty());
    }

    #[test]
    fn scoped_closures_and_overlaps() {
        assert_eq!(entries(Date::new(2027, 1, 1)).len(), 2);
        assert_eq!(entries(Date::new(2027, 5, 7)), [(Bank, "Day after Ascension")]);
        assert_eq!(entries(Date::new(2027, 7, 11))[0].0, RegionalWeekend);
        assert!(entries(Date::new(2027, 9, 27))[0].1.contains("Brussels open"));
        assert!(entries(Date::new(2028, 7, 11))[0].1.contains("Dutch"));
        assert_eq!(entries(Date::new(2028, 12, 26)), [(Bank, "Boxing Day")]);
        assert_eq!(entries(Date::new(2029, 1, 1)), [(Public, "New Year’s Day")]);
    }

    #[test]
    fn announcements_and_forecasts_never_roll_forward() {
        for (y, expected) in [(2026, [3, 3, 10]), (2027, [0, 6, 10]), (2028, [0, 0, 13])] {
            let mut counts = [0; 3];
            for i in 0..365 + (y == 2028) as i64 {
                for (kind, _) in entries(Date::new(y, 1, 1).add(i)) {
                    match kind {
                        Confirmed => counts[0] += 1,
                        Estimate => counts[1] += 1,
                        Bank => counts[2] += 1,
                        _ => (),
                    }
                }
            }
            assert_eq!(counts, expected);
        }
        assert_eq!(entries(Date::new(2026, 3, 20)), [(Confirmed, "Eid al-Fitr")]);
        assert_eq!(entries(Date::new(2027, 5, 16)), [(Estimate, "Eid al-Adha")]);
    }
}
