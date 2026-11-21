use crate::error::CommandError;
use crate::models::{OperationResult, ReminderRule};
use crate::storage::Storage;
use crate::windowing::show_main_window;
use chrono::{DateTime, Datelike, Duration, Local, TimeZone};
use serde_json::json;
use std::thread;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::{NotificationExt, Result as NotificationResult};

pub fn start_reminder_loop(app: AppHandle) {
    thread::spawn(move || {
        thread::sleep(std::time::Duration::from_secs(2));
        loop {
            if let Err(error) = check_reminders(&app) {
                eprintln!("Reminder check failed: {}", error.message);
            }
            thread::sleep(std::time::Duration::from_secs(30));
        }
    });
}

pub fn register_notification_actions(app: &AppHandle) -> NotificationResult<()> {
    let handle = app.clone();
    app.notification().on_action(move |action| {
        if action.action_id() != "tap" {
            return;
        }
        if let Some(notification) = action.notification() {
            let storage = handle.state::<Storage>();
            if let Ok(Some(log)) = storage.reminder_log(notification.id() as i64) {
                let _ = handle.emit(
                    "reminder-open",
                    json!({ "kind": log.rule_kind, "period": log.target_period }),
                );
            }
        }
        show_main_window(&handle);
    })
}

pub fn send_test_notification(app: &AppHandle) -> Result<OperationResult, CommandError> {
    send_notification(
        app,
        "DevBrief 通知测试",
        "如果你看到这条通知，说明当前应用可以发送 Windows 通知。点击可打开主窗口。",
        -1,
    )?;
    Ok(OperationResult {
        success: true,
        message: "测试通知已发送，请检查 Windows 通知中心。".to_owned(),
        path: None,
    })
}

fn check_reminders(app: &AppHandle) -> Result<(), CommandError> {
    let storage = app.state::<Storage>();
    let now = Local::now();
    for rule in storage
        .list_reminder_rules()?
        .into_iter()
        .filter(|rule| rule.enabled)
    {
        let Some(candidate) = candidate(&rule, now) else {
            continue;
        };
        let workday = storage.get_workday_status(&candidate.period)?;
        if rule.kind == "daily" && !workday.is_workday {
            storage.record_reminder_log(
                &candidate.rule_kind,
                &candidate.period,
                &candidate.scheduled.to_rfc3339(),
                "skipped",
                &format!("{}，日报提醒跳过。", workday.label),
            )?;
            continue;
        }
        let archived = match rule.kind.as_str() {
            "daily" => storage
                .get_daily_report(&candidate.period)?
                .map(|report| report.status == "archived")
                .unwrap_or(false),
            "company" | "school" => storage
                .get_weekly(&rule.kind, &candidate.period)?
                .map(|report| report.status == "archived")
                .unwrap_or(false),
            _ => false,
        };
        let Some(pending) = evaluate_with_workday(
            &rule,
            &candidate,
            now,
            archived,
            workday.override_kind.as_deref() == Some("overtime"),
        ) else {
            continue;
        };
        let Some(log) = storage.record_reminder_log(
            &pending.rule_kind,
            &pending.period,
            &pending.scheduled_at,
            &pending.action,
            &pending.detail,
        )?
        else {
            continue;
        };
        if pending.action == "skipped" {
            continue;
        }
        if let Err(error) = send_notification(app, &pending.title, &pending.body, log.id) {
            storage.mark_reminder_failed(log.id, &error.message)?;
        }
    }
    Ok(())
}

fn send_notification(
    app: &AppHandle,
    title: &str,
    body: &str,
    id: i64,
) -> Result<(), CommandError> {
    app.notification()
        .builder()
        .title(title)
        .body(body)
        .id(id as i32)
        .show()
        .map_err(|_| {
            CommandError::service(
                "notification_failed",
                "Windows 通知发送失败，请检查系统通知权限和专注助手设置。",
            )
        })
}

struct Candidate {
    rule_kind: String,
    period: String,
    scheduled: DateTime<Local>,
    due: DateTime<Local>,
}

struct PendingReminder {
    rule_kind: String,
    period: String,
    scheduled_at: String,
    action: String,
    detail: String,
    title: String,
    body: String,
}

fn candidate(rule: &ReminderRule, now: DateTime<Local>) -> Option<Candidate> {
    let (hour, minute) = parse_time(&rule.time_of_day)?;
    let (due_date, period) = if rule.kind == "daily" {
        (now.date_naive(), now.format("%Y-%m-%d").to_string())
    } else {
        let current_weekday = now.weekday().number_from_monday() as i64;
        let monday = now.date_naive() - Duration::days(current_weekday - 1);
        let weekday = *rule.weekdays.first()? as i64;
        (
            monday + Duration::days(weekday - 1),
            monday.format("%Y-%m-%d").to_string(),
        )
    };
    let naive_due = due_date.and_hms_opt(hour, minute, 0)?;
    let due = Local.from_local_datetime(&naive_due).single()?;
    let scheduled = due - Duration::minutes(rule.advance_minutes);
    if now < scheduled || now.date_naive() > due.date_naive() {
        return None;
    }
    Some(Candidate {
        rule_kind: rule.kind.clone(),
        period,
        scheduled,
        due,
    })
}

#[cfg(test)]
fn evaluate(
    rule: &ReminderRule,
    candidate: &Candidate,
    now: DateTime<Local>,
    archived: bool,
) -> Option<PendingReminder> {
    evaluate_with_workday(rule, candidate, now, archived, false)
}

fn evaluate_with_workday(
    rule: &ReminderRule,
    candidate: &Candidate,
    now: DateTime<Local>,
    archived: bool,
    overtime: bool,
) -> Option<PendingReminder> {
    let (action, detail) = if archived {
        ("skipped", "对应报告已归档，本次提醒跳过。")
    } else if now > candidate.scheduled + Duration::minutes(5) && !rule.catch_up {
        ("skipped", "已错过计划触发时间，补提醒已关闭。")
    } else if now > candidate.scheduled + Duration::minutes(5) {
        ("catch_up", "应用未运行、休眠或睡眠后补偿提醒。")
    } else {
        ("sent", "按计划触发提醒。")
    };
    let title = match rule.kind.as_str() {
        "daily" => "DevBrief 日报待审核".to_owned(),
        "company" => "DevBrief 公司周报待处理".to_owned(),
        "school" => "DevBrief 学校周报待处理".to_owned(),
        _ => return None,
    };
    Some(PendingReminder {
        rule_kind: candidate.rule_kind.clone(),
        period: candidate.period.clone(),
        scheduled_at: candidate.scheduled.to_rfc3339(),
        action: action.to_owned(),
        detail: detail.to_owned(),
        title,
        body: format!(
            "{}报告周期：{}，截止 {}。点击打开对应页面；归档后不再提醒。",
            if overtime { "临时加班日，" } else { "" },
            candidate.period,
            candidate.due.format("%Y-%m-%d %H:%M")
        ),
    })
}

fn parse_time(value: &str) -> Option<(u32, u32)> {
    let mut parts = value.split(':');
    let hour = parts.next()?.parse().ok()?;
    let minute = parts.next()?.parse().ok()?;
    if parts.next().is_some() || hour > 23 || minute > 59 {
        return None;
    }
    Some((hour, minute))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Timelike;

    fn daily_rule(catch_up: bool) -> ReminderRule {
        ReminderRule {
            kind: "daily".to_owned(),
            enabled: true,
            weekdays: vec![1, 2, 3, 4, 5],
            time_of_day: "18:00".to_owned(),
            advance_minutes: 20,
            catch_up,
            updated_at: String::new(),
        }
    }

    fn at(hour: u32, minute: u32) -> DateTime<Local> {
        Local
            .with_ymd_and_hms(2026, 11, 20, hour, minute, 0)
            .single()
            .unwrap()
    }

    #[test]
    fn computes_daily_trigger_and_catch_up() {
        let rule = daily_rule(true);
        let on_time = candidate(&rule, at(17, 45)).unwrap();
        assert_eq!(
            evaluate(&rule, &on_time, at(17, 45), false).unwrap().action,
            "sent"
        );
        let late = candidate(&rule, at(18, 10)).unwrap();
        assert_eq!(
            evaluate(&rule, &late, at(18, 10), false).unwrap().action,
            "catch_up"
        );
        assert_eq!(
            evaluate(&rule, &late, at(18, 10), true).unwrap().action,
            "skipped"
        );
        assert_eq!(
            evaluate(&rule, &late, at(18, 10), false).unwrap().rule_kind,
            "daily"
        );
    }

    #[test]
    fn respects_disabled_catch_up_and_workdays() {
        let rule = daily_rule(false);
        let late = candidate(&rule, at(18, 10)).unwrap();
        assert_eq!(
            evaluate(&rule, &late, at(18, 10), false).unwrap().action,
            "skipped"
        );
        let saturday = Local
            .with_ymd_and_hms(2026, 11, 21, 17, 45, 0)
            .single()
            .unwrap();
        assert!(candidate(&rule, saturday).is_some());
    }

    #[test]
    fn computes_weekly_period_independently() {
        let rule = ReminderRule {
            kind: "school".to_owned(),
            weekdays: vec![5],
            ..daily_rule(true)
        };
        let candidate = candidate(&rule, at(17, 45)).unwrap();
        assert_eq!(candidate.period, "2026-11-16");
        assert_eq!(candidate.due.hour(), 18);
    }

    #[test]
    fn overtime_notification_is_explicit() {
        let rule = daily_rule(true);
        let candidate = candidate(&rule, at(17, 45)).unwrap();
        let pending = evaluate_with_workday(&rule, &candidate, at(17, 45), false, true).unwrap();
        assert!(pending.body.contains("临时加班日"));
    }
}
