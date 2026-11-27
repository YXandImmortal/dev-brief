pub(crate) fn is_sensitive_path(path: &str) -> bool {
    is_sensitive_path_with_patterns(path, &[])
}

pub(crate) fn is_sensitive_path_with_patterns(path: &str, extra_patterns: &[String]) -> bool {
    let normalized = path.replace('\\', "/").to_lowercase();
    let filename = normalized.rsplit('/').next().unwrap_or(&normalized);
    if filename.starts_with(".env")
        || filename.contains("secret")
        || filename.contains("credential")
        || filename.contains("password")
        || filename.contains("token")
        || filename.contains("private_key")
        || filename.contains("id_rsa")
        || filename.contains("id_ed25519")
        || filename.ends_with(".pem")
        || filename.ends_with(".key")
        || filename.ends_with(".p12")
        || filename.ends_with(".pfx")
        || filename.ends_with(".crt")
        || filename.ends_with(".jks")
        || filename.ends_with(".keystore")
        || filename.ends_with(".kdbx")
    {
        return true;
    }
    if normalized.split('/').any(|part| {
        matches!(
            part,
            "node_modules"
                | "dist"
                | "target"
                | "build"
                | "coverage"
                | "vendor"
                | ".next"
                | "out"
                | ".git"
        )
    }) {
        return true;
    }
    if matches!(
        filename,
        "package-lock.json"
            | "pnpm-lock.yaml"
            | "cargo.lock"
            | "yarn.lock"
            | "composer.lock"
            | "pipfile.lock"
            | "gemfile.lock"
            | "poetry.lock"
    ) {
        return true;
    }
    extra_patterns.iter().any(|pattern| {
        let pattern = pattern.trim().replace('\\', "/").to_lowercase();
        !pattern.is_empty() && normalized.contains(&pattern)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_default_and_custom_sensitive_paths() {
        assert!(is_sensitive_path("C:/work/.env.local"));
        assert!(is_sensitive_path("C:/work/node_modules/readme.md"));
        assert!(is_sensitive_path("C:/work/client-credentials.txt"));
        assert!(!is_sensitive_path("C:/work/接口说明.md"));
        assert!(is_sensitive_path_with_patterns(
            "C:/work/内部评审/设计.md",
            &["内部评审".to_owned()]
        ));
    }
}
