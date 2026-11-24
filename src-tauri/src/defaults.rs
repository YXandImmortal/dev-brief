use crate::error::CommandError;
use crate::storage::now;
use rusqlite::{params, Connection};

pub const DAILY_PROMPT: &str = r#"你是开发者的中文工作报告助手。请根据输入事实撰写公司日报草稿。
报告类型：{{reportType}}
报告日期：{{date}}

必须遵守：
1. 只能依据下方提交元数据、未提交修改事实和手工描述组织语言，不得虚构需求、指标、成果、问题或计划。
2. Git 数据不能证明会议、调试、学习或未提交工作；无提交不等于无工作。
3. 信息不足时输出简短草稿并注明可补充的信息，不得为篇幅补全事实。
4. 不输出源代码、diff 或与本报告无关的解释。

已选 Git 提交元数据：
{{commits}}

手工工作内容：
{{manualInput}}

请用简洁中文输出“今日工作”“问题与处理”“后续安排”三个栏目；没有事实依据的栏目写“暂无补充”。"#;

pub const COMPANY_PROMPT: &str = r#"你是开发者的中文公司周报助手。请将本周已归档日报去重、归并同类工作，不要简单拼接。
报告周：{{weekStart}} 至 {{weekEnd}}

只能依据输入事实，不得虚构成果、指标、问题或计划。下周计划只能采用用户手工输入。
本周已选归档日报：
{{dailyReports}}

用户补充的会议、联调、学习和问题处理：
{{manualInput}}

用户填写的下周计划：
{{nextWeekPlan}}

请输出“本周工作”“问题与解决”“收获与总结”“下周计划”四个栏目，信息不足时保持简短。"#;

pub const SCHOOL_PROMPT: &str = r#"你是软件工程实习生的中文学校周报助手。请基于事实突出实践内容、学习收获和问题反思。
报告周：{{weekStart}} 至 {{weekEnd}}

不得虚构实习内容、成果、指标或计划，不要简单拼接日报。
本周已选归档日报：
{{dailyReports}}

用户补充内容：
{{manualInput}}

用户填写的下周学习与工作计划：
{{nextWeekPlan}}

请输出“实习工作内容”“学习收获”“问题与反思”“下周计划”四个栏目，语气温和、真实、简洁。"#;

pub fn seed_defaults(connection: &Connection) -> Result<(), CommandError> {
    let timestamp = now();
    for (key, value) in [
        ("git_path", ""),
        ("include_merges", "false"),
        ("git_timeout_seconds", "20"),
        ("model_base_url", "https://api.deepseek.com"),
        ("model_name", "deepseek-chat"),
        ("model_timeout_seconds", "120"),
        ("model_max_tokens", "6000"),
        ("uncommitted_max_files", "3"),
        ("uncommitted_max_file_kib", "12"),
        ("uncommitted_max_total_kib", "24"),
        ("autostart", "false"),
    ] {
        connection.execute(
            "INSERT OR IGNORE INTO settings (key, value, updated_at) VALUES (?1, ?2, ?3)",
            params![key, value, timestamp],
        )?;
    }

    for (kind, name, content) in [
        ("daily", "默认公司日报", DAILY_PROMPT),
        ("company", "默认公司周报", COMPANY_PROMPT),
        ("school", "默认学校实习周报", SCHOOL_PROMPT),
    ] {
        connection.execute(
            "INSERT OR IGNORE INTO prompt_templates (
                kind, name, content, version, active, created_at, updated_at
             ) VALUES (?1, ?2, ?3, 1, 1, ?4, ?4)",
            params![kind, name, content, timestamp],
        )?;
    }

    for (kind, weekdays, time, advance) in [
        ("daily", "[1,2,3,4,5]", "18:00", 20),
        ("company", "[5]", "17:00", 30),
        ("school", "[5]", "17:00", 30),
    ] {
        connection.execute(
            "INSERT OR IGNORE INTO reminder_rules (
                kind, enabled, weekdays, time_of_day, advance_minutes, catch_up, updated_at
             ) VALUES (?1, 1, ?2, ?3, ?4, 1, ?5)",
            params![kind, weekdays, time, advance, timestamp],
        )?;
    }
    Ok(())
}
