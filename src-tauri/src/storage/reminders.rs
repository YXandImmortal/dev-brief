use super::{now, Storage};
use crate::error::CommandError;
use crate::models::ReminderLog;
use rusqlite::{params, OptionalExtension, Row};

impl Storage {
    pub fn record_reminder_log(
        &self,
        rule_kind: &str,
        target_period: &str,
        scheduled_at: &str,
        action: &str,
        detail: &str,
    ) -> Result<Option<ReminderLog>, CommandError> {
        if !matches!(action, "sent" | "skipped" | "catch_up" | "failed") {
            return Err(CommandError::invalid_input("提醒记录动作不正确。"));
        }
        let connection = self.lock_connection()?;
        let timestamp = now();
        let inserted = connection.execute(
            "INSERT OR IGNORE INTO reminder_logs (
                rule_kind, target_period, scheduled_at, actual_at, action, detail, created_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                rule_kind,
                target_period,
                scheduled_at,
                timestamp,
                action,
                detail,
                timestamp
            ],
        )?;
        if inserted == 0 {
            return Ok(None);
        }
        find_reminder_log(&connection, connection.last_insert_rowid()).map_err(CommandError::from)
    }

    pub fn reminder_log(&self, id: i64) -> Result<Option<ReminderLog>, CommandError> {
        let connection = self.lock_connection()?;
        find_reminder_log(&connection, id).map_err(CommandError::from)
    }

    pub fn list_reminder_logs(&self, limit: u32) -> Result<Vec<ReminderLog>, CommandError> {
        let connection = self.lock_connection()?;
        let mut statement = connection.prepare(
            "SELECT id, rule_kind, target_period, scheduled_at, actual_at, action, detail, created_at
             FROM reminder_logs ORDER BY id DESC LIMIT ?1",
        )?;
        let rows = statement.query_map(params![limit.clamp(1, 200)], map_reminder_log)?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn mark_reminder_failed(&self, id: i64, detail: &str) -> Result<(), CommandError> {
        let connection = self.lock_connection()?;
        connection.execute(
            "UPDATE reminder_logs SET action = 'failed', detail = ?1, actual_at = ?2 WHERE id = ?3",
            params![detail, now(), id],
        )?;
        Ok(())
    }
}

fn find_reminder_log(
    connection: &rusqlite::Connection,
    id: i64,
) -> Result<Option<ReminderLog>, rusqlite::Error> {
    connection
        .query_row(
            "SELECT id, rule_kind, target_period, scheduled_at, actual_at, action, detail, created_at
             FROM reminder_logs WHERE id = ?1",
            params![id],
            map_reminder_log,
        )
        .optional()
}

fn map_reminder_log(row: &Row<'_>) -> rusqlite::Result<ReminderLog> {
    Ok(ReminderLog {
        id: row.get(0)?,
        rule_kind: row.get(1)?,
        target_period: row.get(2)?,
        scheduled_at: row.get(3)?,
        actual_at: row.get(4)?,
        action: row.get(5)?,
        detail: row.get(6)?,
        created_at: row.get(7)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scheduled_reminder_is_deduplicated() {
        let storage =
            Storage::from_connection(rusqlite::Connection::open_in_memory().unwrap()).unwrap();
        let first = storage
            .record_reminder_log(
                "daily",
                "2026-11-20",
                "2026-11-20T17:40:00+08:00",
                "sent",
                "测试",
            )
            .unwrap();
        let duplicate = storage
            .record_reminder_log(
                "daily",
                "2026-11-20",
                "2026-11-20T17:40:00+08:00",
                "sent",
                "测试",
            )
            .unwrap();
        assert!(first.is_some());
        assert!(duplicate.is_none());
        assert_eq!(storage.list_reminder_logs(10).unwrap().len(), 1);
    }
}
