//! rx-shellint — stub for M0. Implementation lands in later milestones.

/// Placeholder so the crate compiles and has a unit test.
pub fn crate_name() -> &'static str {
    "rx-shellint"
}

#[cfg(test)]
mod tests {
    use super::crate_name;

    #[test]
    fn stub_name_matches() {
        assert_eq!(crate_name(), "rx-shellint");
    }
}
