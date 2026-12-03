//! Shares of a whole shown as percentages.

use std::fmt;

/// `part` of `whole` as a percentage with a fixed number of decimals, rounded down so that it shows 100 only when
/// `part` is `whole`. An empty whole is all of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoundedDownPercent {
    /// In units of the last decimal.
    scaled: usize,
    decimals: u32,
}

impl RoundedDownPercent {
    pub fn of(part: usize, whole: usize, decimals: u32) -> Self {
        let all = 100usize.saturating_mul(last_decimal(decimals));
        Self {
            scaled: part.saturating_mul(all).checked_div(whole).unwrap_or(all),
            decimals,
        }
    }

    pub fn is_all(self) -> bool {
        self.scaled == 100usize.saturating_mul(last_decimal(self.decimals))
    }

    pub fn value(self) -> f64 {
        f64::from(u32::try_from(self.scaled).unwrap_or(u32::MAX))
            / f64::from(10u32.saturating_pow(self.decimals))
    }
}

/// How many units of the last decimal make one.
fn last_decimal(decimals: u32) -> usize {
    10usize.saturating_pow(decimals)
}

/// `96.3%` with one decimal, `100.00%` with two.
impl fmt::Display for RoundedDownPercent {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        let unit = last_decimal(self.decimals);
        let (whole, fraction) = (self.scaled / unit, self.scaled % unit);
        match self.decimals {
            0 => write!(formatter, "{whole}%"),
            decimals => write!(
                formatter,
                "{whole}.{fraction:0width$}%",
                width = usize::try_from(decimals).unwrap_or(0)
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(part: usize, whole: usize, decimals: u32) -> String {
        RoundedDownPercent::of(part, whole, decimals).to_string()
    }

    #[test]
    fn a_share_is_rounded_down_to_its_decimals() {
        assert_eq!(shown(319, 331, 1), "96.3%");
        assert_eq!(shown(9999, 10000, 1), "99.9%");
        assert_eq!(shown(1, 3, 2), "33.33%");
        assert_eq!(shown(99_999, 100_000, 2), "99.99%");
        assert_eq!(shown(2, 3, 0), "66%");
        assert_eq!(RoundedDownPercent::of(319, 331, 1).value(), 96.3);
    }

    #[test]
    fn only_the_whole_is_all() {
        assert_eq!(shown(5, 5, 2), "100.00%");
        assert_eq!(shown(0, 0, 2), "100.00%");
        assert!(RoundedDownPercent::of(0, 0, 1).is_all());
        assert!(!RoundedDownPercent::of(9999, 10000, 1).is_all());
    }
}
