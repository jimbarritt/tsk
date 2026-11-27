pub const MANIFEST_FILE: &str = ".tsk-ledger.toml";
pub const DOLT_SUPPORTED_VERSIONS: &[i64] = &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];

pub const UNSUPPORTED_PREFIX: &str = "error: unsupported ledger version ";

pub const ENTRY_LAYOUT_NUMBER: i64 = 16;

pub fn entry_marker_line() -> String {
    format!(
        "{}{} in the nexus entry (ledger ref layout 2); this tsk supports up to ledger version {}. Update tsk",
        UNSUPPORTED_PREFIX,
        ENTRY_LAYOUT_NUMBER,
        DOLT_SUPPORTED_VERSIONS.iter().max().copied().unwrap_or(0)
    )
}

pub fn unsupported_layout(error: &str) -> Option<i64> {
    let at = error.find(UNSUPPORTED_PREFIX)?;
    if at != 0 && !error[..at].ends_with('\n') {
        return None;
    }
    let rest = &error[at + UNSUPPORTED_PREFIX.len()..];
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    if !rest[digits.len()..].starts_with(" in ") {
        return None;
    }
    digits.parse().ok()
}

#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManifestInfo {
    pub version: i64,
    pub repo_id: Option<String>,
}

pub fn check_values(
    version: i64,
    found_repo_id: Option<&str>,
    expected_repo_id: Option<&str>,
    source: &str,
    supported: &[i64],
) -> Result<i64, String> {
    if !supported.contains(&version) {
        return Err(format!(
            "{}{} in {}; this tsk supports version {}. Update tsk",
            UNSUPPORTED_PREFIX,
            version,
            source,
            supported_list(supported)
        ));
    }
    if let (Some(expected), Some(found)) = (expected_repo_id, found_repo_id) {
        if expected != found {
            return Err(format!(
                "error: {} names repo_id \"{}\" but the nexus entry is \"{}\"; this ledger belongs to another repo",
                source, found, expected
            ));
        }
    }
    Ok(version)
}

fn supported_list(supported: &[i64]) -> String {
    supported
        .iter()
        .map(|v| v.to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_unsupported_layout_is_read_back_from_the_error_check_values_makes() {
        let err =
            check_values(16, None, None, "the manifest", DOLT_SUPPORTED_VERSIONS).unwrap_err();
        assert_eq!(unsupported_layout(&err), Some(16));
        assert_eq!(unsupported_layout(&format!("note\n{}", err)), Some(16));
    }

    #[test]
    fn the_entry_marker_line_reads_as_an_unsupported_layout() {
        let line = entry_marker_line();
        assert_eq!(unsupported_layout(&line), Some(ENTRY_LAYOUT_NUMBER));
        let embedded = format!(
            "error: ledger_refs on the nexus entry \"x\" is \"custom-v2\n{}\"; the values are \"branches\" and \"custom\"",
            line
        );
        assert_eq!(unsupported_layout(&embedded), Some(ENTRY_LAYOUT_NUMBER));
        assert!(ENTRY_LAYOUT_NUMBER > DOLT_SUPPORTED_VERSIONS.iter().max().copied().unwrap());
    }

    #[test]
    fn no_other_error_reads_as_an_unsupported_layout() {
        for text in [
            "",
            "error: network is down",
            "error: unsupported ledger version",
            "error: unsupported ledger version x in the manifest",
            "error: unsupported ledger version 9",
            "context: error: unsupported ledger version 9 in the manifest",
            "error: merge conflict in table missions",
        ] {
            assert_eq!(unsupported_layout(text), None, "{}", text);
        }
    }

    #[test]
    fn a_binary_that_knows_only_version_one_stops_at_a_version_two_ledger() {
        let err = check_values(2, None, None, "the manifest table", &[1]).unwrap_err();
        assert!(err.contains("unsupported ledger version 2"), "{}", err);
        assert!(err.contains("supports version 1"), "{}", err);
        assert!(err.contains("Update tsk"), "{}", err);
    }

    #[test]
    fn a_binary_that_knows_versions_one_to_six_stops_at_a_version_seven_ledger() {
        let err =
            check_values(7, None, None, "the manifest table", &[1, 2, 3, 4, 5, 6]).unwrap_err();
        assert!(err.contains("unsupported ledger version 7"), "{}", err);
        assert!(err.contains("supports version 1, 2, 3, 4, 5, 6"), "{}", err);
        assert!(err.contains("Update tsk"), "{}", err);
    }

    #[test]
    fn a_binary_that_knows_versions_one_to_seven_stops_at_a_version_eight_ledger() {
        let err =
            check_values(8, None, None, "the manifest table", &[1, 2, 3, 4, 5, 6, 7]).unwrap_err();
        assert!(err.contains("unsupported ledger version 8"), "{}", err);
        assert!(
            err.contains("supports version 1, 2, 3, 4, 5, 6, 7"),
            "{}",
            err
        );
        assert!(err.contains("Update tsk"), "{}", err);
    }

    #[test]
    fn a_binary_that_knows_versions_one_to_eight_stops_at_a_version_nine_ledger() {
        let err = check_values(
            9,
            None,
            None,
            "the manifest table",
            &[1, 2, 3, 4, 5, 6, 7, 8],
        )
        .unwrap_err();
        assert!(err.contains("unsupported ledger version 9"), "{}", err);
        assert!(
            err.contains("supports version 1, 2, 3, 4, 5, 6, 7, 8"),
            "{}",
            err
        );
        assert!(err.contains("Update tsk"), "{}", err);
    }

    #[test]
    fn the_dolt_list_accepts_versions_one_to_fourteen_and_rejects_fifteen() {
        for ok in [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14] {
            assert_eq!(
                check_values(
                    ok,
                    None,
                    None,
                    "the manifest table",
                    DOLT_SUPPORTED_VERSIONS
                )
                .unwrap(),
                ok
            );
        }
        let err = check_values(
            16,
            None,
            None,
            "the manifest table",
            DOLT_SUPPORTED_VERSIONS,
        )
        .unwrap_err();
        assert!(err.contains("unsupported ledger version 16"), "{}", err);
        assert!(
            err.contains("supports version 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15"),
            "{}",
            err
        );
    }

    #[test]
    fn a_matching_repo_id_passes_and_a_different_one_names_both() {
        let ok = |found, expected| {
            check_values(
                1,
                found,
                expected,
                "the manifest table",
                DOLT_SUPPORTED_VERSIONS,
            )
        };
        assert_eq!(ok(Some("tsk"), Some("tsk")).unwrap(), 1);
        let err = ok(Some("other"), Some("tsk")).unwrap_err();
        assert!(err.contains("repo_id \"other\""), "{}", err);
        assert!(err.contains("\"tsk\""), "{}", err);
    }

    #[test]
    fn a_missing_repo_id_passes_and_is_ignored_without_an_expectation() {
        let ok = |found, expected| {
            check_values(
                1,
                found,
                expected,
                "the manifest table",
                DOLT_SUPPORTED_VERSIONS,
            )
        };
        assert_eq!(ok(None, Some("tsk")).unwrap(), 1);
        assert_eq!(ok(Some("x"), None).unwrap(), 1);
    }
}
