//! Working out a sum typed into the launcher.

/// How deep brackets, and powers of powers, may nest, so that no text can
/// overflow the stack.
const DEEPEST: usize = 64;

/// From here up a float's last digits before the comma may be wrong.
const MOST: f64 = 1e15;

/// How many digits a result is rounded to, its whole ones aside: few enough
/// to hide that a float has no exact 0.1.
const DIGITS: i32 = 12;

/// How many digits a float keeps of every number.
const KEPT: i32 = f64::DIGITS as i32;

/// What the sum `text` comes to: `+ - * / ^`, brackets, and a trailing `%`
/// as a hundredth, with a comma or a point for decimals. None for a number
/// alone, which is nothing to work out, for anything that isn't a sum
/// throughout, and where the result would be wrong or none.
pub(super) fn of(text: &str) -> Option<f64> {
    let mut parser = Parser {
        rest: text.trim_start(),
        depth: 0,
        worked: false,
    };
    let v = parser.sum()?;
    let whole = parser.rest.is_empty() && parser.worked;
    (whole && v.is_finite() && v.abs() < MOST).then_some(v)
}

/// `v` as it shows and is copied, with a `comma` for its decimals, or else
/// a point.
pub(super) fn text(v: f64, comma: bool) -> String {
    // Without the sign a zero may have.
    let text = (rounded(v, v, DIGITS) + 0.0).to_string();
    if comma { text.replace('.', ",") } else { text }
}

/// `v` to as many decimals as leave `size` with `digits` digits, and whole
/// at the least.
fn rounded(v: f64, size: f64, digits: i32) -> f64 {
    let whole = size.abs().log10().floor();
    if !whole.is_finite() {
        return v;
    }
    let decimals = (digits - 1 - whole as i32).max(0) as usize;
    format!("{v:.decimals$}").parse().unwrap_or(v)
}

struct Parser<'a> {
    /// What is left to read, without room before it.
    rest: &'a str,
    depth: usize,
    /// Whether anything was worked out yet, rather than a number read.
    worked: bool,
}

impl Parser<'_> {
    /// Whether one of `signs` comes next, which it then goes past.
    fn takes(&mut self, signs: &[char]) -> bool {
        let Some(rest) = self.rest.strip_prefix(signs) else {
            return false;
        };
        self.rest = rest.trim_start();
        true
    }

    fn sum(&mut self) -> Option<f64> {
        let mut v = self.product()?;
        let mut largest = v.abs();
        let mut added = false;
        loop {
            let by = if self.takes(&['+']) {
                self.product()?
            } else if self.takes(&['-', '−']) {
                -self.product()?
            } else if added {
                // What is left of numbers that all but cancel out is no
                // better than the largest of them was: 0.3-0.1-0.2 is 0.
                return Some(rounded(v, largest, KEPT));
            } else {
                return Some(v);
            };
            v += by;
            largest = largest.max(by.abs()).max(v.abs());
            added = true;
            self.worked = true;
        }
    }

    fn product(&mut self) -> Option<f64> {
        let mut v = self.signed()?;
        loop {
            if self.takes(&['*', '×']) {
                v *= self.signed()?;
            } else if self.takes(&['/', '÷']) {
                let by = self.signed()?;
                if by == 0.0 {
                    return None;
                }
                v /= by;
            } else {
                return Some(v);
            }
            self.worked = true;
        }
    }

    /// A power with any signs before it, which it binds before: -2^2 is -4.
    /// Every nesting goes through here.
    fn signed(&mut self) -> Option<f64> {
        if self.depth > DEEPEST {
            return None;
        }
        self.depth += 1;
        let mut minus = false;
        loop {
            if self.takes(&['-', '−']) {
                minus = !minus;
            } else if !self.takes(&['+']) {
                break;
            }
        }
        let v = self.power()?;
        self.depth -= 1;
        Some(if minus { -v } else { v })
    }

    /// From the right: 2^3^2 is 2^9.
    fn power(&mut self) -> Option<f64> {
        let v = self.share()?;
        if !self.takes(&['^']) {
            return Some(v);
        }
        self.worked = true;
        Some(v.powf(self.signed()?))
    }

    fn share(&mut self) -> Option<f64> {
        let mut v = self.value()?;
        while self.takes(&['%']) {
            v /= 100.0;
            self.worked = true;
        }
        Some(v)
    }

    fn value(&mut self) -> Option<f64> {
        if self.takes(&['(']) {
            let v = self.sum()?;
            return self.takes(&[')']).then_some(v);
        }
        let part = |c: char| c.is_ascii_digit() || c == ',' || c == '.';
        let end = self.rest.find(|c| !part(c)).unwrap_or(self.rest.len());
        let (number, rest) = self.rest.split_at(end);
        self.rest = rest.trim_start();
        // A second mark, as between thousands, leaves no number.
        number.replace(',', ".").parse().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As it would be copied, with a point.
    fn worked(sum: &str) -> Option<String> {
        of(sum).map(|v| text(v, false))
    }

    #[test]
    fn sums_come_out_right() {
        for (sum, result) in [
            ("1+2*3", "7"),
            ("(1 + 2) * 3", "9"),
            ("10-4-3", "3"),
            ("12/4/3", "1"),
            ("12*7,5", "90"),
            ("12*7.5", "90"),
            ("240*19%", "45.6"),
            ("2^3^2", "512"),
            ("-2^2", "-4"),
            ("2^-1", "0.5"),
            ("2--3", "5"),
            ("6×7÷2−1", "20"),
            ("  8 / 2 ", "4"),
            ("10/4", "2.5"),
            ("1/3", "0.333333333333"),
            ("5-5", "0"),
            ("-1*0", "0"),
        ] {
            assert_eq!(worked(sum).as_deref(), Some(result), "{sum}");
        }
        assert_eq!(text(2.5, true), "2,5");
    }

    /// A float has no exact 0.1, which shows once the rest cancels out.
    #[test]
    fn what_a_float_cannot_hold_shows_in_no_result() {
        for (sum, result) in [
            ("0.1+0.2", "0.3"),
            ("0.3-0.1-0.2", "0"),
            ("1.1-1-0.1", "0"),
            ("100000.1-100000", "0.1"),
        ] {
            assert_eq!(worked(sum).as_deref(), Some(result), "{sum}");
        }
    }

    #[test]
    fn a_result_keeps_every_digit_before_its_decimals() {
        assert_eq!(worked("9999999*9999999").as_deref(), Some("99999980000001"));
        assert_eq!(worked("10^15-1").as_deref(), Some("999999999999999"));
    }

    #[test]
    fn what_is_no_sum_gives_none() {
        for text in [
            "",
            " ",
            "42",
            "-42",
            "7,5",
            "(3)",
            "firefox",
            "3 apples",
            "1+",
            "*2",
            "(1+2",
            "1+2)",
            "1,000,5+1",
            "1 2+3",
            "1/0",
            "1/(2-2)",
            "10^15",
            "10^999",
            "0^-1",
            "(-8)^0.5",
        ] {
            assert_eq!(of(text), None, "{text:?}");
        }
    }

    #[test]
    fn deep_brackets_give_none_and_do_not_crash() {
        let nested = |n: usize| format!("{}1+1{}", "(".repeat(n), ")".repeat(n));
        assert_eq!(of(&nested(DEEPEST)), Some(2.0));
        assert_eq!(of(&nested(DEEPEST + 1)), None);
        assert_eq!(of(&nested(100_000)), None);
        assert_eq!(of(&"2^".repeat(100_000)), None);
    }
}
