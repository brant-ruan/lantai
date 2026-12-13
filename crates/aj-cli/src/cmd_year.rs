//! `aj year`: print the year in numbers (`aj_core::stats::load_year_stats`).

use aj_core::slice::local_date;
use aj_core::stats::{default_year, load_year_stats, years_offered, YearStats};
use anyhow::{bail, Result};
use chrono::{Local, Utc};

use crate::app::App;

pub(crate) fn cmd_year(app: &App, year: Option<i32>) -> Result<()> {
    let today = local_date(Utc::now(), &Local, app.cfg.day_boundary_hour);
    let year = resolve_year(app, year)?;
    print_year(&load_year_stats(&app.store, year, today, &Local)?);
    Ok(())
}

/// The year given, or the year the review opens on; an error names the years with activity.
pub(crate) fn resolve_year(app: &App, year: Option<i32>) -> Result<i32> {
    let today = local_date(Utc::now(), &Local, app.cfg.day_boundary_hour);
    let offered = years_offered(&app.store.stats_active_dates(false)?);
    let year = year.unwrap_or_else(|| default_year(today, &offered));
    if !offered.contains(&year) {
        let list: Vec<String> = offered.iter().map(|y| y.to_string()).collect();
        bail!(
            "no activity in {year}; years with activity: {}",
            if list.is_empty() {
                "none".into()
            } else {
                list.join(", ")
            }
        );
    }
    Ok(year)
}

fn hours(minutes: i64) -> String {
    format!("{:.1} h", minutes as f64 / 60.0)
}

fn print_year(y: &YearStats) {
    let mut cover = format!("{} in numbers", y.year);
    if let Some(since) = y.data_since {
        cover.push_str(&format!(" · data since {since}"));
    }
    if let Some(as_of) = y.as_of {
        cover.push_str(&format!(" · as of {as_of}"));
    }
    println!("{cover}\n");
    println!("Active time      {}", hours(y.active_minutes));
    println!("Active days      {}", y.active_days);
    println!("Sessions         {}", y.sessions);
    println!("Turns            {}", y.turns);
    println!("Changed files    {}", y.files_changed);
    println!("Lines            +{} −{}", y.lines_added, y.lines_removed);
    println!(
        "Projects         {} active, {} created",
        y.projects_active, y.projects_created
    );

    println!("\nRhythm");
    if let Some(run) = &y.longest_run {
        println!(
            "  Longest run    {} days ({} ~ {})",
            run.days, run.start, run.end
        );
    }
    if let Some((date, minutes)) = y.busiest_day {
        println!("  Busiest day    {date} ({})", hours(minutes));
    }
    if let Some(m) = y
        .months
        .iter()
        .filter(|m| m.active_minutes > 0)
        .max_by_key(|m| m.active_minutes)
    {
        println!(
            "  Busiest month  {}-{:02} ({})",
            y.year,
            m.month,
            hours(m.active_minutes)
        );
    }
    for m in y.months.iter().filter(|m| m.active_minutes > 0) {
        println!(
            "  {}-{:02}  {:>8}",
            y.year,
            m.month,
            hours(m.active_minutes)
        );
    }

    if !y.projects.is_empty() {
        println!("\nProjects");
        for p in &y.projects {
            println!(
                "  {:<28} {:>8}  {:>4.1}%  {:>3} days  {:>4} sessions  +{} −{}  {} ~ {}",
                p.name,
                hours(p.active_minutes),
                p.share_pct,
                p.active_days,
                p.sessions,
                p.lines_added,
                p.lines_removed,
                p.first_date,
                p.last_date
            );
        }
    }
    if !y.agents.is_empty() {
        println!("\nAgents");
        for a in &y.agents {
            println!(
                "  {:<20} {:>8}  {:>4.1}%",
                a.agent.product_name(),
                hours(a.active_minutes),
                a.share_pct
            );
        }
    }
    if y.total_tool_calls > 0 {
        println!("\nWays of working ({} tool calls)", y.total_tool_calls);
        for t in y.tools.iter().filter(|t| t.calls > 0) {
            println!("  {:<24} {:>4.1}%", t.label, t.share_pct);
        }
    }
    println!(
        "\nTokens           {} ({:.0}% from cache, {} models)",
        y.tokens.usage.total(),
        y.tokens.cache_hit_pct,
        y.models_used
    );
}
