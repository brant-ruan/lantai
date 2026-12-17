//! Reconcile verified history and redirect its consumers in one transaction per adapter.

use crate::{slice, Config};
use aj_adapter::{HistoryCheck, SourceAdapter, SourceFile};
use aj_store::{Store, TurnRef};
use anyhow::{ensure, Result};
use chrono::TimeZone;
use std::collections::{BTreeMap, HashMap};

pub type Redirects = BTreeMap<TurnRef, TurnRef>;
pub type RedirectReports = fn(&Store, &Redirects) -> Result<()>;

pub fn reconcile_forks<Tz: TimeZone>(
    store: &Store,
    adapter: &dyn SourceAdapter,
    files: &[SourceFile],
    cfg: &Config,
    tz: &Tz,
    redirect: RedirectReports,
) -> Result<u64> {
    let (declared, check) = match adapter.history_check() {
        None => return Ok(0),
        Some(HistoryCheck::MatchingOpening(check)) => (false, check),
        Some(HistoryCheck::DeclaredParent(check)) => (true, check),
    };
    let agent = adapter.agent();
    let available: HashMap<_, _> = files.iter().map(|f| (&f.source_session_id, f)).collect();
    let mut plans = Vec::new();
    for (a, b) in store.fork_candidates(&agent, declared)? {
        let (Some(left), Some(right)) = (available.get(&a), available.get(&b)) else {
            continue;
        };
        if let Some(copy) = check(left, right) {
            let parent = if copy.child == a { b } else { a };
            let Some(file) = available.get(&copy.child) else {
                continue;
            };
            let evidence = super::shared::capture(adapter, file, &copy)?;
            plans.push((parent, copy, evidence));
        }
    }
    if plans.is_empty() {
        return Ok(0);
    }
    plans.sort_by_key(|(_, copy, _)| std::cmp::Reverse(copy.openings.len()));
    store.atomic(|s| {
        let mut redirects = Redirects::new();
        let mut changed = 0;
        for (parent, copy, evidence) in plans {
            let Some(repair) = s.remove_copied_turns(
                &agent,
                &parent,
                &copy.child,
                &evidence,
                copy.rewritten_times,
            )?
            else {
                continue;
            };
            if !repair.redirects.is_empty() {
                slice::reslice_session(s, repair.session, cfg, tz)?;
                redirects.extend(repair.redirects);
            }
            changed += 1;
        }
        if !redirects.is_empty() {
            // A parent's own copies may disappear later in this same scan.
            let mut resolved = redirects.clone();
            for target in resolved.values_mut() {
                let mut steps = 0;
                while let Some(next) = redirects.get(target) {
                    steps += 1;
                    ensure!(steps < redirects.len(), "cycle in copied history");
                    *target = *next;
                }
            }
            redirect(s, &resolved)?;
        }
        Ok(changed)
    })
}
