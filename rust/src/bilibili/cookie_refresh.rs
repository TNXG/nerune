use anyhow::{anyhow, Result, Context};
use std::sync::Arc;
use crate::bilibili::client::BiliClient;
use rsa::{RsaPublicKey, Oaep};
use rsa::pkcs8::DecodePublicKey;
use sha2::Sha256;
use rsa::rand_core::OsRng;
use serde::Deserialize;

const PUBLIC_KEY_PEM: &str = "-----BEGIN PUBLIC KEY-----
MIGfMA0GCSqGSIb3DQEBAQUAA4GNADCBiQKBgQDLgd2OAkcGVtoE3ThUREbio0Eg
Uc/prcajMKXvkCKFCWhJYJcLkcM2DKKcSeFpD/j6Boy538YXnR6VhcuUJOhH2x71
nzPjfdTcqMz7djHum0qSZA0AyCBDABUqCrfNgCiJ00Ra7GmRj+YCK1NJEuewlb40
JNrRuoEUXpabUzGB8QIDAQAB
-----END PUBLIC KEY-----";

#[derive(Debug, Deserialize)]
struct CookieInfoResponse {
    code: i32,
    #[serde(default)]
    message: String,
    data: Option<CookieInfoData>,
}

#[derive(Debug, Deserialize)]
struct CookieInfoData {
    refresh: bool,
    timestamp: u64,
}

#[derive(Debug, Deserialize)]
struct RefreshResponse {
    code: i32,
    #[serde(default)]
    message: String,
    data: Option<RefreshData>,
}

#[derive(Debug, Deserialize)]
struct RefreshData {
    refresh_token: String,
}

#[derive(Debug, Deserialize)]
struct ConfirmResponse {
    code: i32,
    #[serde(default)]
    message: String,
}

pub struct CookieRefresher {
    client: Arc<BiliClient>,
}

impl CookieRefresher {
    pub fn new(client: Arc<BiliClient>) -> Self {
        Self { client }
    }

    /// 检查并刷新 Cookie
    /// 返回 true 表示进行了刷新，false 表示不需要刷新
    pub async fn check_and_refresh(&self) -> Result<bool> {
        println!("🔍 检查 Cookie 是否需要刷新...");
        
        // 1. 检查是否需要刷新
        let (needed, timestamp) = self.check_refresh_needed().await?;
        if !needed {
            println!("✅ Cookie 不需要刷新");
            return Ok(false);
        }

        println!("⚠️ Cookie 需要刷新，开始刷新流程...");

        // 2. 获取旧的 refresh_token（保存备用）
        let old_refresh_token = self.get_current_refresh_token()
            .ok_or_else(|| anyhow!("未找到 refresh_token (ac_time_value)"))?;

        println!("🔑 当前 refresh_token: {}", old_refresh_token);

        // 3. 生成 CorrespondPath
        let correspond_path = self.generate_correspond_path(timestamp)?;
        // println!("🔑 CorrespondPath: {}", correspond_path);

        // 4. 获取 refresh_csrf
        let refresh_csrf = self.get_refresh_csrf(&correspond_path).await?;
        println!("🔑 refresh_csrf: {}", refresh_csrf);

        // 5. 获取旧的 CSRF Token（用于刷新请求）
        let old_csrf = self.get_csrf_token()
            .ok_or_else(|| anyhow!("未找到 CSRF Token (bili_jct)"))?;

        // 6. 刷新 Cookie（这会更新 Cookie，包括 bili_jct）
        let new_refresh_token = self.refresh_cookie(&old_csrf, &refresh_csrf, &old_refresh_token).await?;
        println!("✅ Cookie 刷新成功，新 refresh_token: {}", new_refresh_token);

        // 7. 更新 client 中的 refresh_token
        self.client.add_cookie("ac_time_value", &new_refresh_token)?;
        
        // 8. 获取新的 CSRF Token（从刷新后的 Cookie 中）
        let new_csrf = self.get_csrf_token()
            .ok_or_else(|| anyhow!("刷新后未找到新的 CSRF Token (bili_jct)"))?;
        
        // 9. 确认更新（使用新的 csrf + 旧的 refresh_token）
        self.confirm_refresh(&new_csrf, &old_refresh_token).await?;
        println!("✅ 确认更新成功");

        Ok(true)
    }

    async fn check_refresh_needed(&self) -> Result<(bool, u64)> {
        let resp = self.client.http
            .get("https://passport.bilibili.com/x/passport-login/web/cookie/info")
            .send()
            .await
            .context("请求 cookie info 失败")?;

        let body: CookieInfoResponse = resp.json().await.context("解析 cookie info 失败")?;

        if body.code != 0 {
            // -101 表示未登录，Cookie 已失效
            if body.code == -101 {
                return Err(anyhow!("Cookie 已失效，需要重新登录 (code: -101)"));
            }
            return Err(anyhow!("检查刷新状态失败: {} ({})", body.code, body.message));
        }

        if let Some(data) = body.data {
            Ok((data.refresh, data.timestamp))
        } else {
             Err(anyhow!("检查刷新状态失败: 无数据"))
        }
    }

    fn generate_correspond_path(&self, timestamp: u64) -> Result<String> {
        let public_key = RsaPublicKey::from_public_key_pem(PUBLIC_KEY_PEM)
            .context("解析公钥失败")?;
        
        let mut rng = OsRng;
        let padding = Oaep::new::<Sha256>();
        
        let message = format!("refresh_{}", timestamp);
        let encrypted_data = public_key.encrypt(&mut rng, padding, message.as_bytes())
            .context("加密失败")?;

        Ok(hex::encode(encrypted_data))
    }

    async fn get_refresh_csrf(&self, correspond_path: &str) -> Result<String> {
        let url = format!("https://www.bilibili.com/correspond/1/{}", correspond_path);
        
        let resp = self.client.http
            .get(&url)
            .send()
            .await
            .context("请求 refresh_csrf 失败")?;
            
        let text = resp.text().await.context("读取 refresh_csrf 响应失败")?;
        
        // 解析 HTML 提取 <div id="1-name">...</div> 中的内容
        // 这里简单使用正则提取
        use regex::Regex;
        let re = Regex::new(r#"<div id="1-name">([^<]+)</div>"#).unwrap();
        
        if let Some(caps) = re.captures(&text) {
            Ok(caps[1].to_string())
        } else {
             Err(anyhow!("提取 refresh_csrf 失败，HTML 结构可能已变更"))
        }
    }

    async fn refresh_cookie(&self, csrf: &str, refresh_csrf: &str, refresh_token: &str) -> Result<String> {
        let params = [
            ("csrf", csrf),
            ("refresh_csrf", refresh_csrf),
            ("source", "main_web"),
            ("refresh_token", refresh_token),
        ];

        let resp = self.client.http
            .post("https://passport.bilibili.com/x/passport-login/web/cookie/refresh")
            .form(&params)
            .send()
            .await
            .context("请求刷新 Cookie 失败")?;

        let body: RefreshResponse = resp.json().await.context("解析刷新响应失败")?;

        if body.code != 0 {
             return Err(anyhow!("刷新 Cookie 失败: {} ({})", body.code, body.message));
        }

        if let Some(data) = body.data {
            Ok(data.refresh_token)
        } else {
             Err(anyhow!("刷新 Cookie 失败: 无数据"))
        }
    }

    async fn confirm_refresh(&self, csrf: &str, old_refresh_token: &str) -> Result<()> {
        let params = [
            ("csrf", csrf),
            ("refresh_token", old_refresh_token),
        ];

        let resp = self.client.http
            .post("https://passport.bilibili.com/x/passport-login/web/confirm/refresh")
            .form(&params)
            .send()
            .await
            .context("确认更新失败")?;

        let body: ConfirmResponse = resp.json().await.context("解析确认响应失败")?;

        if body.code != 0 {
             return Err(anyhow!("确认更新失败: {} ({})", body.code, body.message));
        }

        Ok(())
    }

    fn get_current_refresh_token(&self) -> Option<String> {
        self.get_cookie_value("ac_time_value")
    }

    fn get_csrf_token(&self) -> Option<String> {
        self.get_cookie_value("bili_jct")
    }

    fn get_cookie_value(&self, name: &str) -> Option<String> {
        let url = url::Url::parse("https://www.bilibili.com").ok()?;
        // BiliClient 的 cookie_jar 是 Arc<Jar>，但它是 private 的。
        // 我们需要一种方法来获取 cookie。
        // 目前 BiliClient 没有公开获取 cookie 的方法。
        // 我们可以通过 export_cookies 导出并解析，或者给 BiliClient 添加 get_cookie 方法。
        // 修改 BiliClient 增加 get_cookie 更合理。
        // 这里暂时假设 BiliClient 增加了 get_cookie 方法。
        self.client.get_cookie_value(name, &url)
    }
}
