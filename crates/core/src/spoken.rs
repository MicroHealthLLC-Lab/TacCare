//! Turns what was heard into what belongs in one text box.

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Say {
    /// "Smith comma John" gives "SMITH, JOHN"
    Name,
    /// "four four one seven" gives "4417"
    Digits,
    /// "two point five" gives "2.5"
    Amount,
    Text,
}

fn small(w: &str) -> Option<u32> {
    const T: [&str; 20] = ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve", "thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen"];
    T.iter().position(|t| *t == w).map(|n| n as u32).or(if matches!(w, "oh" | "o") { Some(0) } else if w == "niner" { Some(9) } else { None })
}
fn tens(w: &str) -> Option<u32> {
    ["twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety"].iter().position(|t| *t == w).map(|n| (n as u32 + 2) * 10)
}

fn digits(words: &[String]) -> String {
    let (mut out, mut i) = (String::new(), 0);
    while i < words.len() {
        let w = &words[i];
        if let Some(t) = tens(w) {
            let one = words.get(i + 1).and_then(|w| small(w)).filter(|n| (1..10).contains(n));
            out += &(t + one.unwrap_or(0)).to_string();
            i += usize::from(one.is_some());
        } else if let Some(n) = small(w) {
            out += &n.to_string();
        } else {
            out.extend(w.chars().filter(char::is_ascii_digit));
        }
        i += 1;
    }
    out
}

pub fn field(heard: &str, kind: Say) -> String {
    let t = heard.trim().trim_matches(['"', '\u{201c}', '\u{201d}']).trim_end_matches(['.', '!', '?', ',']).trim();
    let words: Vec<String> = t.to_lowercase().split(|c: char| !(c.is_alphanumeric() || c == '.')).map(|w| w.trim_matches('.').to_string()).filter(|w| !w.is_empty()).collect();
    match kind {
        Say::Text => t.to_string(),
        Say::Digits => digits(&words),
        Say::Amount => {
            if let Some(n) = words.iter().find(|w| w.parse::<f64>().is_ok()) {
                return n.clone();
            }
            let at = words.iter().position(|w| w == "point");
            let (whole, part) = (&words[..at.unwrap_or(words.len())], at.map(|i| digits(&words[i + 1..])).filter(|p| !p.is_empty()));
            let (mut n, mut any) = (0, false);
            for w in whole {
                if let Some(v) = tens(w).or_else(|| small(w)) {
                    (n, any) = (n + v, true);
                } else if w == "hundred" {
                    (n, any) = (n.max(1) * 100, true);
                } else if w == "thousand" {
                    (n, any) = (n.max(1) * 1000, true);
                }
            }
            match part {
                Some(p) => format!("{n}.{p}"),
                None if any => n.to_string(),
                None => String::new(),
            }
        }
        Say::Name => {
            let s = t.to_uppercase().replace(" COMMA ", ", ");
            s.split(',').map(|p| p.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|p| !p.is_empty()).collect::<Vec<_>>().join(", ")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fields() {
        for (h, k, want) in [
            ("Smith, John.", Say::Name, "SMITH, JOHN"), (" Smith comma John ", Say::Name, "SMITH, JOHN"), ("O'Neil,  Sam", Say::Name, "O'NEIL, SAM"),
            ("4-4-1-7.", Say::Digits, "4417"), ("four four one seven", Say::Digits, "4417"), ("forty-four seventeen", Say::Digits, "4417"), ("oh oh niner one", Say::Digits, "0091"), ("1,234", Say::Digits, "1234"), ("thirty oh five", Say::Digits, "3005"),
            ("2.5", Say::Amount, "2.5"), ("two point five", Say::Amount, "2.5"), ("point five", Say::Amount, "0.5"), ("zero point two five", Say::Amount, "0.25"), ("one hundred and twenty five", Say::Amount, "125"), ("50 milligrams.", Say::Amount, "50"), ("fifty", Say::Amount, "50"), ("um", Say::Amount, ""),
            ("Weapons cleared.", Say::Text, "Weapons cleared"), ("", Say::Name, ""),
        ] {
            assert_eq!(field(h, k), want, "{h}");
        }
    }
}
