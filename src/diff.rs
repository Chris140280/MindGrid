//! Zeilenbasierter Diff (LCS) für die Notiz-Historie.
//! Eigenständiges Modul ohne UI-Abhängigkeiten, daher direkt testbar.

/// Eine Zeile im Diff-Ergebnis.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiffLine {
    /// In beiden Ständen gleich.
    Context(String),
    /// Nur im alten Stand (Revision) vorhanden.
    Removed(String),
    /// Nur im neuen Stand (aktuell) vorhanden.
    Added(String),
}

/// Maximale Zeilenzahl pro Seite — begrenzt den Speicher der LCS-Tabelle.
const MAX_LINES: usize = 500;

/// Erzeugt einen zeilenbasierten Diff von `old` (z. B. Revision) nach `new`
/// (z. B. aktueller Stand). Kürzere gemeinsame Blöcke werden als Context
/// ausgegeben, entfernte Zeilen als Removed, neue als Added.
pub fn diff_lines(old: &str, new: &str) -> Vec<DiffLine> {
    let a: Vec<&str> = old.lines().take(MAX_LINES).collect();
    let b: Vec<&str> = new.lines().take(MAX_LINES).collect();
    let n = a.len();
    let m = b.len();

    // LCS-Längentabelle (Bottom-up).
    let mut dp = vec![vec![0u32; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            dp[i][j] = if a[i] == b[j] {
                dp[i + 1][j + 1] + 1
            } else {
                dp[i + 1][j].max(dp[i][j + 1])
            };
        }
    }

    let mut out = Vec::with_capacity(n + m);
    let (mut i, mut j) = (0usize, 0usize);
    while i < n && j < m {
        if a[i] == b[j] {
            out.push(DiffLine::Context(a[i].to_string()));
            i += 1;
            j += 1;
        } else if dp[i + 1][j] >= dp[i][j + 1] {
            out.push(DiffLine::Removed(a[i].to_string()));
            i += 1;
        } else {
            out.push(DiffLine::Added(b[j].to_string()));
            j += 1;
        }
    }
    while i < n {
        out.push(DiffLine::Removed(a[i].to_string()));
        i += 1;
    }
    while j < m {
        out.push(DiffLine::Added(b[j].to_string()));
        j += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identical_texts_are_all_context() {
        let diff = diff_lines("a\nb\nc", "a\nb\nc");
        assert_eq!(
            diff,
            vec![
                DiffLine::Context("a".to_string()),
                DiffLine::Context("b".to_string()),
                DiffLine::Context("c".to_string()),
            ]
        );
    }

    #[test]
    fn added_and_removed_lines_are_detected() {
        let diff = diff_lines("a\nb", "a\nx\nb");
        assert!(diff.contains(&DiffLine::Added("x".to_string())));
        assert!(!diff.contains(&DiffLine::Removed("x".to_string())));

        let diff = diff_lines("a\nx\nb", "a\nb");
        assert!(diff.contains(&DiffLine::Removed("x".to_string())));
    }

    #[test]
    fn changed_line_is_removed_plus_added() {
        let diff = diff_lines("alt", "neu");
        assert!(diff.contains(&DiffLine::Removed("alt".to_string())));
        assert!(diff.contains(&DiffLine::Added("neu".to_string())));
        assert!(!diff.iter().any(|l| matches!(l, DiffLine::Context(_))));
    }

    #[test]
    fn empty_old_means_all_added() {
        let diff = diff_lines("", "a\nb");
        assert_eq!(
            diff,
            vec![
                DiffLine::Added("a".to_string()),
                DiffLine::Added("b".to_string()),
            ]
        );
    }
}
