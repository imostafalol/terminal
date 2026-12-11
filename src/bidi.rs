//! Finding right-to-left (Parsi/Arabic/Hebrew) runs inside a terminal row.
//!
//! Terminal programs write Parsi text in logical order, one character per cell.
//! We find runs of right-to-left text in a row and render each run as one shaped,
//! correctly ordered piece of text over the same cells. Everything else stays on
//! the strict monospace grid.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Class {
    Rtl,
    Ltr,
    Neutral,
}

pub fn is_rtl(c: char) -> bool {
    let u = c as u32;
    if (0x0660..=0x0669).contains(&u) || (0x06F0..=0x06F9).contains(&u) {
        return false; // Arabic-Indic / Parsi digits: weak
    }
    (0x0590..=0x08FF).contains(&u)
        || (0xFB1D..=0xFDFF).contains(&u)
        || (0xFE70..=0xFEFF).contains(&u)
        || (0x10800..=0x10FFF).contains(&u)
        || (0x1E800..=0x1EFFF).contains(&u)
}

pub fn classify(c: char) -> Class {
    if is_rtl(c) {
        return Class::Rtl;
    }
    let u = c as u32;
    if c == '\u{200C}' || c == '\u{200D}' || c == '\u{200F}' {
        return Class::Rtl;
    }
    if c.is_alphabetic() && u >= 0x41 {
        // Latin, Cyrillic, CJK, etc.
        return Class::Ltr;
    }
    Class::Neutral
}

fn is_trailing_punct(c: char) -> bool {
    matches!(c, '.' | ':' | '!' | '?' | '،' | '؛' | '؟' | '»' | '«' | ')' | '(' | '"' | '\'' | '…')
}

/// Returns inclusive [start, end] column ranges that are drawn as one shaped
/// right-to-left layout. `chars[i]` is the base character of cell i (None for
/// wide-char spacers).
///
/// A row is cut into segments at gaps of two or more spaces (columns, borders
/// and status bars of terminal UIs). In a segment whose first strong letter is
/// Parsi, everything from that letter to the end of the segment is one
/// right-to-left paragraph, so Latin words inside a Parsi sentence land in the
/// right place ("سلام! من Claude هستم."). In a segment that starts with Latin
/// text, each Parsi phrase is its own run and the Latin text keeps its cells.
pub fn rtl_runs(chars: &[Option<char>]) -> Vec<(usize, usize)> {
    let n = chars.len();
    let classes: Vec<Class> = chars.iter().map(|c| c.map(classify).unwrap_or(Class::Neutral)).collect();
    let is_space = |i: usize| matches!(chars[i], Some(' ') | Some('\0'));
    let mut runs = Vec::new();
    let mut i = 0;
    while i < n {
        // skip spaces before the segment
        while i < n && is_space(i) {
            i += 1;
        }
        if i >= n {
            break;
        }
        let seg_start = i;
        let mut j = i;
        let mut last = i; // last non-space cell of the segment
        while j < n {
            if is_space(j) {
                let mut k = j;
                while k < n && is_space(k) {
                    k += 1;
                }
                if k - j >= 2 || k >= n {
                    break;
                }
                j = k;
            } else {
                last = j;
                j += 1;
            }
        }
        segment_runs(chars, &classes, seg_start, last, &mut runs);
        i = j;
    }
    runs
}

fn segment_runs(chars: &[Option<char>], classes: &[Class], s: usize, e: usize, runs: &mut Vec<(usize, usize)>) {
    let first_strong = (s..=e).find(|&k| classes[k] != Class::Neutral);
    match first_strong {
        None => {}
        Some(f) if classes[f] == Class::Rtl => runs.push((f, e)),
        Some(_) => ltr_segment_runs(chars, classes, s, e, runs),
    }
}

fn ltr_segment_runs(chars: &[Option<char>], classes: &[Class], s: usize, e: usize, runs: &mut Vec<(usize, usize)>) {
    let n = e + 1;
    let mut i = s;
    while i < n {
        if classes[i] != Class::Rtl {
            i += 1;
            continue;
        }
        let start = i;
        let mut end = i;
        let mut j = i + 1;
        while j < n {
            match classes[j] {
                Class::Rtl => {
                    end = j;
                    j += 1;
                }
                Class::Ltr => break,
                Class::Neutral => {
                    // Keep neutrals only if more RTL text follows before any LTR text.
                    let mut k = j;
                    let mut found = false;
                    while k < n {
                        match classes[k] {
                            Class::Rtl => {
                                found = true;
                                break;
                            }
                            Class::Ltr => break,
                            Class::Neutral => k += 1,
                        }
                    }
                    if found {
                        end = k;
                        j = k + 1;
                    } else {
                        break;
                    }
                }
            }
        }
        // Punctuation written right after the run ("…می‌کند:") belongs to it,
        // but not when a word follows directly, as in "گزارش.docx".
        let mut k = end + 1;
        while k < n && chars[k].map(is_trailing_punct).unwrap_or(false) {
            k += 1;
        }
        let word_follows = k < n && chars[k].map(|c| classify(c) == Class::Ltr || c.is_ascii_digit()).unwrap_or(false);
        if k > end + 1 && !word_follows {
            end = k - 1;
        }
        runs.push((start, end));
        i = end + 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn cells(s: &str) -> Vec<Option<char>> {
        s.chars().map(Some).collect()
    }
    #[test]
    fn mixed() {
        // Latin paragraph: only the Parsi phrase is a run
        assert_eq!(rtl_runs(&cells("Hello سلام دنیا world")), vec![(6, 14)]);
        assert_eq!(rtl_runs(&cells("Codex: این تابع (v2)")), vec![(7, 14)]);
        // Parsi paragraph: from the first Parsi letter to the end of the segment
        assert_eq!(rtl_runs(&cells("> سلام ۱۲۳ تست ok")), vec![(2, 16)]);
        assert_eq!(rtl_runs(&cells("● سلام! من Claude هستم.")), vec![(2, 22)]);
        // a border after a wide gap stays on the grid
        assert_eq!(rtl_runs(&cells("│ > برای تست     │")), vec![(4, 11)]);
        // trailing punctuation joins a run in a Latin paragraph, a file extension does not
        assert_eq!(rtl_runs(&cells("PS> echo سلام.")), vec![(9, 13)]);
        assert_eq!(rtl_runs(&cells("-a--- 2381 گزارش.docx")), vec![(11, 15)]);
        // ls-style columns are separate segments
        assert_eq!(rtl_runs(&cells("کتاب  projects  نامه")), vec![(0, 3), (16, 19)]);
        assert!(rtl_runs(&cells("abc")).is_empty());
    }
}
