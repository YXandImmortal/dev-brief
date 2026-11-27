use crate::error::CommandError;
use crate::models::{DocumentImportItem, DocumentImportResult, DocumentPolicy};
use crate::path_security::is_sensitive_path_with_patterns;
use crate::storage::documents::NewDocumentSnapshot;
use crate::storage::Storage;
use encoding_rs::GB18030;
use roxmltree::Document;
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fs;
use std::io::{Cursor, Read};
use std::path::Path;
use zip::ZipArchive;

const MAX_DOCX_ENTRIES: usize = 128;
const MAX_DOCX_XML_BYTES: u64 = 8 * 1024 * 1024;
const MAX_DOCX_COMPRESSION_RATIO: u64 = 200;
const PARSER_VERSION: &str = "1";

#[derive(Debug)]
struct PreparedDocument {
    path: String,
    file_name: String,
    extension: String,
    bytes: Vec<u8>,
    content_hash: String,
    parser_name: String,
}

pub fn import_documents(
    storage: &Storage,
    paths: Vec<String>,
    text_encoding: Option<String>,
) -> Result<DocumentImportResult, CommandError> {
    let encoding = text_encoding.as_deref().unwrap_or("utf-8");
    if !matches!(encoding, "utf-8" | "gb18030") {
        return Err(CommandError::invalid_input(
            "文本编码仅支持 UTF-8 或 GB18030。",
        ));
    }
    let policy = storage.document_policy()?;
    if paths.len() > policy.max_documents {
        return Err(CommandError::invalid_input(format!(
            "一次最多导入 {} 个文档，请减少选择后重试。",
            policy.max_documents
        )));
    }
    let mut items = Vec::with_capacity(paths.len());
    let mut seen = HashSet::new();
    let mut total_chars = 0usize;
    let mut imported_count = 0usize;
    let mut failed_count = 0usize;

    for path in paths {
        let fallback_name = Path::new(path.trim())
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_else(|| "未命名文档".to_owned());
        let prepared = match prepare_document(&path, &policy) {
            Ok(prepared) => prepared,
            Err(error) => {
                failed_count += 1;
                items.push(DocumentImportItem {
                    path,
                    file_name: fallback_name,
                    document: None,
                    error: Some(error.message),
                });
                continue;
            }
        };
        if !seen.insert(prepared.path.to_lowercase()) {
            failed_count += 1;
            items.push(DocumentImportItem {
                path: prepared.path,
                file_name: prepared.file_name,
                document: None,
                error: Some("同一批次中的重复文档已忽略。".to_owned()),
            });
            continue;
        }
        let item = import_one(storage, prepared, encoding, &policy, &mut total_chars);
        if item.error.is_some() {
            failed_count += 1;
        } else {
            imported_count += 1;
        }
        items.push(item);
    }
    Ok(DocumentImportResult {
        items,
        imported_count,
        failed_count,
    })
}

fn import_one(
    storage: &Storage,
    prepared: PreparedDocument,
    encoding: &str,
    policy: &DocumentPolicy,
    total_chars: &mut usize,
) -> DocumentImportItem {
    let path = prepared.path.clone();
    let file_name = prepared.file_name.clone();
    let result = import_prepared(storage, prepared, encoding, policy, total_chars);
    match result {
        Ok(document) => DocumentImportItem {
            path,
            file_name,
            document: Some(document),
            error: None,
        },
        Err((document, error)) => DocumentImportItem {
            path,
            file_name,
            document,
            error: Some(error),
        },
    }
}

fn import_prepared(
    storage: &Storage,
    prepared: PreparedDocument,
    encoding: &str,
    policy: &DocumentPolicy,
    total_chars: &mut usize,
) -> Result<crate::models::DocumentItem, (Option<crate::models::DocumentItem>, String)> {
    let document_id = storage
        .upsert_document(&prepared.path, &prepared.file_name, &prepared.extension)
        .map_err(|error| (None, error.message))?;
    let parsed = parse_document(&prepared, encoding).and_then(|text| {
        let char_count = text.chars().count();
        if char_count > policy.max_document_chars {
            return Err(CommandError::invalid_input(format!(
                "文档提取后有 {} 个字符，超过单文档上限 {}。",
                char_count, policy.max_document_chars
            )));
        }
        if total_chars.saturating_add(char_count) > policy.max_total_chars {
            return Err(CommandError::invalid_input(format!(
                "本批文档合计字符数将超过上限 {}，请减少选择或调整限制。",
                policy.max_total_chars
            )));
        }
        Ok(text)
    });
    match parsed {
        Ok(text) => {
            let char_count = text.chars().count();
            let document = storage
                .record_document_snapshot(
                    document_id,
                    NewDocumentSnapshot {
                        content_hash: prepared.content_hash,
                        extracted_text: text,
                        size_bytes: prepared.bytes.len() as u64,
                        parser_name: prepared.parser_name,
                        parser_version: PARSER_VERSION.to_owned(),
                    },
                )
                .map_err(|error| (None, error.message))?;
            *total_chars = total_chars.saturating_add(char_count);
            Ok(document)
        }
        Err(error) => {
            let message = error.message;
            let document = storage
                .record_document_parse_failure(
                    document_id,
                    &prepared.content_hash,
                    prepared.bytes.len() as u64,
                    &prepared.parser_name,
                    &message,
                )
                .map_err(|storage_error| (None, storage_error.message))?;
            Err((Some(document), message))
        }
    }
}

fn prepare_document(path: &str, policy: &DocumentPolicy) -> Result<PreparedDocument, CommandError> {
    let trimmed = path.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_control) {
        return Err(CommandError::invalid_input("文档路径为空或包含控制字符。"));
    }
    let path = Path::new(trimmed);
    if !path.is_absolute() {
        return Err(CommandError::invalid_input("文档必须使用绝对路径。"));
    }
    reject_symlink_components(path)?;
    let canonical = dunce::canonicalize(path)
        .map_err(|_| CommandError::invalid_input("文档不存在或当前不可访问。"))?;
    let metadata = fs::metadata(&canonical)
        .map_err(|_| CommandError::invalid_input("无法读取文档文件信息。"))?;
    if !metadata.is_file() {
        return Err(CommandError::invalid_input("所选路径不是文件。"));
    }
    let original_text = path.to_string_lossy().to_string();
    let canonical_text = canonical.to_string_lossy().to_string();
    if is_sensitive_path_with_patterns(&original_text, &policy.sensitive_patterns)
        || is_sensitive_path_with_patterns(&canonical_text, &policy.sensitive_patterns)
    {
        return Err(CommandError::service(
            "sensitive_content",
            "文档路径命中敏感文件规则，未读取或发送其内容。",
        ));
    }
    let file_name = canonical
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .filter(|name| !name.is_empty())
        .ok_or_else(|| CommandError::invalid_input("无法识别文档文件名。"))?;
    let extension = canonical
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_lowercase)
        .filter(|extension| matches!(extension.as_str(), "docx" | "md" | "txt"))
        .ok_or_else(|| {
            CommandError::invalid_input("仅支持 .docx、.md、.txt 文档，不支持当前格式。")
        })?;
    if metadata.len() > policy.max_file_bytes() as u64 {
        return Err(CommandError::invalid_input(format!(
            "文档大小超过单文件上限 {} KiB。",
            policy.max_file_kib
        )));
    }
    let file = fs::File::open(&canonical)
        .map_err(|_| CommandError::invalid_input("无法打开文档，请检查文件权限。"))?;
    let mut bytes = Vec::with_capacity(metadata.len() as usize);
    file.take(policy.max_file_bytes() as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| CommandError::invalid_input("读取文档失败，请确认文件仍可用。"))?;
    if bytes.len() > policy.max_file_bytes() {
        return Err(CommandError::invalid_input(format!(
            "文档大小超过单文件上限 {} KiB。",
            policy.max_file_kib
        )));
    }
    let content_hash = format!("{:x}", Sha256::digest(&bytes));
    let parser_name = match extension.as_str() {
        "docx" => "docx-xml",
        "md" => "markdown-text",
        _ => "plain-text",
    }
    .to_owned();
    Ok(PreparedDocument {
        path: canonical_text,
        file_name,
        extension,
        bytes,
        content_hash,
        parser_name,
    })
}

#[cfg(windows)]
fn is_link_like(metadata: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
    metadata.file_type().is_symlink()
        || metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

#[cfg(not(windows))]
fn is_link_like(metadata: &fs::Metadata) -> bool {
    metadata.file_type().is_symlink()
}

fn reject_symlink_components(path: &Path) -> Result<(), CommandError> {
    for ancestor in path.ancestors() {
        let metadata = fs::symlink_metadata(ancestor)
            .map_err(|_| CommandError::invalid_input("无法验证文档路径，请检查文件是否存在。"))?;
        if is_link_like(&metadata) {
            return Err(CommandError::invalid_input(
                "为避免不受控文件读取，不支持通过符号链接或重解析点选择文档。",
            ));
        }
    }
    Ok(())
}

fn parse_document(prepared: &PreparedDocument, encoding: &str) -> Result<String, CommandError> {
    let text = match prepared.extension.as_str() {
        "docx" => parse_docx(&prepared.bytes)?,
        "md" | "txt" if encoding == "gb18030" => {
            let (text, _, had_errors) = GB18030.decode(&prepared.bytes);
            if had_errors {
                return Err(CommandError::invalid_input(
                    "文档包含无法按 GB18030 解码的内容，请检查编码选择。",
                ));
            }
            text.into_owned()
        }
        "md" | "txt" => std::str::from_utf8(&prepared.bytes)
            .map(str::to_owned)
            .map_err(|_| {
                CommandError::invalid_input(
                    "文档不是有效的 UTF-8 文本，可显式选择 GB18030 后重试。",
                )
            })?,
        _ => {
            return Err(CommandError::invalid_input("不支持的文档解析类型。"));
        }
    };
    let text = text
        .strip_prefix('\u{feff}')
        .unwrap_or(&text)
        .trim()
        .to_owned();
    if text.is_empty() {
        return Err(CommandError::invalid_input("文档没有可提取的文字内容。"));
    }
    Ok(text)
}

fn parse_docx(bytes: &[u8]) -> Result<String, CommandError> {
    let mut archive = ZipArchive::new(Cursor::new(bytes))
        .map_err(|_| CommandError::invalid_input("DOCX 不是有效的 ZIP 文档。"))?;
    if archive.len() > MAX_DOCX_ENTRIES {
        return Err(CommandError::invalid_input(format!(
            "DOCX 压缩包条目超过安全上限 {}。",
            MAX_DOCX_ENTRIES
        )));
    }
    for index in 0..archive.len() {
        let entry = archive
            .by_index(index)
            .map_err(|_| CommandError::invalid_input("无法读取 DOCX 压缩包条目。"))?;
        if entry.enclosed_name().is_none() {
            return Err(CommandError::invalid_input("DOCX 包含不安全的条目路径。"));
        }
    }
    let entry = archive
        .by_name("word/document.xml")
        .map_err(|_| CommandError::invalid_input("DOCX 缺少 word/document.xml 主文档。"))?;
    if entry.size() > MAX_DOCX_XML_BYTES {
        return Err(CommandError::invalid_input(
            "DOCX 主文档 XML 超过安全大小限制。",
        ));
    }
    if entry.size() > 0
        && (entry.compressed_size() == 0
            || entry.size()
                > entry
                    .compressed_size()
                    .saturating_mul(MAX_DOCX_COMPRESSION_RATIO))
    {
        return Err(CommandError::invalid_input(
            "DOCX 主文档压缩比异常，已拒绝解析。",
        ));
    }
    let mut xml_bytes = Vec::with_capacity(entry.size() as usize);
    entry
        .take(MAX_DOCX_XML_BYTES + 1)
        .read_to_end(&mut xml_bytes)
        .map_err(|_| CommandError::invalid_input("DOCX 主文档解压失败或内容损坏。"))?;
    if xml_bytes.len() as u64 > MAX_DOCX_XML_BYTES {
        return Err(CommandError::invalid_input(
            "DOCX 主文档 XML 超过安全大小限制。",
        ));
    }
    let xml = std::str::from_utf8(&xml_bytes)
        .map_err(|_| CommandError::invalid_input("DOCX 主文档不是有效的 UTF-8 XML。"))?;
    if xml.contains("<!DOCTYPE") || xml.contains("<!ENTITY") {
        return Err(CommandError::invalid_input(
            "DOCX 主文档包含禁止的 DOCTYPE 或实体声明。",
        ));
    }
    let document = Document::parse(xml)
        .map_err(|_| CommandError::invalid_input("DOCX 主文档 XML 格式不正确。"))?;
    let mut paragraphs = Vec::new();
    for paragraph in document
        .descendants()
        .filter(|node| node.is_element() && node.tag_name().name() == "p")
    {
        let mut text = String::new();
        for node in paragraph.descendants() {
            if !node.is_element() {
                continue;
            }
            match node.tag_name().name() {
                "t" => {
                    if let Some(value) = node.text() {
                        text.push_str(value);
                    }
                }
                "tab" => text.push('\t'),
                "br" | "cr" => text.push('\n'),
                _ => {}
            }
        }
        if !text.trim().is_empty() {
            paragraphs.push(text);
        }
    }
    Ok(paragraphs.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;
    use std::io::Write;
    use zip::write::SimpleFileOptions;
    use zip::{CompressionMethod, ZipWriter};

    fn storage() -> Storage {
        Storage::from_connection(Connection::open_in_memory().unwrap()).unwrap()
    }

    fn docx(entries: &[(&str, &str)], method: CompressionMethod) -> Vec<u8> {
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        let options = SimpleFileOptions::default().compression_method(method);
        for (name, content) in entries {
            writer.start_file(*name, options).unwrap();
            writer.write_all(content.as_bytes()).unwrap();
        }
        writer.finish().unwrap().into_inner()
    }

    fn prepared(path: &Path) -> PreparedDocument {
        prepare_document(
            path.to_str().unwrap(),
            &DocumentPolicy {
                max_file_kib: 10_240,
                ..DocumentPolicy::default()
            },
        )
        .unwrap()
    }

    #[test]
    fn imports_utf8_and_reuses_unchanged_snapshot() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("设计说明.md");
        fs::write(&path, "# 走访设计\n\n补充人员意向登记。").unwrap();
        let storage = storage();
        let result =
            import_documents(&storage, vec![path.to_string_lossy().to_string()], None).unwrap();
        assert_eq!(result.imported_count, 1);
        let first = result.items[0].document.as_ref().unwrap();
        let text = first
            .snapshot
            .as_ref()
            .unwrap()
            .extracted_text
            .as_deref()
            .unwrap();
        assert!(text.contains("人员意向登记"));
        let snapshot_id = first.snapshot.as_ref().unwrap().id;
        let second =
            import_documents(&storage, vec![path.to_string_lossy().to_string()], None).unwrap();
        assert_eq!(
            second.items[0]
                .document
                .as_ref()
                .unwrap()
                .snapshot
                .as_ref()
                .unwrap()
                .id,
            snapshot_id
        );
    }

    #[test]
    fn supports_explicit_gb18030_and_rejects_invalid_utf8() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("测试记录.txt");
        let (encoded, _, _) = GB18030.encode("测试记录：待复核");
        fs::write(&path, encoded.as_ref()).unwrap();
        let storage = storage();
        let invalid =
            import_documents(&storage, vec![path.to_string_lossy().to_string()], None).unwrap();
        assert_eq!(invalid.failed_count, 1);
        assert!(invalid.items[0]
            .document
            .as_ref()
            .unwrap()
            .snapshot
            .is_none());
        let decoded = import_documents(
            &storage,
            vec![path.to_string_lossy().to_string()],
            Some("gb18030".to_owned()),
        )
        .unwrap();
        assert_eq!(decoded.imported_count, 1);
        assert!(decoded.items[0]
            .document
            .as_ref()
            .unwrap()
            .snapshot
            .as_ref()
            .unwrap()
            .extracted_text
            .as_ref()
            .unwrap()
            .contains("待复核"));
    }

    #[test]
    fn extracts_docx_paragraphs_and_table_cells() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
            <w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>
            <w:p><w:r><w:t>接口设计</w:t></w:r></w:p>
            <w:tbl><w:tr><w:tc><w:p><w:r><w:t>人员接口</w:t></w:r></w:p></w:tc>
            <w:tc><w:p><w:r><w:t>待联调</w:t></w:r></w:p></w:tc></w:tr></w:tbl>
            </w:body></w:document>"#;
        let bytes = docx(&[("word/document.xml", xml)], CompressionMethod::Deflated);
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("接口文档.docx");
        fs::write(&path, bytes).unwrap();
        let storage = storage();
        let result =
            import_documents(&storage, vec![path.to_string_lossy().to_string()], None).unwrap();
        assert_eq!(result.failed_count, 0, "{:?}", result.items[0].error);
        let text = result.items[0]
            .document
            .as_ref()
            .unwrap()
            .snapshot
            .as_ref()
            .unwrap()
            .extracted_text
            .as_ref()
            .unwrap();
        assert_eq!(text, "接口设计\n人员接口\n待联调");
    }

    #[test]
    fn rejects_doctype_and_archive_path_traversal() {
        let xml = r#"<!DOCTYPE foo [<!ENTITY xxe SYSTEM "file:///C:/secret.txt">]>
            <w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>
            <w:p><w:r><w:t>&xxe;</w:t></w:r></w:p></w:body></w:document>"#;
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("unsafe.docx");
        fs::write(
            &path,
            docx(&[("word/document.xml", xml)], CompressionMethod::Deflated),
        )
        .unwrap();
        let storage = storage();
        let result =
            import_documents(&storage, vec![path.to_string_lossy().to_string()], None).unwrap();
        assert!(result.items[0].error.as_ref().unwrap().contains("DOCTYPE"));

        let traversal = docx(
            &[("../outside", "bad"), ("word/document.xml", "<w:document xmlns:w='urn:w'><w:body><w:p><w:r><w:t>文本</w:t></w:r></w:p></w:body></w:document>")],
            CompressionMethod::Deflated,
        );
        fs::write(&path, traversal).unwrap();
        let result =
            import_documents(&storage, vec![path.to_string_lossy().to_string()], None).unwrap();
        assert!(result.items[0].error.is_some());
    }

    #[test]
    fn rejects_sensitive_relative_and_oversized_documents() {
        let directory = tempfile::tempdir().unwrap();
        let sensitive = directory.path().join("client-secret.txt");
        fs::write(&sensitive, "虚构内容").unwrap();
        let storage = storage();
        let result = import_documents(
            &storage,
            vec![sensitive.to_string_lossy().to_string()],
            None,
        )
        .unwrap();
        assert_eq!(
            result.items[0].error.as_deref(),
            Some("文档路径命中敏感文件规则，未读取或发送其内容。")
        );
        let relative = import_documents(&storage, vec!["relative.md".to_owned()], None).unwrap();
        assert!(relative.items[0]
            .error
            .as_ref()
            .unwrap()
            .contains("绝对路径"));

        let path = directory.path().join("long.txt");
        fs::write(&path, "字".repeat(101)).unwrap();
        storage
            .save_document_policy(DocumentPolicy {
                max_document_chars: 100,
                ..DocumentPolicy::default()
            })
            .unwrap();
        let result =
            import_documents(&storage, vec![path.to_string_lossy().to_string()], None).unwrap();
        assert!(result.items[0]
            .error
            .as_ref()
            .unwrap()
            .contains("超过单文档上限"));
    }

    #[test]
    fn rejects_empty_invalid_zip_duplicate_and_total_overflow() {
        let directory = tempfile::tempdir().unwrap();
        let storage = storage();
        let empty = directory.path().join("empty.txt");
        fs::write(&empty, " \n").unwrap();
        let result =
            import_documents(&storage, vec![empty.to_string_lossy().to_string()], None).unwrap();
        assert!(result.items[0]
            .error
            .as_ref()
            .unwrap()
            .contains("没有可提取"));

        let invalid = directory.path().join("invalid.docx");
        fs::write(&invalid, b"not a zip").unwrap();
        let result =
            import_documents(&storage, vec![invalid.to_string_lossy().to_string()], None).unwrap();
        assert!(result.items[0].error.as_ref().unwrap().contains("ZIP"));

        let first = directory.path().join("first.txt");
        let second = directory.path().join("second.txt");
        fs::write(&first, "甲".repeat(60)).unwrap();
        fs::write(&second, "乙".repeat(60)).unwrap();
        storage
            .save_document_policy(DocumentPolicy {
                max_document_chars: 100,
                max_total_chars: 100,
                ..DocumentPolicy::default()
            })
            .unwrap();
        let result = import_documents(
            &storage,
            vec![
                first.to_string_lossy().to_string(),
                first.to_string_lossy().to_string(),
                second.to_string_lossy().to_string(),
            ],
            None,
        )
        .unwrap();
        assert_eq!(result.imported_count, 1);
        assert_eq!(result.failed_count, 2);
        assert!(result.items[1].error.as_ref().unwrap().contains("重复"));
        assert!(result.items[2].error.as_ref().unwrap().contains("合计"));
    }

    #[test]
    fn rejects_excess_entries_and_oversized_xml() {
        let mut entries = Vec::new();
        for index in 0..=MAX_DOCX_ENTRIES {
            entries.push((format!("item-{index}.txt"), "x".to_owned()));
        }
        entries.push((
            "word/document.xml".to_owned(),
            "<w:document xmlns:w='urn:w'><w:body /></w:document>".to_owned(),
        ));
        let references = entries
            .iter()
            .map(|(name, content)| (name.as_str(), content.as_str()))
            .collect::<Vec<_>>();
        let error = parse_docx(&docx(&references, CompressionMethod::Stored)).unwrap_err();
        assert!(error.message.contains("条目超过"));

        let xml = format!(
            "<w:document xmlns:w='urn:w'><w:body><w:p><w:r><w:t>{}</w:t></w:r></w:p></w:body></w:document>",
            "0".repeat(MAX_DOCX_XML_BYTES as usize + 1)
        );
        let bytes = docx(&[("word/document.xml", &xml)], CompressionMethod::Stored);
        let error = parse_docx(&bytes).unwrap_err();
        assert!(error.message.contains("超过安全大小"));
    }

    #[test]
    fn rejects_abnormal_compression_ratio() {
        let xml = format!(
            "<w:document xmlns:w='urn:w'><w:body><w:p><w:r><w:t>{}</w:t></w:r></w:p></w:body></w:document>",
            "0".repeat(1024 * 1024)
        );
        let bytes = docx(&[("word/document.xml", &xml)], CompressionMethod::Deflated);
        let error = parse_docx(&bytes).unwrap_err();
        assert!(error.message.contains("压缩比"));
    }

    #[cfg(unix)]
    #[test]
    fn rejects_symbolic_links() {
        use std::os::unix::fs::symlink;
        let directory = tempfile::tempdir().unwrap();
        let target = directory.path().join("target.md");
        let link = directory.path().join("link.md");
        fs::write(&target, "内容").unwrap();
        symlink(&target, &link).unwrap();
        let error =
            prepare_document(link.to_str().unwrap(), &DocumentPolicy::default()).unwrap_err();
        assert!(error.message.contains("符号链接"));
    }

    #[test]
    fn prepared_helper_accepts_large_test_files() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("note.txt");
        fs::write(&path, "测试").unwrap();
        assert_eq!(prepared(&path).file_name, "note.txt");
    }
}
