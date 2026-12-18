// SPDX-License-Identifier: Apache-2.0 OR MIT

#![forbid(unsafe_code)]

//! The two spike apps render these strings. Change them in one place.

pub fn title() -> &'static str {
    "Meldilorn"
}

pub fn status_line() -> &'static str {
    "Profile: local. Status: offline ready."
}

pub fn lines() -> [&'static str; 2] {
    [title(), status_line()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screen_lines_are_local_text() {
        let lines = lines();
        assert_eq!(lines[0], "Meldilorn");
        assert!(lines[1].contains("offline ready"));
        for line in lines {
            assert!(!line.contains("http://"));
            assert!(!line.contains("https://"));
        }
    }
}
