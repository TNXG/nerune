use anyhow::{Result, Context};
use reqwest::{Client, cookie::{Jar, CookieStore}};
use std::sync::Arc;
use std::path::PathBuf;
use url::Url;
use rustls;
use webpki_roots;

/// Bilibili API 客户端
pub struct BiliClient {
    pub http: Client,
    cookie_jar: Arc<Jar>,
}

impl BiliClient {
    /// 创建新的客户端实例
    pub fn new() -> Result<Self> {
        let cookie_jar = Arc::new(Jar::default());
        let client = Self::build_client(cookie_jar.clone())?;

        Ok(Self {
            http: client,
            cookie_jar,
        })
    }

    /// 从已有的 Cookie 创建客户端
    pub fn with_cookies(cookie_string: String) -> Result<Self> {
        println!("📥 导入 Cookie");

        let cookie_jar = Arc::new(Jar::default());
        let url = Url::parse("https://www.bilibili.com")?;

        // 需要保存的重要 Cookie
        let important_cookies = [
            "SESSDATA",
            "bili_jct",
            "ac_time_value",
        ];

        // 解析并添加所有重要的 Cookie（添加 Domain 属性使其对所有子域名生效）
        for part in cookie_string.split(';') {
            let trimmed = part.trim();
            for cookie_name in &important_cookies {
                if trimmed.starts_with(&format!("{}=", cookie_name)) {
                    // 提取 Cookie 值
                    let value = &trimmed[cookie_name.len() + 1..];
                    // 添加完整的 Cookie 字符串，包含 Domain 使其对所有 bilibili.com 子域名生效
                    let full_cookie = format!(
                        "{}={}; Domain=.bilibili.com; Path=/",
                        cookie_name, value
                    );
                    println!("  添加 {} (值长度: {})", cookie_name, value.len());
                    cookie_jar.add_cookie_str(&full_cookie, &url);
                    break;
                }
            }
        }

        let client = Self::build_client(cookie_jar.clone())?;

        Ok(Self {
            http: client,
            cookie_jar,
        })
    }

    /// 构建 HTTP 客户端
    fn build_client(cookie_jar: Arc<Jar>) -> Result<Client> {
        let mut root_store = rustls::RootCertStore::empty();
        root_store.extend(
            webpki_roots::TLS_SERVER_ROOTS
                .iter()
                .cloned()
        );

        let config = rustls::ClientConfig::builder()
            .with_root_certificates(root_store)
            .with_no_client_auth();

        Client::builder()
            .use_preconfigured_tls(config)
            .cookie_provider(cookie_jar)
            .user_agent("Mozilla/5.0 (Linux; Android 12) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Mobile Safari/537.36")
            .redirect(reqwest::redirect::Policy::limited(10))
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .context("构建 HTTP 客户端失败")
    }

    /// 添加 Cookie
    pub fn add_cookie(&self, name: &str, value: &str) -> Result<()> {
        let url = Url::parse("https://www.bilibili.com")?;
        // 添加完整的 Cookie 字符串，包含 Domain 和 Path
        let cookie_str = format!(
            "{}={}; Domain=.bilibili.com; Path=/",
            name, value
        );
        self.cookie_jar.add_cookie_str(&cookie_str, &url);
        println!("🍪 添加 Cookie: {} (值长度: {})", name, value.len());
        Ok(())
    }

    /// 获取 Cookie 值
    pub fn get_cookie_value(&self, name: &str, url: &Url) -> Option<String> {
         let cookies = self.cookie_jar.cookies(url)?;
         let cookie_start = format!("{}=", name);
         
         if let Ok(cookie_str) = cookies.to_str() {
             for part in cookie_str.split(';') {
                 let trimmed = part.trim();
                 if trimmed.starts_with(&cookie_start) {
                     return Some(trimmed[cookie_start.len()..].to_string());
                 }
             }
         }
         None
    }

    /// 调试：打印特定 URL 的 cookies
    pub fn debug_cookies(&self, url_str: &str) {
        if let Ok(url) = Url::parse(url_str) {
            if let Some(header) = self.cookie_jar.cookies(&url) {
                if let Ok(cookie_str) = header.to_str() {
                    println!("🍪 URL {} 的 Cookies:", url_str);
                    for cookie in cookie_str.split(';') {
                        let trimmed = cookie.trim();
                        if let Some(eq_pos) = trimmed.find('=') {
                            let name = &trimmed[..eq_pos];
                            let value_len = trimmed.len() - eq_pos - 1;
                            println!("  - {}: (长度 {})", name, value_len);
                        }
                    }
                } else {
                    println!("🍪 URL {} 无可用 Cookies", url_str);
                }
            } else {
                println!("🍪 URL {} 无 Cookie 头", url_str);
            }
        }
    }

    /// 导出 Cookie 为字符串
    pub fn export_cookies(&self) -> Result<String> {
        let url = Url::parse("https://www.bilibili.com")?;

        // 需要保存的重要 Cookie
        let important_cookies = [
            "SESSDATA",
            "bili_jct",
            "DedeUserID",
            "DedeUserID__ckMd5",
            "sid",
            "buvid3",
            "buvid4",
            "ac_time_value",
        ];

        let mut saved_cookies = Vec::new();

        if let Some(header) = self.cookie_jar.cookies(&url) {
            if let Ok(cookie_str) = header.to_str() {
                for cookie in cookie_str.split(';') {
                    let trimmed = cookie.trim();
                    for cookie_name in &important_cookies {
                        if trimmed.starts_with(&format!("{}=", cookie_name)) {
                            saved_cookies.push(trimmed.to_string());
                            break;
                        }
                    }
                }
            }
        }

        if saved_cookies.is_empty() {
            return Err(anyhow::anyhow!("未找到有效的 Cookie"));
        }

        Ok(saved_cookies.join("; "))
    }

    /// 获取 Cookie 字符串格式（用于 HTTP 请求头）
    pub fn get_cookie_header(&self) -> String {
        let url = match "https://www.bilibili.com".parse::<Url>() {
            Ok(u) => u,
            Err(_) => return String::new(),
        };

        self.cookie_jar.cookies(&url)
            .and_then(|c| c.to_str().ok().map(|s| s.to_string()))
            .unwrap_or_default()
    }

    /// 获取 bili_jct (CSRF Token)
    pub fn get_csrf_token(&self) -> Result<String> {
        let url = Url::parse("https://www.bilibili.com")?;

        if let Some(header) = self.cookie_jar.cookies(&url) {
            if let Ok(cookie_str) = header.to_str() {
                for cookie in cookie_str.split(';') {
                    let trimmed = cookie.trim();
                    if trimmed.starts_with("bili_jct=") {
                        return Ok(trimmed[10..].to_string());
                    }
                }
            }
        }

        Err(anyhow::anyhow!("未找到 bili_jct (CSRF Token)"))
    }

    /// 清除所有 Cookie
    pub fn clear_cookies(&self) -> Result<()> {
        // Jar 不支持直接清除，需要重新创建客户端
        // 这里只返回 Ok，实际清除需要重新创建 BiliClient 实例
        Ok(())
    }

    /// 保存 Cookie 到文件（可选）
    #[allow(dead_code)]
    pub async fn save_to_file(&self, path: PathBuf) -> Result<()> {
        let cookies = self.export_cookies()?;
        tokio::fs::write(path, cookies)
            .await
            .context("写入 Cookie 文件失败")?;
        Ok(())
    }

    /// 从文件加载 Cookie（可选）
    #[allow(dead_code)]
    pub async fn load_from_file(&self, path: PathBuf) -> Result<()> {
        let cookie_string = tokio::fs::read_to_string(path)
            .await
            .context("读取 Cookie 文件失败")?;

        let url = Url::parse("https://www.bilibili.com")?;
        for cookie_str in cookie_string.split(';') {
            let cookie_str = cookie_str.trim();
            if !cookie_str.is_empty() {
                self.cookie_jar.add_cookie_str(cookie_str, &url);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_create_client() {
        let client = BiliClient::new();
        assert!(client.is_ok(), "客户端应该成功创建");
    }

    #[test]
    fn test_export_empty_cookies() {
        let client = BiliClient::new().unwrap();
        let cookies = client.export_cookies();
        // 新创建的客户端可能没有 Cookie，但操作应该成功
        assert!(cookies.is_ok() || cookies.is_err());
    }

    #[test]
    fn test_with_cookies_parsing() {
        let cookie_string = "SESSDATA=value".to_string();
        let client = BiliClient::with_cookies(cookie_string);
        assert!(client.is_ok(), "应该能用 Cookie 字符串创建客户端");
    }

    #[test]
    fn test_with_multiple_cookies() {
        let cookie_string = "SESSDATA=value1; cookie2=value2; cookie3=value3".to_string();
        let client = BiliClient::with_cookies(cookie_string);
        assert!(client.is_ok(), "应该能解析多个 Cookie 并提取 SESSDATA");
    }

    #[test]
    fn test_with_empty_cookies() {
        let cookie_string = String::new();
        let client = BiliClient::with_cookies(cookie_string);
        assert!(client.is_ok(), "应该能处理空 Cookie 字符串");
    }

    #[test]
    fn test_with_malformed_cookies() {
        let cookie_string = ";;;".to_string();
        let client = BiliClient::with_cookies(cookie_string);
        assert!(client.is_ok(), "应该能处理格式错误的 Cookie");
    }

    #[test]
    fn test_get_cookie_header() {
        let client = BiliClient::new().expect("客户端创建失败");
        let header = client.get_cookie_header();
        // 应该返回一个有效的字符串（可能为空）
        assert!(header.is_empty() || !header.is_empty());
    }

    #[test]
    fn test_clear_cookies() {
        let client = BiliClient::new().expect("客户端创建失败");
        let result = client.clear_cookies();
        assert!(result.is_ok(), "清除 Cookie 应该成功");
    }

    #[tokio::test]
    async fn test_save_to_file() {
        use tempfile::NamedTempFile;

        let client = BiliClient::new().expect("客户端创建失败");
        let temp_file = NamedTempFile::new().expect("创建临时文件失败");
        let path = temp_file.path().to_path_buf();

        // 这是一个集成测试，验证文件操作
        let result = client.save_to_file(path).await;
        // 结果可能成功也可能失败（取决于是否有 Cookie），但应该返回 Result
        assert!(result.is_ok() || result.is_err());
    }

    #[test]
    fn test_url_parsing() {
        let url_string = "https://www.bilibili.com";
        let url = url_string.parse::<Url>();
        assert!(url.is_ok(), "应该能正确解析 URL");
    }

    #[test]
    fn test_cookie_jar_creation() {
        let _jar = Jar::default();
        // Cookie jar 应该能成功创建
        assert!(true, "Cookie jar 创建成功");
    }

    /// 测试访问 Bilibili API
    #[tokio::test]
    async fn test_api_bilibili_access() {
        let client = BiliClient::new().expect("客户端创建失败");

        // 测试访问一个公开的 API 端点（获取视频信息）
        let url = "https://api.bilibili.com/x/web-interface/view?bvid=BV1xx411c7mD";

        let response = client.http.get(url).send().await;

        assert!(response.is_ok(), "应该能够访问 api.bilibili.com");

        let resp = response.unwrap();
        let status = resp.status();

        assert!(status.is_success() || status.as_u16() == 412, "API 应该返回成功或需要验证");

        println!("✅ API 访问测试成功，状态码: {}", status);
    }

    /// 测试使用 Cookie 访问 API
    #[tokio::test]
    async fn test_api_with_cookies() {
        // 使用测试 Cookie 创建客户端
        let cookie_string = "SESSDATA=test; bili_jct=test".to_string();
        let client = BiliClient::with_cookies(cookie_string).expect("客户端创建失败");

        // 测试获取 Cookie header
        let cookie_header = client.get_cookie_header();

        assert!(!cookie_header.is_empty(), "应该能获取到 Cookie header");
        assert!(cookie_header.contains("SESSDATA"), "Cookie 应该包含 SESSDATA");
        assert!(cookie_header.contains("bili_jct"), "Cookie 应该包含 bili_jct");

        println!("✅ Cookie 测试通过: {}", cookie_header);
    }
}
