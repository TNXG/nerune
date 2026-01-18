use anyhow::{Context, Result};
use serde::Deserialize;
use std::sync::Arc;

use super::client::BiliClient;

/// 收藏夹信息
#[derive(Debug, Clone)]
pub struct FavoriteFolder {
    /// 收藏夹 ID（media_id）
    pub id: u64,
    /// 收藏夹标题
    pub title: String,
    /// 收藏夹封面
    pub cover: String,
    /// 视频数量
    pub media_count: u64,
}

/// 收藏夹中的视频资源
#[derive(Debug, Clone)]
pub struct FavoriteResource {
    /// BV 号
    pub bvid: String,
    /// AV 号
    pub aid: u64,
    /// 标题
    pub title: String,
    /// 简介
    pub intro: String,
    /// UP 主
    pub author: String,
    /// 封面
    pub cover: String,
    /// 时长（秒）
    pub duration: u64,
    /// 添加到收藏夹的时间
    pub fav_time: i64,
}

/// 获取收藏夹列表响应
#[derive(Debug, Deserialize)]
struct FavFolderListResponse {
    code: i32,
    #[serde(default)]
    message: String,
    #[serde(default)]
    data: FavFolderListData,
}

#[derive(Debug, Deserialize, Default)]
struct FavFolderListData {
    /// 创建的收藏夹列表
    #[serde(default)]
    list: Vec<FavFolderItem>,
}

#[derive(Debug, Deserialize)]
struct FavFolderItem {
    /// 收藏夹 ID
    id: u64,
    #[serde(default)]
    title: String,
    #[serde(default)]
    cover: String,
    #[serde(default)]
    media_count: u64,
}

/// 获取收藏夹内容响应
#[derive(Debug, Deserialize)]
struct FavResourceListResponse {
    code: i32,
    data: FavResourceListData,
}

#[derive(Debug, Deserialize)]
struct FavResourceListData {
    #[serde(default)]
    medias: Vec<FavResourceItem>,
    #[serde(default)]
    #[allow(dead_code)]
    has_more: bool,
}

#[derive(Debug, Deserialize)]
struct FavResourceItem {
    #[serde(default)]
    bvid: String,
    #[serde(alias = "id")]
    #[serde(default)]
    aid: u64,
    #[serde(default)]
    title: String,
    #[serde(default)]
    intro: String,
    #[serde(default)]
    upper: FavUpper,
    #[serde(default)]
    cover: String,
    /// 时长（秒）
    #[serde(default)]
    duration: u64,
    /// 收藏时间（时间戳）
    #[serde(default)]
    fav_time: i64,
}

#[derive(Debug, Deserialize, Default)]
struct FavUpper {
    #[serde(default)]
    name: String,
}

/// 创建收藏夹响应
#[derive(Debug, Deserialize)]
struct CreateFolderResponse {
    code: i32,
    data: CreateFolderData,
}

#[derive(Debug, Deserialize)]
struct CreateFolderData {
    id: u64,
}

/// 收藏夹管理器
pub struct FavoriteManager {
    client: Arc<BiliClient>,
}

impl FavoriteManager {
    pub fn new(client: Arc<BiliClient>) -> Self {
        Self { client }
    }

    /// 获取所有创建的收藏夹列表
    pub async fn get_favorite_folders(&self) -> Result<Vec<FavoriteFolder>> {
        // 首先获取当前用户的 mid
        use super::auth::LoginManager;
        let login_manager = LoginManager::new(self.client.clone());
        let mid = login_manager.get_user_mid().await
            .context("获取用户 mid 失败")?;
        
        let url = format!("https://api.bilibili.com/x/v3/fav/folder/created/list-all?up_mid={}", mid);

        println!("📂 正在获取收藏夹列表 (mid={})...", mid);

        let response = self
            .client
            .http
            .get(&url)
            .header("Referer", "https://www.bilibili.com")
            .send()
            .await
            .context("获取收藏夹列表失败")?;

        let status = response.status();
        let body_text = response.text().await.context("读取响应失败")?;

        println!("📂 API 响应状态: {}", status);
        println!(
            "📂 API 响应内容: {}",
            &body_text[..body_text.len().min(500)]
        );

        let resp: FavFolderListResponse =
            serde_json::from_str(&body_text).context("解析收藏夹列表失败")?;

        if resp.code != 0 {
            anyhow::bail!(
                "获取收藏夹列表失败: code={}, message={}",
                resp.code,
                resp.message
            );
        }

        println!(
            "📂 收藏夹列表获取成功，共 {} 个",
            resp.data.list.len()
        );

        let folders: Vec<FavoriteFolder> = resp
            .data
            .list
            .into_iter()
            .map(|f| FavoriteFolder {
                id: f.id,
                title: f.title,
                cover: f.cover,
                media_count: f.media_count,
            })
            .collect();

        Ok(folders)
    }

    /// 查找指定标题的收藏夹
    pub async fn find_favorite_folder(&self, title: &str) -> Result<Option<FavoriteFolder>> {
        let folders = self.get_favorite_folders().await?;
        Ok(folders.into_iter().find(|f| f.title == title))
    }

    /// 获取"歌曲"收藏夹的 ID
    pub async fn get_music_folder_id(&self) -> Result<Option<u64>> {
        let folder = self.find_favorite_folder("歌曲").await?;
        Ok(folder.map(|f| f.id))
    }

    /// 获取收藏夹中的资源列表
    ///
    /// 参数:
    /// - folder_id: 收藏夹 ID（media_id）
    /// - page: 页码（从 1 开始）
    /// - page_size: 每页数量（默认 20）
    pub async fn get_favorite_resources(
        &self,
        folder_id: u64,
        page: u32,
        page_size: u32,
    ) -> Result<Vec<FavoriteResource>> {
        let url = format!(
            "https://api.bilibili.com/x/v3/fav/resource/list?media_id={}&pn={}&ps={}",
            folder_id, page, page_size
        );

        let resp: FavResourceListResponse = self
            .client
            .http
            .get(&url)
            .header("Referer", "https://www.bilibili.com")
            .send()
            .await
            .context("获取收藏夹内容失败")?
            .json()
            .await
            .context("解析收藏夹内容失败")?;

        if resp.code != 0 {
            anyhow::bail!("获取收藏夹内容失败: code={}", resp.code);
        }

        let resources: Vec<FavoriteResource> = resp
            .data
            .medias
            .into_iter()
            .map(|item| FavoriteResource {
                bvid: item.bvid,
                aid: item.aid,
                title: item.title,
                intro: item.intro,
                author: item.upper.name,
                cover: item.cover,
                duration: item.duration,
                fav_time: item.fav_time,
            })
            .collect();

        Ok(resources)
    }

    /// 获取"歌曲"收藏夹中的所有资源
    ///
    /// 自动翻页获取所有资源
    pub async fn get_all_music_resources(&self) -> Result<Vec<FavoriteResource>> {
        let folder_id = self
            .get_music_folder_id()
            .await?
            .ok_or_else(|| anyhow::anyhow!("未找到\"歌曲\"收藏夹"))?;

        let mut all_resources = Vec::new();
        let mut page = 1u32;
        const PAGE_SIZE: u32 = 20;

        loop {
            let resources = self
                .get_favorite_resources(folder_id, page, PAGE_SIZE)
                .await?;

            if resources.is_empty() {
                break;
            }

            let count = resources.len();
            all_resources.extend(resources);

            if count < PAGE_SIZE as usize {
                break;
            }

            page += 1;
        }

        Ok(all_resources)
    }

    /// 创建收藏夹
    ///
    /// 参数:
    /// - title: 收藏夹标题
    /// - intro: 简介（可选）
    /// - privacy: 是否公开（0=公开，1=私密，默认为公开）
    /// - cover: 封面 URL（可选）
    pub async fn create_folder(
        &self,
        title: &str,
        intro: Option<&str>,
        privacy: Option<i32>,
        cover: Option<&str>,
    ) -> Result<u64> {
        let csrf = self
            .client
            .get_csrf_token()
            .context("未找到 bili_jct (CSRF Token)，请先登录")?;

        let mut params = vec![("title", title.to_string()), ("csrf", csrf)];

        if let Some(intro) = intro {
            params.push(("intro", intro.to_string()));
        }

        if let Some(privacy) = privacy {
            params.push(("privacy", privacy.to_string()));
        }

        if let Some(cover) = cover {
            params.push(("cover", cover.to_string()));
        }

        let resp: CreateFolderResponse = self
            .client
            .http
            .post("https://api.bilibili.com/x/v3/fav/folder/add")
            .header("Referer", "https://www.bilibili.com")
            .form(&params)
            .send()
            .await
            .context("创建收藏夹请求失败")?
            .json::<CreateFolderResponse>()
            .await
            .context("解析创建收藏夹响应失败")?;

        if resp.code != 0 {
            anyhow::bail!("创建收藏夹失败: code={}", resp.code);
        }

        Ok(resp.data.id)
    }
}
