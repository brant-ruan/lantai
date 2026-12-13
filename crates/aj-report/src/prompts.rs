//! Built-in prompt texts.
//!
//! Prompts are product content, not code: they live in `prompts/` so they can be edited
//! without touching Rust. Each report language with tuned prompts has its own directory
//! (`prompts/<language tag>/`) holding the same set of files; source files stay English-only.

/// System prompt shared by every engine and every report language. It sets the role only;
/// the output language is asked for in each request.
pub const SYSTEM: &str = include_str!("../prompts/system.md");

/// The prompts and report texts of one tuned report language.
#[derive(Debug)]
pub struct PromptSet {
    /// Language tag, also the directory name.
    pub tag: &'static str,
    /// Stage 1: turns one dehydrated slice into a structured digest.
    pub digest: &'static str,
    /// Stage 1 for long slices: merges the digests of the parts into one digest.
    pub digest_merge: &'static str,
    /// Stage 1 for a slice that grew: folds the new turns into the existing digest.
    pub digest_update: &'static str,
    /// Stage 2 when a project has much material: clusters it into tasks first.
    pub project_brief: &'static str,
    /// Daily report, user-editable part: the built-in baseline. `{date}` is replaced.
    pub daily_standard: &'static str,
    /// Weekly report, user-editable part: one project's week. `{period}` is the week key.
    pub weekly_standard: &'static str,
    /// Monthly report, user-editable part: one project's month. `{period}` is the month key.
    pub monthly_standard: &'static str,
    /// Quarterly report, user-editable part: one project's quarter. `{period}` is the quarter
    /// key.
    pub quarterly_standard: &'static str,
    /// Year in review, user-editable part: the year's narrative (step 2). `{period}` is the year.
    pub yearly_standard: &'static str,
    /// Year in review, step 1: one project's year, returned as JSON.
    pub yearly_project: &'static str,
    /// Year in review, fixed part: appended after the yearly prompt (tone, levels and limits,
    /// the motto, anchors, the JSON it returns).
    pub yearly_rules: &'static str,
    /// Report, fixed part: appended after the writing requirements so that anchor
    /// verification and the data-only rule cannot be edited away.
    pub report_rules: &'static str,
    /// Text the program writes into reports, as TOML (see [`crate::lang`]).
    pub locale: &'static str,
}

macro_rules! prompt_set {
    ($tag:literal) => {
        PromptSet {
            tag: $tag,
            digest: include_str!(concat!("../prompts/", $tag, "/digest.md")),
            digest_merge: include_str!(concat!("../prompts/", $tag, "/digest_merge.md")),
            digest_update: include_str!(concat!("../prompts/", $tag, "/digest_update.md")),
            project_brief: include_str!(concat!("../prompts/", $tag, "/project_brief.md")),
            daily_standard: include_str!(concat!("../prompts/", $tag, "/daily_standard.md")),
            weekly_standard: include_str!(concat!("../prompts/", $tag, "/weekly_standard.md")),
            monthly_standard: include_str!(concat!("../prompts/", $tag, "/monthly_standard.md")),
            quarterly_standard: include_str!(concat!(
                "../prompts/",
                $tag,
                "/quarterly_standard.md"
            )),
            yearly_standard: include_str!(concat!("../prompts/", $tag, "/yearly_standard.md")),
            yearly_project: include_str!(concat!("../prompts/", $tag, "/yearly_project.md")),
            yearly_rules: include_str!(concat!("../prompts/", $tag, "/yearly_rules.md")),
            report_rules: include_str!(concat!("../prompts/", $tag, "/report_rules.md")),
            locale: include_str!(concat!("../prompts/", $tag, "/locale.toml")),
        }
    };
}

pub static EN: PromptSet = prompt_set!("en");
pub static ZH_HANS: PromptSet = prompt_set!("zh-Hans");

/// Every tuned prompt set. `en` comes first: it is the fallback for other languages.
pub static SETS: [&PromptSet; 2] = [&EN, &ZH_HANS];

impl PromptSet {
    /// Every prompt text with its file name, for checks across sets.
    pub fn texts(&self) -> [(&'static str, &'static str); 12] {
        [
            ("digest.md", self.digest),
            ("digest_merge.md", self.digest_merge),
            ("digest_update.md", self.digest_update),
            ("project_brief.md", self.project_brief),
            ("daily_standard.md", self.daily_standard),
            ("weekly_standard.md", self.weekly_standard),
            ("monthly_standard.md", self.monthly_standard),
            ("quarterly_standard.md", self.quarterly_standard),
            ("yearly_standard.md", self.yearly_standard),
            ("yearly_project.md", self.yearly_project),
            ("yearly_rules.md", self.yearly_rules),
            ("report_rules.md", self.report_rules),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redaction_leaves_built_in_prompts_alone() {
        // Every prompt passes the redaction gate before a model call; it must not alter ours.
        for set in SETS {
            for text in [
                set.digest,
                set.digest_merge,
                set.digest_update,
                set.project_brief,
                set.daily_standard,
                set.weekly_standard,
                set.monthly_standard,
                set.quarterly_standard,
                set.yearly_standard,
                set.yearly_project,
                set.yearly_rules,
                set.report_rules,
            ] {
                assert_eq!(aj_core::redact::redact(text), text, "{}", set.tag);
            }
        }
        assert_eq!(aj_core::redact::redact(SYSTEM), SYSTEM);
    }

    fn placeholders(text: &str) -> Vec<&str> {
        let mut out: Vec<&str> = ["{date}", "{period}", "{project}"]
            .into_iter()
            .filter(|p| text.contains(p))
            .collect();
        out.sort();
        out
    }

    #[test]
    fn every_set_matches_english_file_by_file() {
        for set in SETS {
            for ((name, text), (_, en)) in set.texts().into_iter().zip(EN.texts()) {
                assert!(!text.trim().is_empty(), "{}/{name} is empty", set.tag);
                assert_eq!(
                    placeholders(text),
                    placeholders(en),
                    "{}/{name} uses different placeholders than en/{name}",
                    set.tag
                );
            }
        }
    }

    #[test]
    fn no_prompt_names_its_output_language() {
        // The output language is appended by the program; a prompt that names one would
        // contradict it for languages that borrow the set.
        for set in SETS {
            for (name, text) in set.texts() {
                if name.starts_with("daily")
                    || name.starts_with("weekly")
                    || name.starts_with("monthly")
                    || name.starts_with("quarterly")
                    || name.starts_with("yearly_standard")
                {
                    continue; // User-editable bodies may say "Markdown" in their own words.
                }
                assert!(
                    !text.contains("Write all text values")
                        && !text.contains("JSON \u{4e2d}\u{7684}\u{6587}\u{5b57}"),
                    "{}/{name} hard-codes the output language",
                    set.tag
                );
            }
        }
    }
}
