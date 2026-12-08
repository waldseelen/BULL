/// Folds Turkish and Latin characters into lowercase ASCII equivalents for fuzzy matching.
///
/// Specifically handles `İ` (`U+0130`) and `ı` (`U+0131`) without introducing combining
/// dot-above code points, keeping character counts 1:1 with the input for ASCII and Turkish letters.
#[must_use]
pub fn fold_tr(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            'İ' | 'I' | 'ı' | 'i' => out.push('i'),
            'Ş' | 'ş' => out.push('s'),
            'Ğ' | 'ğ' => out.push('g'),
            'Ç' | 'ç' => out.push('c'),
            'Ö' | 'ö' => out.push('o'),
            'Ü' | 'ü' => out.push('u'),
            // Ignore standalone combining dot above if pre-decomposed input arrives.
            '\u{0307}' => {}
            other => {
                for lower in other.to_lowercase() {
                    out.push(lower);
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_fold_tr_handles_turkish_and_ascii() {
        assert_eq!(
            fold_tr("Buğra Çıkmış İstanbul İĞÜŞÖÇı"),
            "bugra cikmis istanbul igusoci"
        );
    }
}
