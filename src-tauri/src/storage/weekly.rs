use super::{map_daily_report, now, validate_report_date, DailyReport, Storage};
use crate::error::CommandError;
use crate::models::{SaveWeeklyReportInput, WeeklyCoverageDay, WeeklyReport};
use chrono::{Datelike, Duration, NaiveDate};
use rusqlite::{params, Connection, OptionalExtension, Row, Transaction};
use std::collections::HashMap;

#[derive(Debug)]
pub struct WeeklyGenerationRecord {
    pub kind: String,
    pub week_start: String,
    pub manual_input: String,
    pub next_week_plan: String,
    pub content: String,
    pub model_raw_output: String,
    pub model_name: String,
    pub prompt_snapshot: String,
    pub input_materials: String,
    pub selected_dates: Vec<String>,
    pub source_signature: String,
}

impl Storage {
    pub fn get_or_create_weekly(
        &self,
        kind: &str,
        week_start: &str,
    ) -> Result<WeeklyReport, CommandError> {
        let (week_start, week_end) = validate_week(kind, week_start)?;
        let connection = self.lock_connection()?;
        let timestamp = now();
        connection.execute(
            "INSERT OR IGNORE INTO weekly_reports (
                kind, week_start, week_end, status, created_at, updated_at
             ) VALUES (?1, ?2, ?3, 'draft', ?4, ?4)",
            params![kind, week_start, week_end, timestamp],
        )?;
        find_weekly(&connection, kind, &week_start)?
            .ok_or_else(|| CommandError::not_found("无法创建或读取周报。"))
    }

    pub fn get_weekly(
        &self,
        kind: &str,
        week_start: &str,
    ) -> Result<Option<WeeklyReport>, CommandError> {
        let (_, week_start) = validate_week_kind_and_date(kind, week_start)?;
        let connection = self.lock_connection()?;
        find_weekly(&connection, kind, &week_start).map_err(CommandError::from)
    }

    pub fn list_weekly_reports(
        &self,
        kind: Option<&str>,
    ) -> Result<Vec<WeeklyReport>, CommandError> {
        if let Some(kind) = kind {
            validate_weekly_kind(kind)?;
        }
        let connection = self.lock_connection()?;
        match kind {
            Some(kind) => {
                let mut statement = connection.prepare(&weekly_select(
                    "WHERE kind = ?1 ORDER BY week_start DESC LIMIT 104",
                ))?;
                let rows = statement.query_map(params![kind], map_weekly)?;
                Ok(rows.collect::<Result<Vec<_>, _>>()?)
            }
            None => {
                let mut statement = connection
                    .prepare(&weekly_select("ORDER BY week_start DESC, kind LIMIT 104"))?;
                let rows = statement.query_map([], map_weekly)?;
                Ok(rows.collect::<Result<Vec<_>, _>>()?)
            }
        }
    }

    pub fn weekly_coverage(
        &self,
        week_start: &str,
        selected_dates: Option<&[String]>,
    ) -> Result<Vec<WeeklyCoverageDay>, CommandError> {
        let start = NaiveDate::parse_from_str(week_start, "%Y-%m-%d")
            .map_err(|_| CommandError::invalid_input("周报开始日期格式不正确。"))?;
        let reports = self.daily_reports_for_week(week_start)?;
        let by_date: HashMap<String, DailyReport> = reports
            .into_iter()
            .map(|report| (report.report_date.clone(), report))
            .collect();
        let mut coverage = Vec::new();
        for offset in 0..7 {
            let date = (start + Duration::days(offset))
                .format("%Y-%m-%d")
                .to_string();
            let report = by_date.get(&date);
            let archived = report
                .map(|item| item.status == "archived")
                .unwrap_or(false);
            let selected = archived
                && selected_dates
                    .map(|dates| dates.contains(&date))
                    .unwrap_or(true);
            let workday = self.get_workday_status(&date)?;
            coverage.push(WeeklyCoverageDay {
                date: date.clone(),
                daily_report_id: report.map(|item| item.id),
                status: match report {
                    Some(item) if item.status == "archived" => "archived".to_owned(),
                    Some(_) => "draft".to_owned(),
                    None => "missing".to_owned(),
                },
                selected,
                excluded: report.is_some() && !selected,
                is_workday: workday.is_workday,
                override_kind: workday.override_kind,
            });
        }
        Ok(coverage)
    }

    pub fn save_weekly_report(
        &self,
        input: SaveWeeklyReportInput,
    ) -> Result<WeeklyReport, CommandError> {
        super::validate_lengths(&input.manual_input, &input.content)?;
        if input.next_week_plan.chars().count() > 20_000 {
            return Err(CommandError::invalid_input(
                "下周计划不能超过 20000 个字符。",
            ));
        }
        let selected = self.archived_daily_for_week(&input.week_start, &input.selected_dates)?;
        let signature = source_signature(&selected);
        let (week_start, week_end) = validate_week(&input.kind, &input.week_start)?;
        let mut connection = self.lock_connection()?;
        let transaction = connection.transaction()?;
        transaction.execute(
            "INSERT INTO weekly_reports (
                kind, week_start, week_end, manual_input, next_week_plan, content,
                status, source_signature, selection_configured, stale, created_at, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'draft', ?7, 1, 0, ?8, ?8)
             ON CONFLICT(kind, week_start) DO UPDATE SET
                manual_input = excluded.manual_input,
                next_week_plan = excluded.next_week_plan,
                content = excluded.content,
                source_signature = excluded.source_signature,
                selection_configured = 1,
                stale = 0, updated_at = excluded.updated_at",
            params![
                input.kind,
                week_start,
                week_end,
                input.manual_input,
                input.next_week_plan,
                input.content,
                signature,
                now()
            ],
        )?;
        let report = find_weekly(&transaction, &input.kind, &week_start)?
            .ok_or_else(|| CommandError::not_found("保存后未能读取周报。"))?;
        replace_weekly_links(&transaction, report.id, &selected)?;
        transaction.commit()?;
        drop(connection);
        self.get_weekly(&input.kind, &week_start)?
            .ok_or_else(|| CommandError::not_found("保存后未能读取周报。"))
    }

    pub fn archive_weekly_report(
        &self,
        kind: &str,
        week_start: &str,
    ) -> Result<WeeklyReport, CommandError> {
        let (_, week_start) = validate_week_kind_and_date(kind, week_start)?;
        let connection = self.lock_connection()?;
        let report = find_weekly(&connection, kind, &week_start)?
            .ok_or_else(|| CommandError::not_found("未找到要归档的周报，请先保存草稿。"))?;
        if report.content.trim().is_empty() {
            return Err(CommandError::invalid_input("周报内容不能为空。"));
        }
        connection.execute(
            "UPDATE weekly_reports SET status = 'archived',
             archived_at = COALESCE(archived_at, ?2), updated_at = ?2
             WHERE id = ?1",
            params![report.id, now()],
        )?;
        find_weekly(&connection, kind, &week_start)?
            .ok_or_else(|| CommandError::not_found("归档后未能读取周报。"))
    }

    pub fn save_weekly_generation(
        &self,
        input: WeeklyGenerationRecord,
    ) -> Result<WeeklyReport, CommandError> {
        super::validate_lengths(&input.manual_input, &input.content)?;
        let selected = self.archived_daily_for_week(&input.week_start, &input.selected_dates)?;
        let (week_start, week_end) = validate_week(&input.kind, &input.week_start)?;
        let mut connection = self.lock_connection()?;
        let timestamp = now();
        let transaction = connection.transaction()?;
        let previous = find_weekly(&transaction, &input.kind, &week_start)?;
        if let Some(previous) = &previous {
            if !previous.content.trim().is_empty() {
                transaction.execute(
                    "INSERT INTO report_versions (
                        report_type, report_id, content, model_raw_output, created_at
                     ) VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![
                        input.kind,
                        previous.id,
                        previous.content,
                        previous.model_raw_output,
                        timestamp
                    ],
                )?;
            }
        }
        transaction.execute(
            "INSERT INTO weekly_reports (
                kind, week_start, week_end, manual_input, next_week_plan, content,
                model_raw_output, model_name, prompt_snapshot, input_materials,
                model_generated_at, status, source_signature, selection_configured, stale, created_at, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11,
                       'draft', ?12, 1, 0, ?13, ?13)
             ON CONFLICT(kind, week_start) DO UPDATE SET
                manual_input = excluded.manual_input,
                next_week_plan = excluded.next_week_plan,
                content = excluded.content,
                model_raw_output = excluded.model_raw_output,
                model_name = excluded.model_name,
                prompt_snapshot = excluded.prompt_snapshot,
                input_materials = excluded.input_materials,
                model_generated_at = excluded.model_generated_at,
                status = 'draft', archived_at = NULL,
                source_signature = excluded.source_signature,
                selection_configured = 1,
                stale = 0, updated_at = excluded.updated_at",
            params![
                input.kind,
                week_start,
                week_end,
                input.manual_input,
                input.next_week_plan,
                input.content,
                input.model_raw_output,
                input.model_name,
                input.prompt_snapshot,
                input.input_materials,
                timestamp,
                input.source_signature,
                timestamp
            ],
        )?;
        let report = find_weekly(&transaction, &input.kind, &week_start)?
            .ok_or_else(|| CommandError::not_found("生成后未能保存周报。"))?;
        replace_weekly_links(&transaction, report.id, &selected)?;
        transaction.commit()?;
        drop(connection);
        self.get_weekly(&input.kind, &week_start)?
            .ok_or_else(|| CommandError::not_found("生成后未能读取周报。"))
    }

    pub fn weekly_selected_dates(
        &self,
        weekly_report_id: i64,
    ) -> Result<Vec<String>, CommandError> {
        let connection = self.lock_connection()?;
        let mut statement = connection.prepare(
            "SELECT d.report_date FROM weekly_report_days w
             JOIN daily_reports d ON d.id = w.daily_report_id
             WHERE w.weekly_report_id = ?1 ORDER BY d.report_date",
        )?;
        let rows = statement.query_map(params![weekly_report_id], |row| row.get(0))?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    pub fn archived_daily_for_week(
        &self,
        week_start: &str,
        selected_dates: &[String],
    ) -> Result<Vec<DailyReport>, CommandError> {
        let reports = self.daily_reports_for_week(week_start)?;
        let by_date: HashMap<String, DailyReport> = reports
            .into_iter()
            .map(|report| (report.report_date.clone(), report))
            .collect();
        let mut selected = Vec::new();
        for date in selected_dates {
            if !date_in_week(week_start, date)? {
                return Err(CommandError::invalid_input("所选日报不属于当前报告周。"));
            }
            let report = by_date.get(date).ok_or_else(|| {
                CommandError::invalid_input(format!(
                    "{date} 没有已归档日报，不能作为周报事实来源。"
                ))
            })?;
            if report.status != "archived" {
                return Err(CommandError::invalid_input(format!(
                    "{date} 的日报尚未归档，请先审核归档后再生成周报。"
                )));
            }
            selected.push(report.clone());
        }
        selected.sort_by(|a, b| a.report_date.cmp(&b.report_date));
        Ok(selected)
    }

    fn daily_reports_for_week(&self, week_start: &str) -> Result<Vec<DailyReport>, CommandError> {
        let start = NaiveDate::parse_from_str(week_start, "%Y-%m-%d")
            .map_err(|_| CommandError::invalid_input("周报开始日期格式不正确。"))?;
        let end = (start + Duration::days(6)).format("%Y-%m-%d").to_string();
        let connection = self.lock_connection()?;
        let mut statement = connection.prepare(
            "SELECT id, report_date, manual_input, content, model_raw_output,
                    model_name, prompt_snapshot, input_materials, model_generated_at,
                    status, created_at, updated_at, archived_at
             FROM daily_reports WHERE report_date BETWEEN ?1 AND ?2 ORDER BY report_date",
        )?;
        let rows = statement.query_map(params![week_start, end], map_daily_report)?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }
}

fn replace_weekly_links(
    transaction: &Transaction<'_>,
    weekly_report_id: i64,
    daily_reports: &[DailyReport],
) -> Result<(), CommandError> {
    transaction.execute(
        "DELETE FROM weekly_report_days WHERE weekly_report_id = ?1",
        params![weekly_report_id],
    )?;
    for daily in daily_reports {
        transaction.execute(
            "INSERT INTO weekly_report_days (weekly_report_id, daily_report_id) VALUES (?1, ?2)",
            params![weekly_report_id, daily.id],
        )?;
    }
    Ok(())
}

pub fn source_signature(reports: &[DailyReport]) -> String {
    let mut parts: Vec<String> = reports
        .iter()
        .map(|report| format!("{}:{}", report.id, report.updated_at))
        .collect();
    parts.sort();
    parts.join("|")
}

fn find_weekly(
    connection: &Connection,
    kind: &str,
    week_start: &str,
) -> Result<Option<WeeklyReport>, rusqlite::Error> {
    let mut statement =
        connection.prepare(&weekly_select("WHERE kind = ?1 AND week_start = ?2"))?;
    statement
        .query_row(params![kind, week_start], map_weekly)
        .optional()
}

fn weekly_select(suffix: &str) -> String {
    format!(
        "SELECT id, kind, week_start, week_end, manual_input, next_week_plan, content,
                model_raw_output, model_name, prompt_snapshot, input_materials,
                model_generated_at, status, source_signature, stale, selection_configured,
                created_at, updated_at, archived_at
         FROM weekly_reports {suffix}"
    )
}

fn map_weekly(row: &Row<'_>) -> rusqlite::Result<WeeklyReport> {
    Ok(WeeklyReport {
        id: row.get(0)?,
        kind: row.get(1)?,
        week_start: row.get(2)?,
        week_end: row.get(3)?,
        manual_input: row.get(4)?,
        next_week_plan: row.get(5)?,
        content: row.get(6)?,
        model_raw_output: row.get(7)?,
        model_name: row.get(8)?,
        prompt_snapshot: row.get(9)?,
        input_materials: row.get(10)?,
        model_generated_at: row.get(11)?,
        status: row.get(12)?,
        source_signature: row.get(13)?,
        stale: row.get(14)?,
        selection_configured: row.get(15)?,
        created_at: row.get(16)?,
        updated_at: row.get(17)?,
        archived_at: row.get(18)?,
    })
}

fn validate_weekly_kind(kind: &str) -> Result<(), CommandError> {
    if matches!(kind, "company" | "school") {
        Ok(())
    } else {
        Err(CommandError::invalid_input("周报类型不正确。"))
    }
}

fn validate_week_kind_and_date(
    kind: &str,
    week_start: &str,
) -> Result<(NaiveDate, String), CommandError> {
    validate_weekly_kind(kind)?;
    validate_report_date(week_start)?;
    let date = NaiveDate::parse_from_str(week_start, "%Y-%m-%d")
        .map_err(|_| CommandError::invalid_input("周报开始日期格式不正确。"))?;
    Ok((date, date.format("%Y-%m-%d").to_string()))
}

fn validate_week(kind: &str, week_start: &str) -> Result<(String, String), CommandError> {
    let (date, week_start) = validate_week_kind_and_date(kind, week_start)?;
    if date.weekday().number_from_monday() != 1 {
        return Err(CommandError::invalid_input("周报开始日期必须是周一。"));
    }
    let end = (date + Duration::days(6)).format("%Y-%m-%d").to_string();
    Ok((week_start, end))
}

fn date_in_week(week_start: &str, date: &str) -> Result<bool, CommandError> {
    let start = NaiveDate::parse_from_str(week_start, "%Y-%m-%d")
        .map_err(|_| CommandError::invalid_input("周报开始日期格式不正确。"))?;
    let date = NaiveDate::parse_from_str(date, "%Y-%m-%d")
        .map_err(|_| CommandError::invalid_input("所选日报日期格式不正确。"))?;
    Ok(date >= start && date <= start + Duration::days(6))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::SaveDailyReportInput;

    fn test_storage() -> Storage {
        Storage::from_connection(Connection::open_in_memory().unwrap()).unwrap()
    }

    fn save_daily(storage: &Storage, date: &str, archived: bool) {
        storage
            .save_daily_report(SaveDailyReportInput {
                report_date: date.to_owned(),
                manual_input: "手工事实".to_owned(),
                content: format!("{date} 的工作"),
                commit_ids: vec![],
                uncommitted: vec![],
                document_summary_ids: vec![],
            })
            .unwrap();
        if archived {
            storage.archive_daily_report(date).unwrap();
        }
    }

    #[test]
    fn weekly_reports_are_independent_and_track_stale_sources() {
        let storage = test_storage();
        save_daily(&storage, "2026-11-16", true);
        save_daily(&storage, "2026-11-17", false);

        let error = storage
            .archived_daily_for_week("2026-11-16", &["2026-11-17".to_owned()])
            .unwrap_err();
        assert_eq!(error.code, "invalid_input");

        let company = storage
            .save_weekly_report(SaveWeeklyReportInput {
                kind: "company".to_owned(),
                week_start: "2026-11-16".to_owned(),
                manual_input: String::new(),
                next_week_plan: "继续联调".to_owned(),
                content: "公司周报内容".to_owned(),
                selected_dates: vec!["2026-11-16".to_owned()],
            })
            .unwrap();
        let school = storage
            .save_weekly_report(SaveWeeklyReportInput {
                kind: "school".to_owned(),
                week_start: "2026-11-16".to_owned(),
                manual_input: String::new(),
                next_week_plan: "继续学习".to_owned(),
                content: "学校周报内容".to_owned(),
                selected_dates: vec!["2026-11-16".to_owned()],
            })
            .unwrap();
        assert_ne!(company.id, school.id);
        assert_eq!(company.content, "公司周报内容");
        assert_eq!(school.content, "学校周报内容");
        assert!(!company.source_signature.is_empty());

        save_daily(&storage, "2026-11-16", true);
        assert!(
            storage
                .get_weekly("company", "2026-11-16")
                .unwrap()
                .unwrap()
                .stale
        );
        assert!(
            storage
                .get_weekly("school", "2026-11-16")
                .unwrap()
                .unwrap()
                .stale
        );

        let coverage = storage.weekly_coverage("2026-11-16", None).unwrap();
        assert_eq!(coverage[0].status, "archived");
        assert_eq!(coverage[1].status, "draft");
        assert_eq!(coverage[2].status, "missing");
        assert!(!coverage[5].is_workday);
        storage
            .upsert_workday_override(crate::models::WorkdayOverrideInput {
                date: "2026-11-21".to_owned(),
                kind: "overtime".to_owned(),
                reason: "版本验证".to_owned(),
            })
            .unwrap();
        let overtime_coverage = storage.weekly_coverage("2026-11-16", None).unwrap();
        assert!(overtime_coverage[5].is_workday);
        assert_eq!(
            overtime_coverage[5].override_kind.as_deref(),
            Some("overtime")
        );
    }

    #[test]
    fn weekly_period_must_start_on_monday() {
        let storage = test_storage();
        let error = storage
            .get_or_create_weekly("company", "2026-11-17")
            .unwrap_err();
        assert_eq!(error.code, "invalid_input");
    }
}
