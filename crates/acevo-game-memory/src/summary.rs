//! What the log says of the game's memory as the game ends.

/// The line for the end of the log, from the libraries that gave back pieces
/// of the game's and how often each.
pub fn summary(libraries: &[(String, u64)]) -> String {
    if libraries.is_empty() {
        return "no library gave back memory of the game's".to_owned();
    }
    let each: Vec<String> = libraries
        .iter()
        .map(|(name, times)| format!("{name} {times} times"))
        .collect();
    format!(
        "memory of the game's was given back by libraries, {}",
        each.join(", ")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_summary_names_each_library() {
        assert_eq!(summary(&[]), "no library gave back memory of the game's");
        assert_eq!(
            summary(&[("cohtml.dll".to_owned(), 3), ("v8.dll".to_owned(), 1)]),
            "memory of the game's was given back by libraries, cohtml.dll 3 times, v8.dll 1 times"
        );
    }
}
