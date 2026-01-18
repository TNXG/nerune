use flutter_rust_bridge::frb;
use std::sync::Arc;
use tokio::sync::Mutex;

use crate::bilibili::{auth, audio, client, cookies, favorite, search, cookie_refresh};

// 全局客户端实例（线程安全）
static CLIENT: Mutex<Option<Arc<client::BiliClient>>> = Mutex::const_new(None);

/// 初始化 Bilibili 客户端
#[frb(init)]
pub fn init_app() {
    // Android 平台的 rustls-platform-verifier 初始化
    // 注意：flutter_rust_bridge 会自动处理 Android JNI 环境
    // 我们不需要手动初始化 rustls-platform-verifier
    // 它会在第一次使用时自动初始化
}

/// 设置应用存储路径 (用于保存 Cookie 等)
#[frb]
pub fn setup_storage(path: String) {
    cookies::set_cookie_storage_dir(path);
}

/// 生成登录二维码
///
/// 返回包含二维码 URL 和 key 的数据
#[frb]
pub async fn generate_qrcode() -> Result<QrCodeDataDto, String> {
    let client = Arc::new(client::BiliClient::new().map_err(|e| format!("创建客户端失败: {}", e))?);

    let login_manager = auth::LoginManager::new(client.clone());
    let qr_data = login_manager
        .generate_qrcode()
        .await
        .map_err(|e| format!("生成二维码失败: {}", e))?;

    // 保存客户端到全局
    *CLIENT.lock().await = Some(client);

    Ok(QrCodeDataDto {
        url: qr_data.url,
        qrcode_key: qr_data.qrcode_key,
    })
}

/// 轮询二维码登录状态
///
/// 参数:
/// - qrcode_key: 二维码 key
///
/// 返回登录状态:
/// - 0: 等待扫码
/// - 1: 已扫码，等待确认
/// - 2: 登录成功
/// - 3: 二维码已过期
/// - -1: 错误（错误信息在 message 中）
#[frb]
pub async fn poll_qrcode_status(qrcode_key: String) -> Result<LoginStatusDto, String> {
    let client = CLIENT
        .lock()
        .await
        .clone()
        .ok_or_else(|| "客户端未初始化".to_string())?;

    let login_manager = auth::LoginManager::new(client);
    let status = login_manager
        .poll_qrcode_status(&qrcode_key)
        .await
        .map_err(|e| format!("轮询状态失败: {}", e))?;

    Ok(match status {
        auth::LoginStatus::Waiting => LoginStatusDto {
            code: 0,
            message: "等待扫码".to_string(),
        },
        auth::LoginStatus::Scanned => LoginStatusDto {
            code: 1,
            message: "已扫码，等待确认".to_string(),
        },
        auth::LoginStatus::Confirmed(refresh_token) => {
            // 保存刷新 Token
            if !refresh_token.is_empty() {
                println!("🔑 收到 refresh_token: {}", refresh_token);
                if let Some(client) = CLIENT.lock().await.as_ref() {
                    match client.add_cookie("ac_time_value", &refresh_token) {
                        Ok(_) => println!("✅ refresh_token 已添加到 Cookie Jar"),
                        Err(e) => println!("❌ 添加 refresh_token 失败: {}", e),
                    }
                } else {
                    println!("⚠️ CLIENT 为空，无法保存 refresh_token");
                }
            } else {
                println!("⚠️ refresh_token 为空");
            }

            // 登录成功，保存 Cookie (不需要这里保存到文件，由 Flutter 保存到 SecureStorage)
            // if let Err(e) = save_current_cookies().await {
            //     return Err(format!("保存 Cookie 失败: {}", e));
            // }
            LoginStatusDto {
                code: 2,
                message: "登录成功".to_string(),
            }
        }
        auth::LoginStatus::Expired => LoginStatusDto {
            code: 3,
            message: "二维码已过期".to_string(),
        },
        auth::LoginStatus::Error(msg) => LoginStatusDto {
            code: -1,
            message: format!("错误: {}", msg),
        },
    })
}

/// 检查是否已登录
#[frb]
pub async fn is_logged_in() -> bool {
    let client = match CLIENT.lock().await.clone() {
        Some(c) => c,
        None => return false,
    };

    let login_manager = auth::LoginManager::new(client);
    login_manager.is_logged_in().await
}

/// 导出当前 Cookie 为 JSON 字符串
#[frb]
pub async fn export_cookies() -> Result<String, String> {
    let client = CLIENT
        .lock()
        .await
        .clone()
        .ok_or_else(|| "客户端未初始化".to_string())?;

    println!("📤 开始导出 Cookie...");
    match client.export_cookies() {
        Ok(cookies) => {
            println!("✅ Cookie 导出成功 (长度: {})", cookies.len());
            // 检查是否包含 refresh_token
            if cookies.contains("ac_time_value=") {
                println!("✅ 导出的 Cookie 包含 ac_time_value");
            } else {
                println!("⚠️ 导出的 Cookie 不包含 ac_time_value");
            }
            Ok(cookies)
        },
        Err(e) => {
            println!("❌ 导出 Cookie 失败: {}", e);
            Err(format!("导出 Cookie 失败: {}", e))
        }
    }
}

/// 从 JSON 字符串导入 Cookie
#[frb]
pub async fn import_cookies(cookie_json: String) -> Result<(), String> {
    let client = client::BiliClient::with_cookies(cookie_json)
        .map_err(|e| format!("导入 Cookie 失败: {}", e))?;

    *CLIENT.lock().await = Some(Arc::new(client));
    Ok(())
}

/// 加载并刷新 Cookie
/// 
/// 如果 Cookie 发生了刷新，返回新的 Cookie 字符串
/// 如果 Cookie 有效且不需要刷新，返回 None
#[frb]
pub async fn load_and_refresh_cookies(cookie_data: String) -> Result<Option<String>, String> {
    println!("🍪 加载 Cookie (长度: {})", cookie_data.len());
    
    let client = client::BiliClient::with_cookies(cookie_data)
        .map_err(|e| format!("创建客户端失败: {}", e))?;
    
    let client = Arc::new(client);
    *CLIENT.lock().await = Some(client.clone());
    
    // 检查并刷新
    let refresher = cookie_refresh::CookieRefresher::new(client.clone());
    match refresher.check_and_refresh().await {
        Ok(refreshed) => {
            if refreshed {
                println!("✅ Cookie 已刷新");
                match client.export_cookies() {
                    Ok(new_cookies) => Ok(Some(new_cookies)),
                    Err(e) => {
                        println!("❌ 导出新 Cookie 失败: {}", e);
                        Err(format!("导出新 Cookie 失败: {}", e))
                    }
                }
            } else {
                println!("✅ Cookie 无需刷新");
                Ok(None)
            }
        },
        Err(e) => {
            println!("❌ Cookie 刷新检查失败: {}", e);
            // 刷新检查失败不一是致命错误，可能只是网络问题
            // 但如果是因为未登录 (-101)，那么应该视为失效
            // 这里我们返回错误让 Flutter 处理
            Err(format!("检查刷新失败: {}", e))
        }
    }
}

/// 清除当前 Cookie
#[frb]
pub async fn clear_cookies() -> Result<(), String> {
    let client = CLIENT
        .lock()
        .await
        .clone()
        .ok_or_else(|| "客户端未初始化".to_string())?;

    client
        .clear_cookies()
        .map_err(|e| format!("清除 Cookie 失败: {}", e))
}

/// 退出登录
/// 
/// 调用 B站 API 注销当前登录 Token，使 SESSDATA 失效
#[frb]
pub async fn logout() -> Result<(), String> {
    let client = CLIENT
        .lock()
        .await
        .clone()
        .ok_or_else(|| "客户端未初始化".to_string())?;

    let login_manager = auth::LoginManager::new(client.clone());
    login_manager
        .logout()
        .await
        .map_err(|e| format!("退出登录失败: {}", e))?;
    
    // 退出成功后清除客户端
    *CLIENT.lock().await = None;
    
    Ok(())
}

// ============ 音频流解析 ============

/// 获取视频的所有分P列表
///
/// 参数:
/// - video_id: 视频 ID（支持 BV 号或 AV 号）
///
/// 返回视频的所有分P信息
#[frb]
pub async fn fetch_video_pages(video_id: String) -> Result<Vec<VideoPageDto>, String> {
    let client = CLIENT
        .lock()
        .await
        .clone()
        .ok_or_else(|| "客户端未初始化，请先登录".to_string())?;

    let video_id_parsed = audio::VideoId::parse(&video_id)
        .map_err(|e| format!("解析视频 ID 失败: {}", e))?;

    let fetcher = audio::AudioFetcher::new(client);
    let pages = fetcher
        .fetch_video_pages(&video_id_parsed)
        .await
        .map_err(|e| format!("获取视频分P列表失败: {}", e))?;

    let dtos: Vec<VideoPageDto> = pages
        .into_iter()
        .map(|p| VideoPageDto {
            cid: p.cid,
            page: p.page as u64,
            part: p.part,
            duration: p.duration,
        })
        .collect();

    Ok(dtos)
}

/// 获取视频指定分P的音频流列表
///
/// 参数:
/// - video_id: 视频 ID（支持 BV 号或 AV 号）
/// - cid: 分P的 cid
///
/// 返回按音质从高到低排序的音频流列表
#[frb]
pub async fn fetch_audio_streams_by_cid(
    video_id: String,
    cid: u64,
) -> Result<Vec<AudioStreamDto>, String> {
    let client = CLIENT
        .lock()
        .await
        .clone()
        .ok_or_else(|| "客户端未初始化，请先登录".to_string())?;

    let video_id_parsed = audio::VideoId::parse(&video_id)
        .map_err(|e| format!("解析视频 ID 失败: {}", e))?;

    let fetcher = audio::AudioFetcher::new(client);
    let streams = fetcher
        .fetch_audio_streams_by_cid(&video_id_parsed, cid)
        .await
        .map_err(|e| format!("获取音频流失败: {}", e))?;

    let dtos: Vec<AudioStreamDto> = streams
        .into_iter()
        .map(|s| AudioStreamDto {
            id: s.id,
            base_url: s.base_url,
            backup_urls: s.backup_urls,
            bandwidth: s.bandwidth,
            codecs: s.codecs,
        })
        .collect();

    Ok(dtos)
}

/// 获取视频的音频流列表
///
/// 参数:
/// - video_id: 视频 ID（支持 BV 号或 AV 号）
/// - cid: 可选的分P cid，如果不传则使用第1P
///
/// 返回按音质从高到低排序的音频流列表
#[frb]
pub async fn fetch_audio_streams(
    video_id: String,
    cid: Option<u64>,
) -> Result<Vec<AudioStreamDto>, String> {
    let client = CLIENT
        .lock()
        .await
        .clone()
        .ok_or_else(|| "客户端未初始化，请先登录".to_string())?;

    let video_id_parsed = audio::VideoId::parse(&video_id)
        .map_err(|e| format!("解析视频 ID 失败: {}", e))?;

    let fetcher = audio::AudioFetcher::new(client);
    let streams = if let Some(cid_value) = cid {
        // 如果指定了 cid，使用指定的分P
        fetcher
            .fetch_audio_streams_by_cid(&video_id_parsed, cid_value)
            .await
            .map_err(|e| format!("获取音频流失败: {}", e))?
    } else {
        // 否则使用默认（第1P）
        fetcher
            .fetch_audio_streams(&video_id_parsed)
            .await
            .map_err(|e| format!("获取音频流失败: {}", e))?
    };

    let dtos: Vec<AudioStreamDto> = streams
        .into_iter()
        .map(|s| AudioStreamDto {
            id: s.id,
            base_url: s.base_url,
            backup_urls: s.backup_urls,
            bandwidth: s.bandwidth,
            codecs: s.codecs,
        })
        .collect();

    Ok(dtos)
}

// ============ 搜索 ============

/// 搜索视频
///
/// 参数:
/// - keyword: 搜索关键词（支持普通关键词、BV 号、AV 号）
/// - page: 页码（从 1 开始）
///
/// 返回搜索结果列表
#[frb]
pub async fn search_videos(keyword: String, page: i32) -> Result<Vec<VideoSearchResultDto>, String> {
    let client = CLIENT
        .lock()
        .await
        .clone()
        .ok_or_else(|| "客户端未初始化".to_string())?;

    let searcher = search::Searcher::new(client);
    let results = searcher
        .search(&keyword, page as u32)
        .await
        .map_err(|e| format!("搜索失败: {}", e))?;

    let dtos: Vec<VideoSearchResultDto> = results
        .into_iter()
        .map(|r| VideoSearchResultDto {
            title: r.title,
            description: r.description,
            bvid: r.bvid,
            aid: r.aid,
            author: r.author,
            cover: r.cover,
            duration: r.duration,
            view: r.view,
            pubdate: r.pubdate,
        })
        .collect();

    Ok(dtos)
}

/// 通过 BV/AV 号直接获取视频详细信息
///
/// 参数:
/// - video_id: 视频 ID（支持 BV 号或 AV 号）
///
/// 返回视频详细信息（包括分P列表）
#[frb]
pub async fn get_video_info(video_id: String) -> Result<VideoInfoDto, String> {
    let client = CLIENT
        .lock()
        .await
        .clone()
        .ok_or_else(|| "客户端未初始化".to_string())?;

    let searcher = search::Searcher::new(client);
    let info = searcher
        .search_by_id(&video_id)
        .await
        .map_err(|e| format!("获取视频信息失败: {}", e))?;

    let pages_dto: Vec<VideoPageDto> = info
        .pages
        .into_iter()
        .map(|p| VideoPageDto {
            page: p.page,
            cid: p.cid,
            part: p.part,
            duration: p.duration,
        })
        .collect();

    Ok(VideoInfoDto {
        title: info.title,
        description: info.description,
        bvid: info.bvid,
        aid: info.aid,
        author: info.author,
        mid: info.mid,
        cover: info.cover,
        duration: info.duration,
        view: info.view,
        like: info.like,
        pubdate: info.pubdate,
        pages: pages_dto,
    })
}

// ============ 收藏夹 ============

/// 获取"歌曲"收藏夹的 ID
///
/// 返回"歌曲"收藏夹的 media_id，如果不存在则返回 0
#[frb]
pub async fn get_music_favorite_folder_id() -> Result<u64, String> {
    let client = CLIENT
        .lock()
        .await
        .clone()
        .ok_or_else(|| "客户端未初始化".to_string())?;

    let manager = favorite::FavoriteManager::new(client);
    let id = manager
        .get_music_folder_id()
        .await
        .map_err(|e| format!("获取收藏夹 ID 失败: {}", e))?;

    Ok(id.unwrap_or(0))
}

/// 获取收藏夹列表
#[frb]
pub async fn get_favorite_folders() -> Result<Vec<FavoriteFolderDto>, String> {
    let client = CLIENT
        .lock()
        .await
        .clone()
        .ok_or_else(|| "客户端未初始化".to_string())?;

    let manager = favorite::FavoriteManager::new(client);
    let folders = manager
        .get_favorite_folders()
        .await
        .map_err(|e| format!("获取收藏夹列表失败: {}", e))?;

    let dtos: Vec<FavoriteFolderDto> = folders
        .into_iter()
        .map(|f| FavoriteFolderDto {
            id: f.id,
            title: f.title,
            cover: f.cover,
            media_count: f.media_count,
        })
        .collect();

    Ok(dtos)
}

/// 获取收藏夹中的资源列表
///
/// 参数:
/// - folder_id: 收藏夹 ID
/// - page: 页码（从 1 开始）
/// - page_size: 每页数量（默认 20）
#[frb]
pub async fn get_favorite_resources(
    folder_id: u64,
    page: i32,
    page_size: i32,
) -> Result<Vec<FavoriteResourceDto>, String> {
    let client = CLIENT
        .lock()
        .await
        .clone()
        .ok_or_else(|| "客户端未初始化".to_string())?;

    let manager = favorite::FavoriteManager::new(client);
    let resources = manager
        .get_favorite_resources(folder_id, page as u32, page_size as u32)
        .await
        .map_err(|e| format!("获取收藏夹内容失败: {}", e))?;

    let dtos: Vec<FavoriteResourceDto> = resources
        .into_iter()
        .map(|r| FavoriteResourceDto {
            bvid: r.bvid,
            aid: r.aid,
            title: r.title,
            intro: r.intro,
            author: r.author,
            cover: r.cover,
            duration: r.duration,
            fav_time: r.fav_time,
        })
        .collect();

    Ok(dtos)
}

/// 获取"歌曲"收藏夹中的所有资源
///
/// 自动翻页获取所有资源
#[frb]
pub async fn get_all_music_resources() -> Result<Vec<FavoriteResourceDto>, String> {
    let client = CLIENT
        .lock()
        .await
        .clone()
        .ok_or_else(|| "客户端未初始化".to_string())?;

    let manager = favorite::FavoriteManager::new(client);
    let resources = manager
        .get_all_music_resources()
        .await
        .map_err(|e| format!("获取歌曲收藏夹内容失败: {}", e))?;

    let dtos: Vec<FavoriteResourceDto> = resources
        .into_iter()
        .map(|r| FavoriteResourceDto {
            bvid: r.bvid,
            aid: r.aid,
            title: r.title,
            intro: r.intro,
            author: r.author,
            cover: r.cover,
            duration: r.duration,
            fav_time: r.fav_time,
        })
        .collect();

    Ok(dtos)
}

/// 创建收藏夹
///
/// 参数:
/// - title: 收藏夹标题
/// - intro: 简介（可选）
/// - privacy: 是否公开（0=公开，1=私密，默认为公开）
/// - cover: 封面 URL（可选）
///
/// 返回新建收藏夹的 ID
#[frb]
pub async fn create_favorite_folder(
    title: String,
    intro: Option<String>,
    privacy: Option<i32>,
    cover: Option<String>,
) -> Result<u64, String> {
    let client = CLIENT
        .lock()
        .await
        .clone()
        .ok_or_else(|| "客户端未初始化".to_string())?;

    let manager = favorite::FavoriteManager::new(client);

    let folder_id = manager
        .create_folder(
            &title,
            intro.as_deref(),
            privacy,
            cover.as_deref(),
        )
        .await
        .map_err(|e| format!("创建收藏夹失败: {}", e))?;

    Ok(folder_id)
}

// ============ DTO (Data Transfer Objects) ============
// 这些结构体用于与 Flutter 交换数据

/// 二维码数据 DTO
#[derive(Debug, Clone)]
pub struct QrCodeDataDto {
    pub url: String,
    pub qrcode_key: String,
}

/// 登录状态 DTO
#[derive(Debug, Clone)]
pub struct LoginStatusDto {
    pub code: i32,
    pub message: String,
}

/// 音频流 DTO
#[derive(Debug, Clone)]
pub struct AudioStreamDto {
    /// 音频 ID
    pub id: i32,
    /// 基础 URL
    pub base_url: String,
    /// 备用 URL 列表
    pub backup_urls: Vec<String>,
    /// 带宽（用于判断音质）
    pub bandwidth: u64,
    /// 编码格式（如 mp4a.40.2, fLaC 等）
    pub codecs: String,
}

/// 视频搜索结果 DTO
#[derive(Debug, Clone)]
pub struct VideoSearchResultDto {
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

/// 视频详细信息 DTO
#[derive(Debug, Clone)]
pub struct VideoInfoDto {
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
    pub pages: Vec<VideoPageDto>,
}

/// 视频分P DTO
#[derive(Debug, Clone)]
pub struct VideoPageDto {
    /// 分P序号（从 1 开始）
    pub page: u64,
    /// 分P CID
    pub cid: u64,
    /// 分P标题
    pub part: String,
    /// 时长（秒）
    pub duration: u64,
}

/// 收藏夹 DTO
#[derive(Debug, Clone)]
pub struct FavoriteFolderDto {
    /// 收藏夹 ID（media_id）
    pub id: u64,
    /// 收藏夹标题
    pub title: String,
    /// 收藏夹封面
    pub cover: String,
    /// 视频数量
    pub media_count: u64,
}

/// 收藏夹资源 DTO
#[derive(Debug, Clone)]
pub struct FavoriteResourceDto {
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
