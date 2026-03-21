use std::fmt;

/// Result of a Word Error Rate calculation.
///
/// WER = (substitutions + deletions + insertions) / reference_word_count
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WerResult {
    pub substitutions: usize,
    pub deletions: usize,
    pub insertions: usize,
    pub reference_len: usize,
}

impl WerResult {
    /// Word error rate as a value between 0.0 and potentially > 1.0.
    /// Returns 0.0 when both reference and hypothesis are empty.
    /// Returns infinity when reference is empty but hypothesis is not.
    pub fn rate(&self) -> f64 {
        if self.reference_len == 0 {
            if self.insertions == 0 {
                return 0.0;
            }
            return f64::INFINITY;
        }
        (self.substitutions + self.deletions + self.insertions) as f64 / self.reference_len as f64
    }

    /// Total number of errors (S + D + I).
    pub fn errors(&self) -> usize {
        self.substitutions + self.deletions + self.insertions
    }
}

impl fmt::Display for WerResult {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "WER: {:.1}% (S={}, D={}, I={}, N={})",
            self.rate() * 100.0,
            self.substitutions,
            self.deletions,
            self.insertions,
            self.reference_len,
        )
    }
}

/// Normalize text for WER comparison: lowercase, strip punctuation,
/// split into words. Preserves apostrophes within words.
fn normalize(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split_whitespace()
        .map(|w| {
            w.chars()
                .filter(|c| c.is_alphanumeric() || *c == '\'')
                .collect::<String>()
        })
        .filter(|w| !w.is_empty())
        .collect()
}

/// Calculate Word Error Rate between a reference transcript and a
/// hypothesis (the transcription output being evaluated).
///
/// Uses minimum edit distance on word sequences via dynamic
/// programming. Text is normalized before comparison: lowercased,
/// punctuation stripped, whitespace-split.
pub fn word_error_rate(reference: &str, hypothesis: &str) -> WerResult {
    let ref_words = normalize(reference);
    let hyp_words = normalize(hypothesis);

    let n = ref_words.len();
    let m = hyp_words.len();

    // Build DP table for minimum edit distance
    let mut dp = vec![vec![0usize; m + 1]; n + 1];

    for (i, row) in dp.iter_mut().enumerate().take(n + 1) {
        row[0] = i;
    }
    for (j, cell) in dp[0].iter_mut().enumerate().take(m + 1) {
        *cell = j;
    }

    for i in 1..=n {
        for j in 1..=m {
            let cost = usize::from(ref_words[i - 1] != hyp_words[j - 1]);
            dp[i][j] = (dp[i - 1][j] + 1)
                .min(dp[i][j - 1] + 1)
                .min(dp[i - 1][j - 1] + cost);
        }
    }

    // Backtrack to classify each error as S, D, or I
    let mut i = n;
    let mut j = m;
    let mut substitutions = 0;
    let mut deletions = 0;
    let mut insertions = 0;

    while i > 0 || j > 0 {
        if i > 0 && j > 0 {
            let cost = usize::from(ref_words[i - 1] != hyp_words[j - 1]);
            if dp[i][j] == dp[i - 1][j - 1] + cost {
                if cost == 1 {
                    substitutions += 1;
                }
                i -= 1;
                j -= 1;
                continue;
            }
        }
        if i > 0 && dp[i][j] == dp[i - 1][j] + 1 {
            deletions += 1;
            i -= 1;
        } else {
            insertions += 1;
            j -= 1;
        }
    }

    WerResult {
        substitutions,
        deletions,
        insertions,
        reference_len: n,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_identical_text_is_zero() {
        let result = word_error_rate("hello world", "hello world");
        assert_eq!(result.rate(), 0.0, "identical text should be 0% WER");
        assert_eq!(result.errors(), 0);
    }

    #[test]
    fn test_both_empty_is_zero() {
        let result = word_error_rate("", "");
        assert_eq!(result.rate(), 0.0);
    }

    #[test]
    fn test_empty_reference_nonempty_hypothesis() {
        let result = word_error_rate("", "some words");
        assert!(
            result.rate().is_infinite(),
            "empty reference with output should be infinite WER",
        );
        assert_eq!(result.insertions, 2);
    }

    #[test]
    fn test_nonempty_reference_empty_hypothesis() {
        let result = word_error_rate("some words", "");
        assert_eq!(result.rate(), 1.0, "all words deleted = 100% WER");
        assert_eq!(result.deletions, 2);
    }

    #[test]
    fn test_single_substitution() {
        let result = word_error_rate("the cat sat", "the dog sat");
        assert_eq!(result.substitutions, 1, "{result}");
        assert_eq!(result.deletions, 0, "{result}");
        assert_eq!(result.insertions, 0, "{result}");
        assert!(
            (result.rate() - 1.0 / 3.0).abs() < 1e-10,
            "1 sub in 3 words = 33% WER: {result}",
        );
    }

    #[test]
    fn test_single_insertion() {
        let result = word_error_rate("the cat", "the big cat");
        assert_eq!(result.insertions, 1, "{result}");
        assert_eq!(result.substitutions, 0, "{result}");
        assert_eq!(result.deletions, 0, "{result}");
        assert_eq!(result.rate(), 0.5);
    }

    #[test]
    fn test_single_deletion() {
        let result = word_error_rate("the big cat", "the cat");
        assert_eq!(result.deletions, 1, "{result}");
        assert_eq!(result.substitutions, 0, "{result}");
        assert_eq!(result.insertions, 0, "{result}");
        assert!(
            (result.rate() - 1.0 / 3.0).abs() < 1e-10,
            "1 del in 3 words = 33% WER: {result}",
        );
    }

    #[test]
    fn test_case_insensitive() {
        let result = word_error_rate("Hello World", "hello world");
        assert_eq!(result.rate(), 0.0, "comparison should be case-insensitive",);
    }

    #[test]
    fn test_punctuation_stripped() {
        let result = word_error_rate("Hello, world! How are you?", "hello world how are you");
        assert_eq!(result.rate(), 0.0, "punctuation should not affect WER",);
    }

    #[test]
    fn test_completely_different() {
        let result = word_error_rate("one two three", "four five six");
        assert_eq!(result.rate(), 1.0, "all words substituted = 100% WER",);
        assert_eq!(result.substitutions, 3);
    }

    #[test]
    fn test_wer_can_exceed_one() {
        let result = word_error_rate("hello", "hello world foo bar");
        assert!(
            result.rate() > 1.0,
            "WER can exceed 100%% when hypothesis is much longer: {result}",
        );
    }

    #[test]
    fn test_display_format() {
        let result = word_error_rate("the cat sat on the mat", "the cat on the mat");
        let display = format!("{result}");
        assert!(
            display.starts_with("WER:"),
            "display should start with WER: got {display}",
        );
        assert!(
            display.contains("N=6"),
            "display should show reference length: {display}",
        );
    }

    #[test]
    fn test_realistic_transcription_error() {
        let reference = "the quick brown fox jumps over the lazy dog";
        let hypothesis = "the quick brown fox jumped over a lazy dog";
        let result = word_error_rate(reference, hypothesis);
        // "jumps" -> "jumped" (sub), "the" -> "a" (sub)
        assert_eq!(
            result.substitutions, 2,
            "expected 2 substitutions: {result}",
        );
        assert_eq!(result.errors(), 2);
        assert!((result.rate() - 2.0 / 9.0).abs() < 1e-10);
    }

    #[test]
    fn test_apostrophes_preserved() {
        let result = word_error_rate("I can't believe it's done", "I can't believe it's done");
        assert_eq!(result.rate(), 0.0);
    }

    #[test]
    fn test_errors_method() {
        let result = WerResult {
            substitutions: 2,
            deletions: 1,
            insertions: 3,
            reference_len: 10,
        };
        assert_eq!(result.errors(), 6);
        assert_eq!(result.rate(), 0.6);
    }

    #[test]
    fn test_mixed_operations() {
        // "I went to the store" -> "I ran to a big store"
        // went->ran (sub), the->a (sub), +big (ins)
        let result = word_error_rate("I went to the store", "I ran to a big store");
        assert_eq!(result.errors(), 3, "{result}");
        assert_eq!(result.reference_len, 5, "{result}");
        assert_eq!(result.rate(), 0.6);
    }
}
