//! In-month days of partial weeks. Keep their slice IDs separate from positive
//! day ordinals used by complete weekly sections in the same project manifest.

use std::collections::BTreeMap;
use std::fmt::Write;

use aj_store::Store;
use anyhow::Result;
use chrono::TimeZone;

use super::{Layer, Part, ProjectParts, Sections};
use crate::manifest::project_key;
use crate::material::{self, Material, MaterialContext};
use crate::report_io;

pub(crate) struct Partial<P> {
    pub parts: Vec<(P, Vec<Material>)>,
    pub ignored: usize,
}

impl<P> Partial<P> {
    pub fn len(&self) -> usize {
        self.parts.iter().map(|(_, items)| items.len()).sum()
    }
}

pub(crate) fn collect<P: Part, Tz: TimeZone>(
    store: &Store,
    tz: &Tz,
    layer: &Layer<P>,
    project: Option<&str>,
    ctx: &MaterialContext,
    sections: &mut Sections<P>,
) -> Result<Partial<P>>
where
    Tz::Offset: std::fmt::Display,
{
    let mut out = Partial {
        parts: vec![],
        ignored: 0,
    };
    for &part in layer.parts.iter().filter(|p| p.uses_slices()) {
        let mut items = Vec::new();
        for day in part.dates() {
            let day = material::collect(store, tz, &day.to_string(), project, ctx)?;
            out.ignored += day.ignored;
            items.extend(day.materials);
        }
        if items.is_empty() {
            continue;
        }
        sections.reported.insert(part);
        for (key, entry) in report_io::current_inputs(&items) {
            let dest = sections.current.entry(key).or_default();
            dest.name = entry.name;
            dest.slices
                .extend(entry.slices.into_iter().map(|(id, h)| (-id, h)));
            if !entry.digests.is_empty() {
                dest.digest_language = entry.digest_language;
                dest.digests
                    .extend(entry.digests.into_iter().map(|(id, h)| (-id, h)));
            }
        }
        sections.estimated_chars += items
            .iter()
            .map(|m| {
                m.cached.as_ref().map_or_else(
                    || m.turns.iter().map(|t| t.text.chars().count()).sum(),
                    |c| c.digest_json.chars().count(),
                )
            })
            .sum::<usize>();
        out.parts.push((part, items));
    }
    Ok(out)
}

/// Render only after stage 1 so cache misses have the same material as weekly generation.
pub(super) fn append<P: Part>(
    part: P,
    items: &[Material],
    sections: &mut Sections<P>,
) -> Result<()> {
    let mut bodies: BTreeMap<String, String> = BTreeMap::new();
    for m in items {
        let key = project_key(m.project_id);
        if let Some(d) = &m.digest {
            sections
                .current
                .get_mut(&key)
                .expect("collected project")
                .record_digest(-m.slice.id, m.language.tag, &serde_json::to_string(d)?);
        }
        let body = bodies.entry(key).or_default();
        writeln!(body, "\n### {} · Slice S{}", m.slice.local_date, m.slice.id)?;
        material::render_slice_digest(body, m, None);
    }
    for (key, body) in bodies {
        let project = sections
            .by_project
            .entry(key.clone())
            .or_insert_with(|| ProjectParts {
                name: sections.current[&key].name.clone(),
                parts: vec![],
            });
        let index = project.parts.partition_point(|(p, _)| *p < part);
        project.parts.insert(index, (part, body));
    }
    Ok(())
}
