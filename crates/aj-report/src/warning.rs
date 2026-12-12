//! What a report generation worked around without failing. Typed so that shells can word each
//! one for people; `Display` is the English line `aj` prints.

use std::fmt;

use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Warning {
    /// A slice's digest failed; its truncated raw record stood in and was not cached.
    DigestFailed { slice_id: i64, error: String },
    /// Clustering a project's day failed; the report used its digests instead (shortened when
    /// they did not fit).
    ClusteringFailed { project: String, error: String },
    /// Clustering one day of a project failed while writing a weekly report.
    DayClusteringFailed { project: String, error: String },
    /// The model's first report broke the structure and was repaired on a second try.
    StructureRepaired { errors: Vec<String> },
    /// An update found no version to build on and wrote the whole report.
    NoPreviousVersion,
    /// Active weeks without a weekly report were left out of a monthly report.
    WeeksWithoutReport { weeks: Vec<String> },
    /// Active months without a monthly report were left out of a quarterly report.
    MonthsWithoutReport { months: Vec<String> },
}

impl fmt::Display for Warning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DigestFailed { slice_id, error } => write!(f, "S{slice_id}: {error}"),
            Self::ClusteringFailed { project, error } => {
                write!(
                    f,
                    "task clustering failed, digests used instead: {project}: {error}"
                )
            }
            Self::DayClusteringFailed { project, error } => {
                write!(
                    f,
                    "day clustering failed, digests used instead: {project}: {error}"
                )
            }
            Self::StructureRepaired { errors } => {
                write!(
                    f,
                    "report required structural repair ({})",
                    errors.join("; ")
                )
            }
            Self::NoPreviousVersion => {
                write!(
                    f,
                    "no previous version to update; regenerated the whole report"
                )
            }
            Self::WeeksWithoutReport { weeks } => write!(
                f,
                "active week(s) without a weekly report were not included: {}",
                weeks.join(", ")
            ),
            Self::MonthsWithoutReport { months } => write!(
                f,
                "active month(s) without a monthly report were not included: {}",
                months.join(", ")
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_with_a_kind_tag_and_camel_case_fields() {
        let w = Warning::DigestFailed {
            slice_id: 97,
            error: "bad JSON".into(),
        };
        assert_eq!(
            serde_json::to_string(&w).unwrap(),
            r#"{"kind":"digestFailed","sliceId":97,"error":"bad JSON"}"#
        );
        assert_eq!(w.to_string(), "S97: bad JSON");
        assert_eq!(
            serde_json::to_string(&Warning::NoPreviousVersion).unwrap(),
            r#"{"kind":"noPreviousVersion"}"#
        );
    }
}
