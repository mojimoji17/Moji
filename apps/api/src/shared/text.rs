/// Converts Persian (۰-۹) and Arabic-Indic (٠-٩) digits to ASCII and strips whitespace.
pub fn normalize_digits(input: &str) -> String {
    input
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| match c {
            '۰'..='۹' => char::from_digit(c as u32 - '۰' as u32, 10).unwrap(),
            '٠'..='٩' => char::from_digit(c as u32 - '٠' as u32, 10).unwrap(),
            other => other,
        })
        .collect()
}

/// Normalizes an Iranian mobile number to the 09XXXXXXXXX form, accepting +98 / 0098 / 98 prefixes.
pub fn normalize_iran_mobile(input: &str) -> Option<String> {
    let digits: String = normalize_digits(input).chars().filter(|c| *c != '-').collect();
    let local = if let Some(rest) = digits.strip_prefix("+98") {
        format!("0{rest}")
    } else if let Some(rest) = digits.strip_prefix("0098") {
        format!("0{rest}")
    } else if digits.starts_with("98") && digits.len() == 12 {
        format!("0{}", &digits[2..])
    } else {
        digits
    };
    let valid = local.len() == 11 && local.starts_with("09") && local.chars().all(|c| c.is_ascii_digit());
    valid.then_some(local)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_persian_and_international_mobiles() {
        assert_eq!(normalize_iran_mobile("۰۹۱۲۳۴۵۶۷۸۹").as_deref(), Some("09123456789"));
        assert_eq!(normalize_iran_mobile("+989123456789").as_deref(), Some("09123456789"));
        assert_eq!(normalize_iran_mobile("0098 912 345 6789").as_deref(), Some("09123456789"));
        assert_eq!(normalize_iran_mobile("0812345678"), None);
    }
}
