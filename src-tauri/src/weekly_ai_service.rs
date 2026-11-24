use crate::ai_service::{
    credential_api_key, render_template, request_chat_logged, validate_model_url,
};
use crate::credential_service;
use crate::error::CommandError;
use crate::models::{GenerateWeeklyInput, WeeklyGenerationPreview, WorkdayStatus};
use crate::storage::weekly::WeeklyGenerationRecord;
use crate::storage::{DailyReport, Storage};
use serde_json::{json, Value};
use std::collections::HashMap;

pub fn weekly_preview(
    storage: &Storage,
    input: &GenerateWeeklyInput,
) -> Result<WeeklyGenerationPreview, CommandError> {
    crate::storage::validate_lengths(&input.manual_input, "")?;
    if input.next_week_plan.chars().count() > 20_000 {
        return Err(CommandError::invalid_input(
            "下周计划不能超过 20000 个字符。",
        ));
    }
    let weekly = storage.get_or_create_weekly(&input.kind, &input.week_start)?;
    let selected = storage.archived_daily_for_week(&input.week_start, &input.selected_dates)?;
    let coverage = storage.weekly_coverage(&input.week_start, Some(&input.selected_dates))?;
    let source_signature = crate::storage::weekly::source_signature(&selected);
    let template = storage.active_prompt(&input.kind)?;
    let settings = storage.model_settings(credential_service::has_api_key()?)?;
    validate_model_url(&settings)?;
    let workday_statuses = crate::workday_service::get_week_statuses(storage, &input.week_start)?;
    let materials = weekly_materials(input, &selected, &workday_statuses)?;
    let daily_text = format_daily_reports(&selected);
    let mut variables = HashMap::from([
        ("weekStart".to_owned(), weekly.week_start.clone()),
        ("weekEnd".to_owned(), weekly.week_end.clone()),
        ("dailyReports".to_owned(), daily_text),
        (
            "manualInput".to_owned(),
            if input.manual_input.trim().is_empty() {
                "（用户未补充其他工作）".to_owned()
            } else {
                input.manual_input.clone()
            },
        ),
        (
            "nextWeekPlan".to_owned(),
            if input.next_week_plan.trim().is_empty() {
                "（用户未填写，不得自行生成计划）".to_owned()
            } else {
                input.next_week_plan.clone()
            },
        ),
    ]);
    let prompt = format!(
        "{}\n\n每日日历状态：\n{}",
        render_template(&template.content, &mut variables),
        format_workday_statuses(&workday_statuses)
    );
    Ok(WeeklyGenerationPreview {
        kind: input.kind.clone(),
        week_start: weekly.week_start,
        week_end: weekly.week_end,
        prompt,
        materials,
        model: settings.model,
        template_id: template.id,
        template_version: template.version,
        coverage,
        source_signature,
    })
}

pub async fn generate_weekly(
    storage: &Storage,
    input: GenerateWeeklyInput,
) -> Result<crate::models::WeeklyReport, CommandError> {
    if let Some(existing) = storage.get_weekly(&input.kind, &input.week_start)? {
        if !existing.content.trim().is_empty() && !input.allow_overwrite {
            return Err(CommandError::service(
                "overwrite_required",
                "当前周报已有草稿，重新生成会把旧稿保存为历史版本。请确认后继续。",
            ));
        }
    }
    let preview = weekly_preview(storage, &input)?;
    let settings = storage.model_settings(true)?;
    let api_key = credential_api_key(storage, "weekly_report")?;
    let output = request_chat_logged(
        storage,
        &settings,
        &api_key,
        &preview.prompt,
        "weekly_report",
    )
    .await?
    .content;
    let report = storage.save_weekly_generation(WeeklyGenerationRecord {
        kind: input.kind,
        week_start: input.week_start,
        manual_input: input.manual_input,
        next_week_plan: input.next_week_plan,
        content: output.clone(),
        model_raw_output: output,
        model_name: settings.model,
        prompt_snapshot: preview.prompt,
        input_materials: preview.materials,
        selected_dates: input.selected_dates,
        source_signature: preview.source_signature,
    })?;
    storage.log(
        "info",
        "weekly_report.generated",
        "周报草稿已保存",
        json!({"reportId": report.id, "kind": report.kind, "weekStart": report.week_start}),
    );
    Ok(report)
}

fn weekly_materials(
    input: &GenerateWeeklyInput,
    reports: &[DailyReport],
    workday_statuses: &[WorkdayStatus],
) -> Result<String, CommandError> {
    let materials = json!({
        "reportType": if input.kind == "company" { "公司周报" } else { "学校实习周报" },
        "weekStart": input.week_start,
        "workdayStatuses": workday_statuses,
        "selectedArchivedDailyReports": reports.iter().map(|report| json!({
            "id": report.id,
            "date": report.report_date,
            "updatedAt": report.updated_at,
            "content": report.content,
            "manualInput": report.manual_input,
        })).collect::<Vec<Value>>(),
        "manualInput": input.manual_input,
        "nextWeekPlan": input.next_week_plan,
    });
    serde_json::to_string_pretty(&materials)
        .map_err(|_| CommandError::invalid_input("无法组装周报发送材料。"))
}

fn format_daily_reports(reports: &[DailyReport]) -> String {
    if reports.is_empty() {
        return "（本周未选择已归档日报，只能依据用户补充内容保持简短）".to_owned();
    }
    reports
        .iter()
        .map(|report| {
            format!(
                "日期：{}\n已归档日报：\n{}\n当日手工补充：\n{}",
                report.report_date,
                report.content,
                if report.manual_input.trim().is_empty() {
                    "无"
                } else {
                    &report.manual_input
                }
            )
        })
        .collect::<Vec<_>>()
        .join("\n\n---\n\n")
}

fn format_workday_statuses(statuses: &[WorkdayStatus]) -> String {
    statuses
        .iter()
        .map(|status| {
            if status.reason.is_empty() {
                format!("{}：{}", status.date, status.label)
            } else {
                format!("{}：{}（{}）", status.date, status.label, status.reason)
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}
