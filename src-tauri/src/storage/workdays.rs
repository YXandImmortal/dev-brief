use super::{now, validate_report_date, Storage};
use crate::error::CommandError;
use crate::models::{WorkdayOverride, WorkdayOverrideInput, WorkdaySettings, WorkdayStatus};
use chrono::{Datelike, NaiveDate};
use rusqlite::{params, OptionalExtension, Row};
use std::collections::HashSet;

impl Storage {
    pub fn workday_weekdays(&self) -> Result<Vec<u8>, CommandError> {
        if let Some(value) = self.get_setting("workday_weekdays")? {
            return serde_json::from_str(&value)
                .map_err(|_| CommandError::invalid_input("常规工作日设置格式不正确。"));
        }
        let connection = self.lock_connection()?;
        let weekdays: String = connection.query_row(
            "SELECT weekdays FROM reminder_rules WHERE kind = 'daily'",
            [],
            |row| row.get(0),
        )?;
        serde_json::from_str(&weekdays)
            .map_err(|_| CommandError::invalid_input("常规工作日设置格式不正确。"))
    }

    pub fn save_workday_weekdays(&self, weekdays: &[u8]) -> Result<(), CommandError> {
        validate_weekdays(weekdays)?;
        let value = serde_json::to_string(weekdays)
            .map_err(|_| CommandError::invalid_input("常规工作日设置格式不正确。"))?;
        self.set_setting("workday_weekdays", &value)
    }

    pub fn workday_settings(&self) -> Result<WorkdaySettings, CommandError> {
        let weekdays = self.workday_weekdays()?;
        let connection = self.lock_connection()?;
        let mut statement = connection.prepare(
            "SELECT id, date, kind, reason, created_at, updated_at
             FROM workday_overrides ORDER BY date DESC, kind",
        )?;
        let rows = statement.query_map([], map_override)?;
        let overrides = rows.collect::<Result<Vec<_>, _>>()?;
        Ok(WorkdaySettings {
            weekdays,
            overrides,
        })
    }

    pub fn upsert_workday_override(
        &self,
        input: WorkdayOverrideInput,
    ) -> Result<WorkdayOverride, CommandError> {
        validate_report_date(&input.date)?;
        if !matches!(input.kind.as_str(), "holiday" | "overtime") {
            return Err(CommandError::invalid_input("日期例外类型不正确。"));
        }
        if input.reason.chars().count() > 200 {
            return Err(CommandError::invalid_input("日期备注不能超过 200 个字符。"));
        }
        let connection = self.lock_connection()?;
        let timestamp = now();
        connection.execute(
            "INSERT INTO workday_overrides (date, kind, reason, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?4)
             ON CONFLICT(date, kind) DO UPDATE SET reason = excluded.reason, updated_at = excluded.updated_at",
            params![input.date, input.kind, input.reason.trim(), timestamp],
        )?;
        let id = connection.query_row(
            "SELECT id FROM workday_overrides WHERE date = ?1 AND kind = ?2",
            params![input.date, input.kind],
            |row| row.get(0),
        )?;
        find_override(&connection, id)?
            .ok_or_else(|| CommandError::not_found("保存后未能读取日期例外。"))
    }

    pub fn delete_workday_override(&self, id: i64) -> Result<(), CommandError> {
        let connection = self.lock_connection()?;
        if connection.execute("DELETE FROM workday_overrides WHERE id = ?1", params![id])? == 0 {
            return Err(CommandError::not_found("未找到要删除的日期例外。"));
        }
        Ok(())
    }

    pub fn get_workday_status(&self, date: &str) -> Result<WorkdayStatus, CommandError> {
        validate_report_date(date)?;
        let date_value = NaiveDate::parse_from_str(date, "%Y-%m-%d")
            .map_err(|_| CommandError::invalid_input("日期格式应为 YYYY-MM-DD。"))?;
        let weekday = date_value.weekday().number_from_monday() as u8;
        let base_workday = self.workday_weekdays()?.contains(&weekday);
        let connection = self.lock_connection()?;
        let mut statement = connection.prepare(
            "SELECT id, date, kind, reason, created_at, updated_at
             FROM workday_overrides WHERE date = ?1",
        )?;
        let overrides = statement
            .query_map(params![date], map_override)?
            .collect::<Result<Vec<_>, _>>()?;
        let overtime = overrides.iter().find(|item| item.kind == "overtime");
        let holiday = overrides.iter().find(|item| item.kind == "holiday");
        let (is_workday, override_kind, override_id, reason, label) =
            if let Some(override_value) = overtime {
                (
                    true,
                    Some("overtime".to_owned()),
                    Some(override_value.id),
                    override_value.reason.clone(),
                    "临时加班".to_owned(),
                )
            } else if let Some(override_value) = holiday {
                (
                    false,
                    Some("holiday".to_owned()),
                    Some(override_value.id),
                    override_value.reason.clone(),
                    "节假日/调休".to_owned(),
                )
            } else {
                (
                    base_workday,
                    None,
                    None,
                    String::new(),
                    if base_workday {
                        "工作日"
                    } else {
                        "休息日"
                    }
                    .to_owned(),
                )
            };
        Ok(WorkdayStatus {
            date: date.to_owned(),
            weekday,
            base_workday,
            is_workday,
            override_kind,
            override_id,
            reason,
            label,
        })
    }
}

fn validate_weekdays(weekdays: &[u8]) -> Result<(), CommandError> {
    if weekdays.is_empty() || weekdays.iter().any(|weekday| !(1..=7).contains(weekday)) {
        return Err(CommandError::invalid_input(
            "常规工作日不能为空且必须在周一至周日之间。",
        ));
    }
    let unique: HashSet<_> = weekdays.iter().collect();
    if unique.len() != weekdays.len() {
        return Err(CommandError::invalid_input("常规工作日不能重复。"));
    }
    Ok(())
}

fn find_override(
    connection: &rusqlite::Connection,
    id: i64,
) -> Result<Option<WorkdayOverride>, rusqlite::Error> {
    connection
        .query_row(
            "SELECT id, date, kind, reason, created_at, updated_at
             FROM workday_overrides WHERE id = ?1",
            params![id],
            map_override,
        )
        .optional()
}

fn map_override(row: &Row<'_>) -> rusqlite::Result<WorkdayOverride> {
    Ok(WorkdayOverride {
        id: row.get(0)?,
        date: row.get(1)?,
        kind: row.get(2)?,
        reason: row.get(3)?,
        created_at: row.get(4)?,
        updated_at: row.get(5)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn holiday_and_overtime_follow_the_report_date() {
        let storage =
            Storage::from_connection(rusqlite::Connection::open_in_memory().unwrap()).unwrap();
        storage.save_workday_weekdays(&[1, 2, 3, 4, 5]).unwrap();
        assert!(!storage.get_workday_status("2026-11-21").unwrap().is_workday);
        assert!(storage.get_workday_status("2026-11-20").unwrap().is_workday);

        storage
            .upsert_workday_override(WorkdayOverrideInput {
                date: "2026-11-20".to_owned(),
                kind: "holiday".to_owned(),
                reason: "调休".to_owned(),
            })
            .unwrap();
        assert!(!storage.get_workday_status("2026-11-20").unwrap().is_workday);

        let overtime = storage
            .upsert_workday_override(WorkdayOverrideInput {
                date: "2026-11-21".to_owned(),
                kind: "overtime".to_owned(),
                reason: "版本验证".to_owned(),
            })
            .unwrap();
        let status = storage.get_workday_status("2026-11-21").unwrap();
        assert!(status.is_workday);
        assert_eq!(status.label, "临时加班");
        assert_eq!(status.reason, "版本验证");
        assert_eq!(status.override_id, Some(overtime.id));

        storage.delete_workday_override(overtime.id).unwrap();
        assert!(!storage.get_workday_status("2026-11-21").unwrap().is_workday);
    }
}
