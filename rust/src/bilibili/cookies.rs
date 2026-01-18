use anyhow::{Result, Context};
use std::path::PathBuf;
use std::sync::OnceLock;

static COOKIE_STORAGE_DIR: OnceLock<PathBuf> = OnceLock::new();

/// 设置 Cookie 存储目录 (由 Flutter 端调用)
pub fn set_cookie_storage_dir(path: String) {
    let _ = COOKIE_STORAGE_DIR.set(PathBuf::from(path));
}

/// Cookie 管理器
pub struct CookieManager {
    cookie_dir: PathBuf,
}

impl CookieManager {
    /// 创建新的 Cookie 管理器
    pub fn new() -> Result<Self> {
        let cookie_dir = Self::get_cookie_dir()?;
        Self::ensure_dir_exists(&cookie_dir)?;

        Ok(Self { cookie_dir })
    }

    /// 获取 Cookie 存储目录
    fn get_cookie_dir() -> Result<PathBuf> {
        if let Some(dir) = COOKIE_STORAGE_DIR.get() {
            Ok(dir.clone())
        } else {
            // 如果未设置（例如在测试中），回退到临时目录或本地目录
            // 在 Android 上未设置会导致 panic 或错误，这里我们允许回退以便调试
             Ok(PathBuf::from("."))
        }
    }

    /// 确保目录存在
    fn ensure_dir_exists(dir: &PathBuf) -> Result<()> {
        if !dir.exists() {
            std::fs::create_dir_all(dir)
                .context(format!("创建 Cookie 目录失败: {:?}", dir))?;
        }
        Ok(())
    }

    /// 获取 Cookie 文件路径（公开方法用于日志）
    pub fn get_cookie_file(&self) -> PathBuf {
        self.cookie_dir.join("bilibili_cookies.json")
    }

    /// 保存 Cookie 到文件
    pub fn save_cookies(&self, cookies: &str) -> Result<()> {
        let path = self.get_cookie_file();
        std::fs::write(&path, cookies)
            .context("写入 Cookie 文件失败")?;
        Ok(())
    }

    /// 从文件加载 Cookie
    pub fn load_cookies(&self) -> Result<String> {
        let path = self.get_cookie_file();

        if !path.exists() {
            anyhow::bail!("Cookie 文件不存在: {:?}", path);
        }

        let content = std::fs::read_to_string(&path)
            .context("读取 Cookie 文件失败")?;
        
        if content.is_empty() {
            anyhow::bail!("Cookie 文件为空");
        }

        Ok(content)
    }

    /// 删除 Cookie 文件
    pub fn delete_cookies(&self) -> Result<()> {
        let path = self.get_cookie_file();

        if path.exists() {
            std::fs::remove_file(&path)
                .context("删除 Cookie 文件失败")?;
        }

        Ok(())
    }

    /// 检查 Cookie 文件是否存在
    pub fn has_saved_cookies(&self) -> bool {
        self.get_cookie_file().exists()
    }
}

impl Default for CookieManager {
    fn default() -> Self {
        Self::new().unwrap_or_else(|_| Self {
            cookie_dir: PathBuf::from("cookies"),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_create_cookie_manager() {
        let manager = CookieManager::new();
        assert!(manager.is_ok());
    }

    #[test]
    fn test_load_empty_cookies() {
        let manager = CookieManager::new().unwrap();
        let cookies = manager.load_cookies();
        assert!(cookies.is_ok());
    }

    #[test]
    fn test_has_saved_cookies() {
        let manager = CookieManager::new().unwrap();
        assert!(!manager.has_saved_cookies());
    }
}
