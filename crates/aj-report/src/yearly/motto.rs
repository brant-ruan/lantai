//! Another motto for a finished year in review: the current version without its motto is
//! sent with the motto rules, and the answer is saved as a version that differs only in the
//! motto, with the manifest inherited.

use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use aj_store::{NewReportVersion, ReportOrigin, Store};
use anyhow::{bail, Result};
use serde::Deserialize;
use sha2::{Digest as _, Sha256};

use super::narrative::{self, Narrative};
use super::{ask_json, checks, material};
use crate::anchors;
use crate::digest;
use crate::engine::Engine;
use crate::model_json::parse_json_object;
use crate::period::Year;
use crate::progress::Progress;
use crate::prompt_library::KIND_YEARLY;
use crate::report_io;
use crate::stage1::is_cancelled;

/// A new motto, saved as a new version.
#[derive(Debug, Clone, Default)]
pub struct MottoResult {
    pub markdown: String,
    pub motto: String,
    pub version_id: i64,
}

#[derive(Deserialize)]
struct MottoAnswer {
    #[serde(default)]
    motto: String,
}

/// How many earlier mottos a request for another one lists.
const EARLIER_MOTTOS: usize = 12;

/// The year's earlier mottos in `language`, oldest first, each once, ending with the latest
/// (the current one included), at most `EARLIER_MOTTOS`.
fn earlier_mottos(
    store: &Store,
    key: &str,
    language: &str,
    t: &crate::lang::YearlyText,
) -> Result<Vec<String>> {
    let mut mottos: Vec<String> = Vec::new();
    for v in store.report_versions(KIND_YEARLY, key, None)? {
        if v.language != language {
            continue;
        }
        let Some(n) = narrative::parse(&v.markdown, t) else {
            continue;
        };
        if n.motto.is_empty() {
            continue;
        }
        mottos.retain(|m| *m != n.motto);
        mottos.push(n.motto);
    }
    let skip = mottos.len().saturating_sub(EARLIER_MOTTOS);
    Ok(mottos.split_off(skip))
}

/// Ask for another motto for the current review of `year` and save it as a new version that
/// differs only in the motto (the manifest is inherited).
pub fn another_motto(
    store: &mut Store,
    engine: &dyn Engine,
    year: Year,
    cancel: Option<&Arc<AtomicBool>>,
    progress: &mut dyn FnMut(&Progress),
) -> Result<MottoResult> {
    let key = year.key();
    let Some(version) = store.current_report_version(KIND_YEARLY, &key, None)? else {
        bail!("there is no year in review for {key} yet");
    };
    let lang = report_io::version_language(&version.language);
    let t = lang.yearly();
    let Some(current) = narrative::parse(&version.markdown, t) else {
        bail!("the year in review for {key} could not be read");
    };
    progress(&Progress::WritingMotto);
    let review = anchors::strip_months(&narrative::render(&narrative::without_motto(&current), t));
    let earlier = earlier_mottos(store, &key, &version.language, t)?;
    let prompt = material::motto_prompt(
        lang.prompts().yearly_rules,
        &lang.json_instruction(),
        &review,
        &earlier,
    );
    let (answer, _) = ask_json(
        engine,
        &prompt,
        |out| {
            let a: MottoAnswer = parse_json_object(out)?;
            let motto = checks::clean_sentence(&a.motto);
            anyhow::ensure!(!motto.is_empty(), "the answer has no motto");
            Ok(motto)
        },
        cancel,
    )?;
    if is_cancelled(cancel) {
        bail!("report generation was cancelled");
    }
    let next = Narrative {
        motto: answer.clone(),
        ..current
    };
    let markdown = narrative::render(&next, t);
    let input_hash = digest::hex(&Sha256::digest(markdown.as_bytes()));
    let engine_name = engine.name();
    let version_id = store.save_report_version(&NewReportVersion {
        report_type: KIND_YEARLY,
        period_key: &key,
        project_id: None,
        origin: ReportOrigin::Generated,
        markdown: &markdown,
        engine: Some(&engine_name),
        input_hash: Some(&input_hash),
        prompt_id: None,
        prompt_name: version.prompt_name.as_deref(),
        prompt_snapshot: version.prompt_snapshot.as_deref(),
        input_manifest: version.input_manifest.as_deref(),
        language: &version.language,
    })?;
    Ok(MottoResult {
        markdown,
        motto: answer,
        version_id,
    })
}
