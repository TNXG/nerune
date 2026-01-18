use anyhow::{Context, Result};
use regex::Regex;
use serde::Deserialize;
use std::sync::Arc;

use super::{client::BiliClient, wbi};

/// 视频搜索结果
#[derive(Debug, Clone)]
pub struct VideoSearchResult {
    /// 标题
    pub title: String,
    /// 视频简介
    pub description: String,
    /// 视频 ID（BV 号）
    pub bvid: String,
    /// AV 号
    pub aid: u64,
    /// UP 主
    pub author: String,
    /// 封面 URL
    pub cover: String,
    /// 时长（秒）
    pub duration: u64,
    /// 播放数
    pub view: u64,
    /// 投稿时间
    pub pubdate: i64,
}

/// 视频信息（直接获取）
#[derive(Debug, Clone)]
pub struct VideoInfo {
    /// 标题
    pub title: String,
    /// 视频简介
    pub description: String,
    /// 视频 ID（BV 号）
    pub bvid: String,
    /// AV 号
    pub aid: u64,
    /// UP 主
    pub author: String,
    /// UP 主 ID
    pub mid: u64,
    /// 封面 URL
    pub cover: String,
    /// 时长（秒）
    pub duration: u64,
    /// 播放数
    pub view: u64,
    /// 点赞数
    pub like: u64,
    /// 投稿时间
    pub pubdate: i64,
    /// 分P列表
    pub pages: Vec<VideoPage>,
}

/// 视频分P信息
#[derive(Debug, Clone)]
pub struct VideoPage {
    /// 分P序号（从 1 开始）
    pub page: u64,
    /// 分P CID
    pub cid: u64,
    /// 分P标题
    pub part: String,
    /// 时长（秒）
    pub duration: u64,
}

/// 搜索响应
#[derive(Debug, Deserialize)]
struct SearchResponse {
    code: i32,
    data: SearchData,
}

#[derive(Debug, Deserialize)]
struct SearchData {
    result: Option<SearchResult>,
}

#[derive(Debug, Deserialize)]
struct SearchResult {
    #[serde(default)]
    video: Option<Vec<SearchVideoItem>>,
}

#[derive(Debug, Deserialize)]
struct SearchVideoItem {
    #[serde(default)]
    title: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    bvid: String,
    #[serde(alias = "aid")]
    id: Option<u64>,
    #[serde(default)]
    author: String,
    #[serde(default)]
    cover: String,
    #[serde(default)]
    duration: String,
    #[serde(default)]
    play: u64,
    #[serde(default)]
    pubdate: i64,
}

/// 视频信息响应
#[derive(Debug, Deserialize)]
struct VideoInfoResponse {
    code: i32,
    data: VideoInfoData,
}

#[derive(Debug, Deserialize)]
struct VideoInfoData {
    #[serde(alias = "aid")]
    avid: u64,
    #[serde(default)]
    bvid: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    desc: String,
    #[serde(default)]
    owner: VideoOwner,
    #[serde(default)]
    pic: String,
    #[serde(default)]
    duration: String,
    #[serde(default)]
    stat: VideoStat,
    #[serde(default)]
    pubdate: i64,
    #[serde(default)]
    pages: Vec<VideoPageData>,
}

#[derive(Debug, Deserialize, Default)]
struct VideoOwner {
    #[serde(default)]
    mid: u64,
    #[serde(default)]
    name: String,
}

#[derive(Debug, Deserialize, Default)]
struct VideoStat {
    #[serde(default)]
    view: u64,
    #[serde(default)]
    like: u64,
}

#[derive(Debug, Deserialize)]
struct VideoPageData {
    #[serde(default)]
    page: u64,
    #[serde(default)]
    cid: u64,
    #[serde(default)]
    part: String,
    #[serde(default)]
    duration: u64,
}

/// 搜索器
pub struct Searcher {
    client: Arc<BiliClient>,
}

impl Searcher {
    pub fn new(client: Arc<BiliClient>) -> Self {
        Self { client }
    }

    /// 搜索视频
    ///
    /// 参数:
    /// - keyword: 搜索关键词（支持普通关键词、BV 号、AV 号）
    /// - page: 页码（从 1 开始）
    pub async fn search(&self, keyword: &str, page: u32) -> Result<Vec<VideoSearchResult>> {
        let keyword = keyword.trim();

        // 检查是否是 BV/AV 号，如果是则直接获取视频信息
        let upper = keyword.to_uppercase();
        if upper.starts_with("BV") || upper.starts_with("AV") {
            return self
                .search_by_id(keyword)
                .await
                .map(|info| vec![Self::info_to_search_result(info)]);
        }

        // 普通关键词搜索
        let params = vec![
            ("keyword", keyword.to_string()),
            ("search_type", "video".to_string()),
            ("page", page.to_string()),
        ];

        let query = wbi::sign_wbi(&self.client.http, &params).await?;
        let url = format!(
            "https://api.bilibili.com/x/web-interface/wbi/search/type?{}",
            query
        );

        let resp: SearchResponse = self
            .client
            .http
            .get(&url)
            .header("Referer", "https://www.bilibili.com")
            .send()
            .await
            .context("搜索请求失败")?
            .json()
            .await
            .context("解析搜索响应失败")?;

        if resp.code != 0 {
            anyhow::bail!("搜索失败: code={}", resp.code);
        }

        let items = resp
            .data
            .result
            .and_then(|r| r.video)
            .unwrap_or_default();

        let em_re = Regex::new(r"</?em[^>]*>").unwrap();
        let results: Result<Vec<VideoSearchResult>> = items
            .into_iter()
            .map(|item| {
                Ok(VideoSearchResult {
                    title: html_unescape(&em_re.replace_all(&item.title, "")),
                    description: html_unescape(&item.description),
                    bvid: item.bvid,
                    aid: item.id.unwrap_or(0),
                    author: item.author,
                    cover: item.cover,
                    duration: parse_duration(&item.duration)?,
                    view: item.play,
                    pubdate: item.pubdate,
                })
            })
            .collect();

        results
    }

    /// 通过 BV/AV 号直接获取视频信息
    pub async fn search_by_id(&self, id: &str) -> Result<VideoInfo> {
        let id = id.trim().to_uppercase();
        let url = if id.starts_with("BV") {
            format!(
                "https://api.bilibili.com/x/web-interface/view?bvid={}",
                id
            )
        } else if id.starts_with("AV") {
            let aid = id[2..].parse::<u64>()?;
            format!(
                "https://api.bilibili.com/x/web-interface/view?aid={}",
                aid
            )
        } else if let Ok(aid) = id.parse::<u64>() {
            format!(
                "https://api.bilibili.com/x/web-interface/view?aid={}",
                aid
            )
        } else {
            anyhow::bail!("无效的视频 ID: {}", id);
        };

        let resp: VideoInfoResponse = self
            .client
            .http
            .get(&url)
            .header("Referer", "https://www.bilibili.com")
            .send()
            .await
            .context("获取视频信息失败")?
            .json()
            .await
            .context("解析视频信息失败")?;

        if resp.code != 0 {
            anyhow::bail!("获取视频信息失败: code={}", resp.code);
        }

        let data = resp.data;

        Ok(VideoInfo {
            title: data.title,
            description: data.desc,
            bvid: data.bvid,
            aid: data.avid,
            author: data.owner.name,
            mid: data.owner.mid,
            cover: data.pic,
            duration: parse_duration(&data.duration)?,
            view: data.stat.view,
            like: data.stat.like,
            pubdate: data.pubdate,
            pages: data
                .pages
                .into_iter()
                .map(|p| VideoPage {
                    page: p.page,
                    cid: p.cid,
                    part: p.part,
                    duration: p.duration,
                })
                .collect(),
        })
    }

    fn info_to_search_result(info: VideoInfo) -> VideoSearchResult {
        VideoSearchResult {
            title: info.title,
            description: info.description,
            bvid: info.bvid,
            aid: info.aid,
            author: info.author,
            cover: info.cover,
            duration: info.duration,
            view: info.view,
            pubdate: info.pubdate,
        }
    }
}

/// HTML 实体反转义
fn html_unescape(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
}

/// 解析时长字符串（如 "12:34" 或 "1:23:45"）为秒数
fn parse_duration(s: &str) -> Result<u64> {
    let parts: Vec<&str> = s.split(':').collect();
    let seconds = match parts.len() {
        1 => parts[0].parse::<u64>().unwrap_or(0),
        2 => {
            let min = parts[0].parse::<u64>().unwrap_or(0);
            let sec = parts[1].parse::<u64>().unwrap_or(0);
            min * 60 + sec
        }
        3 => {
            let hour = parts[0].parse::<u64>().unwrap_or(0);
            let min = parts[1].parse::<u64>().unwrap_or(0);
            let sec = parts[2].parse::<u64>().unwrap_or(0);
            hour * 3600 + min * 60 + sec
        }
        _ => 0,
    };
    Ok(seconds)
}
