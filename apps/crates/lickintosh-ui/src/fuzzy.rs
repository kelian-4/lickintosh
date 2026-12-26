pub fn score(query: &str, text: &str) -> Option<i32> {
    let wanted: Vec<char> = query.chars().filter(|c| !c.is_whitespace()).flat_map(char::to_lowercase).collect();
    if wanted.is_empty() {
        return Some(0);
    }
    let haystack: Vec<char> = text.chars().flat_map(char::to_lowercase).collect();
    let mut total = 0;
    let mut next = 0;
    let mut last: Option<usize> = None;
    for (i, &c) in haystack.iter().enumerate() {
        if next < wanted.len() && c == wanted[next] {
            total += 8;
            if i == 0 || matches!(haystack[i - 1], '/' | ' ' | '-' | '_' | '.') {
                total += 10;
            }
            if last.is_some_and(|l| l + 1 == i) {
                total += 14;
            }
            last = Some(i);
            next += 1;
        }
    }
    (next == wanted.len()).then(|| total - (haystack.len() as i32 / 8))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefers_contiguous_word_starts() {
        assert!(score("doc", "Documents").unwrap() > score("doc", "dos colis").unwrap());
        assert!(score("gh/ac", "github/acme").is_some());
        assert_eq!(score("zzz", "Documents"), None);
    }
}
