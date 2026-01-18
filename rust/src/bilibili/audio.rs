use anyhow::{Context, Result};
use serde::Deserialize;
use std::sync::Arc;

use super::{client::BiliClient, wbi};

/// 视频分P信息
#[derive(Debug, Clone)]
pub struct VideoPageInfo {
    /// 分P的 cid
    pub cid: u64,
    /// 分P编号（从1开始）
    pub page: u32,
    /// 分P标题
    pub part: String,
    /// 分P时长（秒）
    pub duration: u64,
}

/// 音频流信息
#[derive(Debug, Clone)]
pub struct AudioStream {
    /// 音频 ID
    pub id: i32,
    /// 基础 URL
    pub base_url: String,
    /// 备用 URL 列表
    pub backup_urls: Vec<String>,
    /// 带宽
    pub bandwidth: u64,
    /// 编码格式
    pub codecs: String,
}

/// 视频 ID（支持 BV 和 AV）
#[derive(Debug, Clone)]
pub enum VideoId {
    Bv(String),
    Av(u64),
}

impl VideoId {
    /// 从字符串解析视频 ID
    pub fn parse(s: &str) -> Result<Self> {
        let s = s.trim();
        println!("🎵 解析视频 ID: '{}'", s);
        
        // 检查是否是 BV 号（保持原始大小写）
        if s.starts_with("BV") || s.starts_with("bv") {
            // BV 号需要保持原始大小写
            let bvid = if s.starts_with("bv") {
                format!("BV{}", &s[2..])
            } else {
                s.to_string()
            };
            println!("🎵 识别为 BV 号: {}", bvid);
            Ok(VideoId::Bv(bvid))
        } else if let Ok(av) = s.parse::<u64>() {
            println!("🎵 识别为纯数字 AV 号: {}", av);
            Ok(VideoId::Av(av))
        } else if s.to_uppercase().starts_with("AV") {
            let num_str = &s[2..];
            let num = num_str.parse::<u64>()
                .with_context(|| format!("无效的 AV 号数字部分: {}", num_str))?;
            println!("🎵 识别为 AV 号: {}", num);
            Ok(VideoId::Av(num))
        } else {
            anyhow::bail!("无效的视频 ID 格式: '{}' (应为 BVxxx 或 AVxxx 或纯数字)", s)
        }
    }

    /// 获取查询参数
    fn to_query_param(&self) -> (&'static str, String) {
        match self {
            VideoId::Bv(bvid) => {
                println!("🎵 使用 bvid 参数: {}", bvid);
                ("bvid", bvid.clone())
            },
            VideoId::Av(av) => {
                println!("🎵 使用 avid 参数: {}", av);
                ("avid", av.to_string())
            },
        }
    }
}

/// 视频分P信息响应
#[derive(Debug, Deserialize)]
struct PageListResponse {
    code: i32,
    #[serde(default)]
    message: String,
    #[serde(default)]
    data: Vec<VideoPage>,
}

#[derive(Debug, Deserialize, Default)]
struct VideoPage {
    #[serde(default)]
    cid: u64,
    #[serde(default)]
    page: u32,
    #[serde(default)]
    part: String,
    #[serde(default)]
    duration: u64,
}

/// 播放 URL 响应
#[derive(Debug, Deserialize)]
struct PlayurlResp {
    #[allow(dead_code)]
    code: i32,
    data: PlayurlData,
}

#[derive(Debug, Deserialize)]
struct PlayurlData {
    dash: Option<PlayurlDash>,
    #[serde(default)]
    durl: Vec<DurlItem>,
}

/// FLV 格式的 URL 项
#[derive(Debug, Deserialize)]
struct DurlItem {
    url: String,
    #[serde(default)]
    backup_url: Vec<String>,
    #[serde(default)]
    size: u64,
}

#[derive(Debug, Deserialize)]
struct PlayurlDash {
    #[serde(default)]
    audio: Vec<PlayAudio>,
    #[serde(default)]
    dolby: Option<Dolby>,
    #[serde(default)]
    flac: Option<Flac>,
}

// PlayAudio 的中间结构，同时支持 camelCase 和 snake_case
#[derive(Debug, Deserialize)]
struct PlayAudioWire {
    id: i32,
    #[serde(rename = "baseUrl")]
    base_url_camel: Option<String>,
    base_url: Option<String>,
    #[serde(rename = "backupUrl")]
    backup_url_camel: Option<Vec<String>>,
    backup_url: Option<Vec<String>>,
    #[serde(default)]
    bandwidth: Option<u64>,
    #[serde(default)]
    codecs: Option<String>,
}

#[derive(Debug, Clone)]
struct PlayAudio {
    id: i32,
    base_url: String,
    backup_url: Option<Vec<String>>,
    bandwidth: Option<u64>,
    codecs: Option<String>,
}

impl<'de> serde::Deserialize<'de> for PlayAudio {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        use serde::de::Error as DeError;
        let w = PlayAudioWire::deserialize(deserializer)?;
        let base_url = w
            .base_url
            .or(w.base_url_camel)
            .ok_or_else(|| DeError::custom("missing baseUrl/base_url"))?;
        let backup_url = w.backup_url.or(w.backup_url_camel);
        Ok(PlayAudio {
            id: w.id,
            base_url,
            backup_url,
            bandwidth: w.bandwidth,
            codecs: w.codecs,
        })
    }
}

#[derive(Debug, Deserialize)]
struct Dolby {
    #[serde(default)]
    audio: Option<Vec<PlayAudio>>,
}

#[derive(Debug, Deserialize)]
struct Flac {
    audio: PlayAudio,
}

/// 音频解析器
pub struct AudioFetcher {
    client: Arc<BiliClient>,
}

impl AudioFetcher {
    pub fn new(client: Arc<BiliClient>) -> Self {
        Self { client }
    }

    /// 获取视频的所有分P信息
    pub async fn fetch_video_pages(&self, video_id: &VideoId) -> Result<Vec<VideoPageInfo>> {
        let (key, value) = video_id.to_query_param();
        let url = format!(
            "https://api.bilibili.com/x/player/pagelist?{}={}",
            key, value
        );

        println!("========================================");
        println!("🎵 正在获取视频分P列表");
        println!("🎵 完整 URL: {}", url);
        println!("🎵 参数名: {}", key);
        println!("🎵 参数值: {}", value);
        println!("========================================");

        let response = self
            .client
            .http
            .get(&url)
            .header("Referer", "https://www.bilibili.com")
            .header("Origin", "https://www.bilibili.com")
            .header("User-Agent", "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36")
            .send()
            .await
            .context("获取视频分P列表失败")?;

        let status = response.status();
        let body_text = response.text().await.context("读取响应失败")?;

        println!("🎵 分P列表 API 响应状态: {}", status);

        let resp: PageListResponse = serde_json::from_str(&body_text)
            .with_context(|| format!("解析分P列表失败，响应内容: {}", &body_text[..body_text.len().min(300)]))?;

        if resp.code != 0 {
            println!("❌ 分P列表 API 错误响应: {}", &body_text[..body_text.len().min(500)]);
            anyhow::bail!(
                "获取视频分P列表失败: code={}, message={}",
                resp.code,
                resp.message
            );
        }

        if resp.data.is_empty() {
            anyhow::bail!("视频没有分P数据");
        }

        let pages: Vec<VideoPageInfo> = resp.data.into_iter()
            .map(|p| VideoPageInfo {
                cid: p.cid,
                page: p.page,
                part: p.part,
                duration: p.duration,
            })
            .collect();

        println!("🎵 视频分P信息获取成功: 总共 {} 个分P", pages.len());
        for (i, page) in pages.iter().enumerate() {
            println!("  - P{}: {} (cid={}, {}s)", i + 1, page.part, page.cid, page.duration);
        }

        Ok(pages)
    }

    /// 获取视频的 cid（使用 pagelist API）
    /// 返回: (avid, cid)
    async fn fetch_video_info(&self, video_id: &VideoId) -> Result<(u64, u64)> {
        let pages = self.fetch_video_pages(video_id).await?;
        
        // 获取第1P的 cid
        let first_page = &pages[0];
        let cid = first_page.cid;
        
        // 从 video_id 获取 avid
        let avid = match video_id {
            VideoId::Av(av) => *av,
            VideoId::Bv(_) => 0, // 占位值，后续会使用 bvid
        };

        if pages.len() > 1 {
            println!("🎵 提示: 该视频有 {} 个分P，当前使用第1P", pages.len());
        }

        Ok((avid, cid))
    }

    /// 获取音频流列表（默认使用第1P）
    pub async fn fetch_audio_streams(
        &self,
        video_id: &VideoId,
    ) -> Result<Vec<AudioStream>> {
        // 1. 获取 cid
        let (_avid, cid) = self.fetch_video_info(video_id).await?;
        
        // 2. 获取播放 URL
        self.fetch_audio_streams_by_cid(video_id, cid).await
    }
    
    /// 根据 cid 获取音频流列表
    pub async fn fetch_audio_streams_by_cid(
        &self,
        video_id: &VideoId,
        cid: u64,
    ) -> Result<Vec<AudioStream>> {
        // 根据 video_id 类型选择参数
        let id_param = match video_id {
            VideoId::Bv(bvid) => vec![
                ("bvid", bvid.clone()),
                ("cid", cid.to_string()),
            ],
            VideoId::Av(avid) => vec![
                ("avid", avid.to_string()),
                ("cid", cid.to_string()),
            ],
        };
        
        let mut params = id_param;
        params.extend(vec![
            ("qn", "127".to_string()),
            ("fnval", "4048".to_string()),
            ("fnver", "0".to_string()),
            ("fourk", "1".to_string()),
        ]);

        let query = wbi::sign_wbi(&self.client.http, &params.iter().map(|(k, v)| (*k, v.clone())).collect::<Vec<_>>()).await?;
        let url = format!("https://api.bilibili.com/x/player/wbi/playurl?{}", query);

        println!("🎵 正在获取播放 URL: cid={}, qn=127, fnval=4048", cid);
        println!("🎵 播放 URL 完整地址: {}", url);

        let response = self
            .client
            .http
            .get(&url)
            .header("Referer", "https://www.bilibili.com")
            .header("Origin", "https://www.bilibili.com")
            .header("User-Agent", "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36")
            .send()
            .await
            .context("获取播放 URL 失败")?;

        let status = response.status();
        let body_text = response.text().await.context("读取响应失败")?;

        println!("🎵 播放 URL 响应状态: {}", status);
        println!("🎵 播放 URL 响应内容: {}", &body_text[..body_text.len().min(800)]);

        let resp: PlayurlResp = serde_json::from_str(&body_text)
            .with_context(|| format!("解析播放 URL 失败，响应内容: {}", &body_text[..body_text.len().min(200)]))?;

        println!("🎵 播放 URL 响应: code={}", resp.code);

        if resp.code != 0 {
            anyhow::bail!("获取播放 URL 失败: code={}", resp.code);
        }

        let mut audio_streams = Vec::new();

        // 优先尝试使用 DASH 格式
        if let Some(dash) = resp.data.dash {
            // DASH 格式处理逻辑

            // 保存长度用于日志输出
            let normal_audio_count = dash.audio.len();

            // 普通音轨
            for audio in dash.audio {
                audio_streams.push(AudioStream {
                    id: audio.id,
                    base_url: audio.base_url.clone(),
                    backup_urls: audio.backup_url.clone().unwrap_or_default(),
                    bandwidth: audio.bandwidth.unwrap_or(0),
                    codecs: audio.codecs.clone().unwrap_or_else(|| "unknown".to_string()),
                });
            }

            // 杜比音轨
            if let Some(dolby) = &dash.dolby {
                if let Some(list) = &dolby.audio {
                    for audio in list {
                        audio_streams.push(AudioStream {
                            id: audio.id,
                            base_url: audio.base_url.clone(),
                            backup_urls: audio.backup_url.clone().unwrap_or_default(),
                            bandwidth: audio.bandwidth.unwrap_or(0),
                            codecs: format!("dolby-{}", audio.codecs.as_ref().unwrap_or(&String::from("unknown"))),
                        });
                    }
                }
            }

            // FLAC 无损音轨
            if let Some(flac) = &dash.flac {
                audio_streams.push(AudioStream {
                    id: flac.audio.id,
                    base_url: flac.audio.base_url.clone(),
                    backup_urls: flac.audio.backup_url.clone().unwrap_or_default(),
                    bandwidth: flac.audio.bandwidth.unwrap_or(0),
                    codecs: format!("flac-{}", flac.audio.codecs.as_ref().unwrap_or(&String::from("unknown"))),
                });
            }

            println!(
                "🎵 DASH 音频流解析成功: 普通音轨={}, 杜比={}, FLAC={}",
                normal_audio_count,
                dash.dolby.as_ref().and_then(|d| d.audio.as_ref()).map(|v| v.len()).unwrap_or(0),
                if dash.flac.is_some() { 1 } else { 0 }
            );
        } else if !resp.data.durl.is_empty() {
            // 使用 FLV 格式作为备选方案
            println!("🎵 没有 DASH 流，使用 FLV 格式 (durl)");
            for (idx, durl) in resp.data.durl.iter().enumerate() {
                audio_streams.push(AudioStream {
                    id: idx as i32,
                    base_url: durl.url.clone(),
                    backup_urls: durl.backup_url.clone(),
                    bandwidth: durl.size,  // 使用文件大小作为带宽估算
                    codecs: "flv".to_string(),
                });
            }
            println!("🎵 FLV 音频流解析成功: {} 个流", resp.data.durl.len());
        } else {
            anyhow::bail!("没有可用的音频流（既没有 DASH 也没有 durl）");
        }

        if audio_streams.is_empty() {
            anyhow::bail!("没有可用的音频流");
        }

        // 按带宽降序排序（高音质优先）
        audio_streams.sort_by(|a, b| b.bandwidth.cmp(&a.bandwidth));

        Ok(audio_streams)
    }

    /// 获取最佳音质的音频流
    pub async fn fetch_best_audio(&self, video_id: &VideoId) -> Result<AudioStream> {
        let streams = self.fetch_audio_streams(video_id).await?;
        streams
            .into_iter()
            .next()
            .ok_or_else(|| anyhow::anyhow!("没有可用的音频流"))
    }
}
