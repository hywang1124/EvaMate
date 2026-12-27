use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// 只有显式预览能选验收库。参数不完整时终止启动，不能误用正式库。
pub fn data_dir(root: &Path, args: &[OsString]) -> Result<PathBuf, &'static str> {
    let preview = args.iter().any(|a| a == "--preview");
    let mut profiles = args.iter().enumerate().filter(|(_, a)| *a == "--profile");
    let profile = profiles.next();
    if !preview {
        return if profile.is_none() && !args.iter().any(|a| a == "--orbit" || a == "--secondary") {
            Ok(root.to_owned())
        } else {
            Err("隔离选项需要与 --preview 一起使用。")
        };
    }
    let base = root.join("preview");
    let Some((index, _)) = profile else {
        return Ok(base);
    };
    let name = args
        .get(index + 1)
        .and_then(|s| s.to_str())
        .unwrap_or_default();
    if profiles.next().is_some()
        || !(1..=32).contains(&name.len())
        || !name.as_bytes()[0].is_ascii_alphanumeric()
        || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
    {
        return Err("预览名称应为 1 到 32 位字母或数字，可用连字符分隔。");
    }
    Ok(base.join(format!("profile-{name}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn separate_preview_paths_and_reject_missing_or_unsafe_options() {
        let root = Path::new("data");
        let dir = |args: &[&str]| {
            let values: Vec<_> = args.iter().map(OsString::from).collect();
            data_dir(root, &values)
        };
        assert_eq!(dir(&[]).unwrap(), root);
        assert_eq!(dir(&["--preview"]).unwrap(), root.join("preview"));
        assert_eq!(
            dir(&["--preview", "--profile", "run-1", "--orbit"]).unwrap(),
            root.join("preview/profile-run-1")
        );
        for bad in ["", ".", "..", "../real", "a/b", "a:b", "--orbit", "旧库"] {
            assert!(dir(&["--preview", "--profile", bad]).is_err());
        }
        assert!(dir(&["--profile", "test"]).is_err());
        assert!(dir(&["--orbit"]).is_err());
        assert!(dir(&["--preview", "--profile"]).is_err());
        assert!(dir(&["--preview", "--profile", "one", "--profile", "two"]).is_err());
    }
}
