//! Connect scanning to saved report citations, keeping the core unaware of Markdown.

use crate::{
    anchors,
    manifest::{section_hash, Manifest},
    structure::extract_project_section,
};
use aj_adapter::SourceAdapter;
use aj_core::{
    scan::{Redirects, ScanOptions, ScanReport},
    Config,
};
use aj_store::Store;
use anyhow::Result;
use chrono::TimeZone;
use std::collections::{BTreeMap, HashMap};

pub fn scan<Tz: TimeZone>(
    store: &mut Store,
    adapters: &[&dyn SourceAdapter],
    cfg: &Config,
    tz: &Tz,
    opts: &ScanOptions,
) -> Result<ScanReport> {
    aj_core::scan::scan(store, adapters, cfg, tz, opts, redirect_reports)
}

/// A slice can contain turns from several ancestors, plus unique work in this branch.
pub fn redirect_reports(store: &Store, turns: &Redirects) -> Result<()> {
    let mut slices = BTreeMap::<i64, Vec<i64>>::new();
    for (&(old, _), &(new, _)) in turns {
        let ids = slices.entry(old).or_default();
        if !ids.contains(&new) {
            ids.push(new);
        }
    }
    for (id, targets) in &mut slices {
        if store.slice(*id)?.is_some() {
            targets.push(*id);
        }
    }
    let mut versions = store.citation_sources()?;
    let mut hashes = HashMap::new();
    let mut rewritten = HashMap::new();
    for (id, md, _) in &versions {
        let updated = anchors::redirect(md, turns, &slices);
        if *md == updated {
            continue;
        }
        // A project rename rewrites headings, but a manifest still carries its old name.
        // Match the original generated body by hash, never by the saved display name.
        for heading in md.lines().filter_map(|l| l.trim().strip_prefix("## ")) {
            if let (Some(before), Some(after)) = (
                extract_project_section(md, heading),
                extract_project_section(&updated, heading),
            ) {
                if before != after {
                    hashes.insert(section_hash(&before), section_hash(&after));
                }
            }
        }
        rewritten.insert(*id, updated);
    }
    for (id, md, json) in &mut versions {
        let mut changed = false;
        if let Some(updated) = rewritten.remove(id) {
            *md = updated;
            changed = true;
        }
        if let Some(raw) = json {
            // Replace only exact hash fields. Keep unknown fields, input hashes and snapshots.
            if let Some(m) = Manifest::parse(raw) {
                for entry in m.projects.values() {
                    if let Some(new) = hashes.get(&entry.section_hash) {
                        let key = format!("\"section_hash\":\"{}\"", entry.section_hash);
                        *raw = raw.replace(&key, &format!("\"section_hash\":\"{new}\""));
                        changed = true;
                    }
                }
            }
        }
        if changed {
            store.redirect_citations(*id, md, json.as_deref())?;
        }
    }
    Ok(())
}
