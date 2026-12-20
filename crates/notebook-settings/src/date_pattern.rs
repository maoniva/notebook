const CODES: [&str; 10] = [
    "EEEE", "EEE", "d", "dd", "MMMM", "MMM", "MM", "M", "yy", "yyyy",
];
const LONGEST_PATTERN_BYTES: usize = 64;

pub(crate) fn date_pattern_reads(pattern: &str) -> bool {
    if pattern.is_empty() || pattern.len() > LONGEST_PATTERN_BYTES {
        return false;
    }
    let characters: Vec<char> = pattern.chars().collect();
    let mut index = 0;
    while index < characters.len() {
        let character = characters[index];
        if character == '\'' {
            match quoted_words_end(&characters, index + 1) {
                Some(end) => index = end,
                None => return false,
            }
        } else if character.is_alphabetic() {
            let run_end = characters[index..]
                .iter()
                .position(|&next| next != character)
                .map_or(characters.len(), |length| index + length);
            let run: String = characters[index..run_end].iter().collect();
            if !CODES.contains(&run.as_str()) {
                return false;
            }
            index = run_end;
        } else {
            index += 1;
        }
    }
    true
}

fn quoted_words_end(characters: &[char], start: usize) -> Option<usize> {
    let mut index = start;
    while index < characters.len() {
        if characters[index] == '\'' {
            return Some(index + 1);
        }
        index += 1;
    }
    None
}
