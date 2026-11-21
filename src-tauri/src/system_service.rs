use crate::error::CommandError;
use crate::models::OperationResult;
use std::fs;
use std::path::Path;

pub fn export_text(
    content: &str,
    path: &str,
    format: &str,
) -> Result<OperationResult, CommandError> {
    if content.trim().is_empty() {
        return Err(CommandError::invalid_input("没有可导出的报告内容。"));
    }
    if !matches!(format, "txt" | "md") {
        return Err(CommandError::invalid_input("仅支持 TXT 或 Markdown 导出。"));
    }
    let path = Path::new(path.trim());
    if !path.is_absolute() || path.as_os_str().is_empty() {
        return Err(CommandError::invalid_input("请选择有效的导出文件路径。"));
    }
    let extension_matches = path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| extension.eq_ignore_ascii_case(format))
        .unwrap_or(false);
    if !extension_matches {
        return Err(CommandError::invalid_input(
            "文件扩展名必须与所选导出格式一致。",
        ));
    }
    if !path.parent().map(Path::is_dir).unwrap_or(false) {
        return Err(CommandError::invalid_input("导出目录不存在或不可访问。"));
    }
    fs::write(path, content.as_bytes()).map_err(|_| {
        CommandError::service(
            "export_failed",
            "导出失败，请检查文件是否被占用以及目录写入权限。",
        )
    })?;
    Ok(OperationResult {
        success: true,
        message: "报告已按 UTF-8 导出。".to_owned(),
        path: Some(path.to_string_lossy().to_string()),
    })
}
