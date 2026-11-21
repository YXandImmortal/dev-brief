use crate::error::CommandError;
use crate::models::WorkdayStatus;
use crate::storage::Storage;
use chrono::{Duration, NaiveDate};

pub fn get_status(storage: &Storage, date: &str) -> Result<WorkdayStatus, CommandError> {
    storage.get_workday_status(date)
}

pub fn get_week_statuses(
    storage: &Storage,
    week_start: &str,
) -> Result<Vec<WorkdayStatus>, CommandError> {
    let start = NaiveDate::parse_from_str(week_start, "%Y-%m-%d")
        .map_err(|_| CommandError::invalid_input("周报开始日期格式不正确。"))?;
    (0..7)
        .map(|offset| {
            let date = (start + Duration::days(offset))
                .format("%Y-%m-%d")
                .to_string();
            storage.get_workday_status(&date)
        })
        .collect()
}
