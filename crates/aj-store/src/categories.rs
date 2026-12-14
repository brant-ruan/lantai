//! Category metadata and atomic placement of projects within the sidebar tree.
use crate::Store;
use anyhow::{ensure, Result};
use rusqlite::{params, Connection};
use unicode_segmentation::UnicodeSegmentation;

#[derive(Debug, serde::Serialize)]
pub struct Category {
    pub id: i64,
    pub name: String,
    pub icon: Option<String>,
}

pub(crate) fn check_icon(icon: Option<&str>) -> Result<()> {
    static EMOJI: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"[\p{Extended_Pictographic}\p{Regional_Indicator}\u{20e3}]").unwrap()
    });
    if let Some(s) = icon {
        ensure!(
            s.graphemes(true).count() == 1 && !s.contains(char::is_control) && EMOJI.is_match(s),
            "Choose a single emoji"
        );
    }
    Ok(())
}

pub(crate) fn place(conn: &Connection, id: i64, category: Option<i64>) -> Result<()> {
    ensure!(
        conn.execute(
            "UPDATE logical_projects SET category_id=?2 WHERE id=?1",
            params![id, category]
        )? == 1,
        "Unknown project"
    );
    Ok(())
}

impl Store {
    pub fn categories(&self) -> Result<Vec<Category>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id,name,icon FROM project_categories ORDER BY sort_order,id")?;
        let rows = stmt
            .query_map([], |r| {
                Ok(Category {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    icon: r.get(2)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(rows)
    }

    pub fn save_category(&self, id: Option<i64>, name: &str, icon: Option<&str>) -> Result<i64> {
        let name = name.trim();
        ensure!(!name.is_empty(), "Enter a category name");
        check_icon(icon)?;
        if let Some(id) = id {
            ensure!(
                self.conn.execute(
                    "UPDATE project_categories SET name=?2, icon=?3 WHERE id=?1",
                    params![id, name, icon]
                )? == 1,
                "Unknown category"
            );
            Ok(id)
        } else {
            self.conn.execute("INSERT INTO project_categories(name,icon,sort_order) SELECT ?1,?2,COALESCE(MAX(sort_order),-1)+1 FROM project_categories",params![name,icon])?;
            Ok(self.conn.last_insert_rowid())
        }
    }

    pub fn delete_category(&self, id: i64) -> Result<()> {
        self.conn
            .execute("DELETE FROM project_categories WHERE id=?1", [id])?;
        Ok(())
    }

    pub fn reorder_categories(&mut self, ids: &[i64]) -> Result<()> {
        let tx = self.conn.transaction()?;
        for (pos, id) in ids.iter().enumerate() {
            tx.execute(
                "UPDATE project_categories SET sort_order=?1 WHERE id=?2",
                params![pos as i64, id],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn set_project_icon(&self, id: i64, icon: Option<&str>) -> Result<()> {
        check_icon(icon)?;
        ensure!(
            self.conn.execute(
                "UPDATE logical_projects SET icon=?2 WHERE id=?1",
                params![id, icon]
            )? == 1,
            "Unknown project"
        );
        Ok(())
    }
}
