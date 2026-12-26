//! 内置 Chrome 扩展（XDM 下载助手）：扩展源码位于工程根 `extension/xdm-chrome/`，
//! 编译时用 include_bytes! 嵌进 exe；打开「安装浏览器插件」时释放到
//! `%APPDATA%\xdm\extension\xdm-chrome`，用户从 chrome://extensions 加载该目录即可。
use crate::Inner;
use std::path::{Path, PathBuf};

struct ExtFile {
    path: &'static str,
    bytes: &'static [u8],
}

macro_rules! ext_file {
    ($rel:literal) => {
        ExtFile {
            path: $rel,
            bytes: include_bytes!(concat!("../../../extension/xdm-chrome/", $rel)),
        }
    };
}

const FILES: &[ExtFile] = &[
    ext_file!("manifest.json"),
    ext_file!("lib.js"),
    ext_file!("background.js"),
    ext_file!("popup.html"),
    ext_file!("popup.css"),
    ext_file!("popup.js"),
    ext_file!("icons/icon16.png"),
    ext_file!("icons/icon32.png"),
    ext_file!("icons/icon48.png"),
    ext_file!("icons/icon128.png"),
];

fn write_if_changed(dest: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("创建扩展目录失败：{e}"))?;
    }
    let same = std::fs::read(dest).map(|b| b == bytes).unwrap_or(false);
    if !same {
        std::fs::write(dest, bytes).map_err(|e| format!("写入扩展文件失败：{e}"))?;
    }
    Ok(())
}

/// 把内置扩展释放到数据目录（只重写缺失或内容变化的文件），返回扩展目录。
pub fn ensure_dir(inner: &Inner) -> Result<PathBuf, String> {
    let dir = inner.data_dir.join("extension").join("xdm-chrome");
    for f in FILES {
        write_if_changed(&dir.join(f.path), f.bytes)?;
    }
    Ok(dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_files_present() {
        assert!(FILES.len() >= 8);
        let manifest = FILES.iter().find(|f| f.path == "manifest.json").unwrap();
        let text = std::str::from_utf8(manifest.bytes).unwrap();
        assert!(text.contains("\"manifest_version\": 3"));
        assert!(text.contains("background.js"));
        assert!(text.contains("popup.html"));
        // 每个文件都非空
        for f in FILES {
            assert!(!f.bytes.is_empty(), "空文件 {}", f.path);
        }
        // 图标路径都出现在 manifest 里
        for name in ["icons/icon16.png", "icons/icon32.png", "icons/icon48.png", "icons/icon128.png"] {
            assert!(FILES.iter().any(|f| f.path == name), "缺图标 {name}");
            assert!(text.contains(name), "manifest 未引用 {name}");
        }
        // 扩展不引用任何外部域名
        let all: String = FILES
            .iter()
            .filter(|f| f.path.ends_with(".js") || f.path.ends_with(".html"))
            .map(|f| std::str::from_utf8(f.bytes).unwrap())
            .collect::<Vec<_>>()
            .join("\n");
        // 扩展只访问本机 127.0.0.1，不引用任何外部地址，也不含原厂字样
        assert!(all.contains("127.0.0.1"));
        assert_eq!(all.matches("http://").count(), all.matches("http://127.0.0.1:").count());
        assert_eq!(all.matches("https://").count(), 0);
        assert!(!all.to_ascii_lowercase().contains("tdmfast"));
    }
}