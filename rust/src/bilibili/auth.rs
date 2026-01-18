use anyhow::{anyhow, Result};
use serde::Deserialize;
use std::sync::Arc;

use crate::bilibili::client::BiliClient;

/// 二维码登录数据
#[derive(Debug, Clone)]
pub struct QrCodeData {
    pub url: String,
    pub qrcode_key: String,
}

/// 登录状态
#[derive(Debug, Clone, PartialEq)]
pub enum LoginStatus {
    Waiting,       // 等待扫码
    Scanned,       // 已扫码，等待确认
    Confirmed(String),     // 已确认，登录成功，携带 refresh_token
    Expired,       // 二维码已过期
    Error(String), // 错误
}

/// Bilibili 二维码登录响应
#[derive(Debug, Deserialize)]
struct QrGenerateResponse {
    code: i32,
    data: QrGenerateData,
}

#[derive(Debug, Deserialize)]
struct QrGenerateData {
    url: String,
    qrcode_key: String,
}

/// 二维码轮询响应
#[derive(Debug, Deserialize)]
struct QrPollResponse {
    #[allow(dead_code)]
    code: i32,
    data: QrPollData,
}

#[derive(Debug, Deserialize)]
struct QrPollData {
    code: i32,
    message: String,
    refresh_token: Option<String>,
}

/// 登录管理器
pub struct LoginManager {
    client: Arc<BiliClient>,
}

impl LoginManager {
    pub fn new(client: Arc<BiliClient>) -> Self {
        Self { client }
    }

    /// 生成登录二维码
    pub async fn generate_qrcode(&self) -> Result<QrCodeData> {
        let resp = self
            .client
            .http
            .get("https://passport.bilibili.com/x/passport-login/web/qrcode/generate")
            .send()
            .await?
            .error_for_status()?;

        let body: QrGenerateResponse = resp.json().await?;

        if body.code != 0 {
            return Err(anyhow!("二维码获取失败: code {}", body.code));
        }

        Ok(QrCodeData {
            url: body.data.url,
            qrcode_key: body.data.qrcode_key,
        })
    }

    /// 轮询二维码登录状态
    pub async fn poll_qrcode_status(&self, qrcode_key: &str) -> Result<LoginStatus> {
        let url = format!(
            "https://passport.bilibili.com/x/passport-login/web/qrcode/poll?qrcode_key={}",
            qrcode_key
        );

        let resp = self.client.http.get(&url).send().await?;

        let status: QrPollResponse = resp.json().await?;

        match status.data.code {
            0 => Ok(LoginStatus::Confirmed(status.data.refresh_token.unwrap_or_default())),
            86101 => Ok(LoginStatus::Waiting),
            86090 => Ok(LoginStatus::Scanned),
            86038 => Ok(LoginStatus::Expired),
            code => Err(anyhow!("登录失败: code {} ({})", code, status.data.message)),
        }
    }

    /// 检查是否已登录
    pub async fn is_logged_in(&self) -> bool {
        // 通过获取导航信息来判断登录状态
        match self.check_login_status().await {
            Ok(true) => true,
            _ => false,
        }
    }

    /// 获取当前登录用户的 mid
    pub async fn get_user_mid(&self) -> Result<u64> {
        let resp = self
            .client
            .http
            .get("https://api.bilibili.com/x/web-interface/nav")
            .send()
            .await?;

        let json: serde_json::Value = resp.json().await?;

        if let Some(code) = json.get("code").and_then(|c| c.as_i64()) {
            if code == 0 {
                if let Some(mid) = json.get("data").and_then(|d| d.get("mid")).and_then(|m| m.as_u64()) {
                    return Ok(mid);
                }
            } else {
                anyhow::bail!("获取用户信息失败: code={}", code);
            }
        }
        
        anyhow::bail!("无法从响应中获取 mid")
    }

    /// 检查登录状态
    async fn check_login_status(&self) -> Result<bool> {
        let resp = match self
            .client
            .http
            .get("https://api.bilibili.com/x/web-interface/nav")
            .send()
            .await
        {
            Ok(r) => r,
            Err(e) => {
                println!("❌ 检查登录状态请求失败: {}", e);
                return Ok(false);
            }
        };

        let json: serde_json::Value = match resp.json().await {
            Ok(j) => j,
            Err(e) => {
                println!("❌ 解析登录状态响应失败: {}", e);
                return Ok(false);
            }
        };

        println!("🔍 登录状态检查响应: {}", json);

        if let Some(code) = json.get("code").and_then(|c| c.as_i64()) {
            let is_logged_in = code == 0;
            if is_logged_in {
                if let Some(data) = json.get("data") {
                    if let Some(uname) = data.get("uname").and_then(|u| u.as_str()) {
                        println!("✅ 已登录，用户: {}", uname);
                    }
                }
            } else {
                println!("⚠️ 未登录，code: {}", code);
            }
            Ok(is_logged_in)
        } else {
            println!("❌ 响应格式错误");
            Ok(false)
        }
    }

    /// 退出登录
    pub async fn logout(&self) -> Result<()> {
        // 获取 CSRF Token
        let csrf = self.client.get_cookie_value(
            "bili_jct",
            &url::Url::parse("https://www.bilibili.com")?
        ).ok_or_else(|| anyhow!("未找到 CSRF Token (bili_jct)"))?;

        // 调用退出登录接口
        let params = [("biliCSRF", csrf.as_str())];
        
        let resp = self.client.http
            .post("https://passport.bilibili.com/login/exit/v2")
            .form(&params)
            .send()
            .await?;

        let json: serde_json::Value = resp.json().await?;

        if let Some(code) = json.get("code").and_then(|c| c.as_i64()) {
            if code == 0 {
                println!("✅ 退出登录成功");
                Ok(())
            } else {
                let message = json.get("message")
                    .and_then(|m| m.as_str())
                    .unwrap_or("未知错误");
                Err(anyhow!("退出登录失败: code {} ({})", code, message))
            }
        } else {
            Err(anyhow!("退出登录失败: 响应格式错误"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_generate_qrcode() {
        let client = Arc::new(BiliClient::new().unwrap());
        let login_manager = LoginManager::new(client);

        let qr_data = login_manager.generate_qrcode().await.unwrap();
        println!("QR URL: {}", qr_data.url);
        println!("QR Key: {}", qr_data.qrcode_key);

        assert!(!qr_data.url.is_empty());
        assert!(!qr_data.qrcode_key.is_empty());
    }

    #[test]
    fn test_login_status_creation() {
        // 测试登录状态枚举
        let status_waiting = LoginStatus::Waiting;
        let status_scanned = LoginStatus::Scanned;
        let status_confirmed = LoginStatus::Confirmed("test_token".to_string());
        let status_expired = LoginStatus::Expired;
        let status_error = LoginStatus::Error("测试错误".to_string());

        assert_eq!(status_waiting, LoginStatus::Waiting);
        assert_eq!(status_scanned, LoginStatus::Scanned);
        assert_eq!(status_confirmed, LoginStatus::Confirmed("test_token".to_string()));
        assert_eq!(status_expired, LoginStatus::Expired);
        
        match status_error {
            LoginStatus::Error(msg) => assert_eq!(msg, "测试错误"),
            _ => panic!("错误状态应该包含错误消息"),
        }
    }

    #[test]
    fn test_qrcode_data_creation() {
        // 测试二维码数据结构
        let qr_data = QrCodeData {
            url: "https://example.com/qr".to_string(),
            qrcode_key: "test_key_12345".to_string(),
        };

        assert_eq!(qr_data.url, "https://example.com/qr");
        assert_eq!(qr_data.qrcode_key, "test_key_12345");
    }

    #[test]
    fn test_login_status_clone() {
        // 测试登录状态是否能正确克隆
        let status = LoginStatus::Waiting;
        let cloned = status.clone();
        assert_eq!(status, cloned);
    }

    #[test]
    fn test_qrcode_data_clone() {
        // 测试二维码数据是否能正确克隆
        let qr_data = QrCodeData {
            url: "https://test.com".to_string(),
            qrcode_key: "key123".to_string(),
        };
        
        let cloned = qr_data.clone();
        assert_eq!(qr_data.url, cloned.url);
        assert_eq!(qr_data.qrcode_key, cloned.qrcode_key);
    }
}
