use crate::error::CommandError;
use keyring::{Entry, Error};

const SERVICE_NAME: &str = "DevBrief";
const ACCOUNT_NAME: &str = "DeepSeek API Key";

fn entry() -> Result<Entry, CommandError> {
    Entry::new(SERVICE_NAME, ACCOUNT_NAME).map_err(|_| {
        CommandError::service(
            "credential_unavailable",
            "无法访问 Windows 凭据管理器，请检查系统凭据服务。",
        )
    })
}

pub fn has_api_key() -> Result<bool, CommandError> {
    match entry()?.get_password() {
        Ok(_) => Ok(true),
        Err(Error::NoEntry) => Ok(false),
        Err(_) => Err(CommandError::service(
            "credential_unavailable",
            "无法读取 DeepSeek API Key 的系统凭据。",
        )),
    }
}

pub fn api_key() -> Result<String, CommandError> {
    match entry()?.get_password() {
        Ok(value) => Ok(value),
        Err(Error::NoEntry) => Err(CommandError::invalid_input(
            "尚未配置 DeepSeek API Key，请先在模型设置中保存。",
        )),
        Err(_) => Err(CommandError::service(
            "credential_unavailable",
            "无法读取 DeepSeek API Key 的系统凭据。",
        )),
    }
}

pub fn set_api_key(value: &str) -> Result<(), CommandError> {
    let value = value.trim();
    if value.is_empty() || value.len() > 512 {
        return Err(CommandError::invalid_input(
            "API Key 不能为空或超过 512 个字符。",
        ));
    }
    entry()?.set_password(value).map_err(|_| {
        CommandError::service(
            "credential_unavailable",
            "API Key 保存失败，请检查 Windows 凭据管理器是否可用。",
        )
    })
}

pub fn delete_api_key() -> Result<(), CommandError> {
    match entry()?.delete_credential() {
        Ok(()) | Err(Error::NoEntry) => Ok(()),
        Err(_) => Err(CommandError::service(
            "credential_unavailable",
            "API Key 删除失败，请检查 Windows 凭据管理器。",
        )),
    }
}
