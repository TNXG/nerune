# Nerune Bilibili Rust API 文档

本文档描述了 Rust 后端提供给 Flutter 的所有接口及其使用方法。

---

## 目录

- [初始化与配置](#初始化与配置)
- [登录认证](#登录认证)
- [Cookie 管理](#cookie-管理)
- [音频流解析](#音频流解析)
- [视频搜索](#视频搜索)
- [收藏夹管理](#收藏夹管理)
- [数据类型 (DTO)](#数据类型-dto)

---

## 初始化与配置

### `init_app()`
**初始化 Bilibili 客户端**

```dart
// 在 main.dart 中调用
await RustLib.init();
```

- **说明**: 自动初始化，无需手动调用
- **返回**: `void`

---

### `setup_storage(String path)`
**设置应用存储路径**

```dart
// 设置 Cookie 存储路径
await RustLib.setupStorage('/path/to/storage');
```

- **参数**: `path` - 存储目录路径
- **返回**: `void`
- **说明**: 必须在登录前调用，用于保存 Cookie

---

## 登录认证

### `generate_qrcode()`
**生成登录二维码**

```dart
final result = await RustLib.generateQrcode();
if (result case Ok(data)) {
  // data.url - 二维码图片 URL
  // data.qrcodeKey - 二维码 key（用于轮询）
  print('二维码URL: ${data.url}');
}
```

- **返回**: `Result<QrCodeDataDto, String>`
- **说明**:
  - 创建全局 HTTP 客户端
  - 返回二维码数据用于显示

---

### `poll_qrcode_status(String qrcode_key)`
**轮询二维码登录状态**

```dart
final result = await RustLib.pollQrcodeStatus(qrcodeKey);
if (result case Ok(status)) {
  switch (status.code) {
    case 0: print('等待扫码');
    case 1: print('已扫码，等待确认');
    case 2: print('登录成功');
    case 3: print('二维码已过期');
    case -1: print('错误: ${status.message}');
  }
}
```

- **参数**: `qrcode_key` - 二维码 key
- **返回**: `Result<LoginStatusDto, String>`
- **状态码**:
  - `0` - 等待扫码
  - `1` - 已扫码，等待确认
  - `2` - 登录成功（自动保存 Cookie）
  - `3` - 二维码已过期
  - `-1` - 错误

---

### `is_logged_in()`
**检查是否已登录**

```dart
final loggedIn = await RustLib.isLoggedIn();
if (loggedIn) {
  print('已登录');
}
```

- **返回**: `bool`
- **说明**: 通过检查 Cookie 验证登录状态

---

## Cookie 管理

### `load_saved_cookies()`
**从本地加载已保存的 Cookie**

```dart
final hasCookies = await RustLib.loadSavedCookies();
if (hasCookies) {
  print('Cookie 加载成功');
}
```

- **返回**: `Result<bool, String>`
- **说明**:
  - 成功返回 `true`
  - 无保存的 Cookie 返回 `false`
  - 加载成功后自动初始化全局客户端

---

### `export_cookies()`
**导出当前 Cookie 为字符串**

```dart
final result = await RustLib.exportCookies();
if (result case Ok(cookies)) {
  print(cookies); // "SESSDATA=xxx; bili_jct=yyy"
}
```

- **返回**: `Result<String, String>`
- **说明**: 导出格式为 `SESSDATA=xxx; bili_jct=yyy`

---

### `import_cookies(String cookie_json)`
**导入 Cookie 字符串**

```dart
final cookies = "SESSDATA=xxx; bili_jct=yyy";
await RustLib.importCookies(cookies);
```

- **参数**: `cookie_json` - Cookie 字符串
- **返回**: `Result<(), String>`

---

### `clear_cookies()`
**清除当前会话 Cookie**

```dart
await RustLib.clearCookies();
```

- **返回**: `Result<(), String>`

---

### `delete_saved_cookies()`
**删除本地保存的 Cookie**

```dart
await RustLib.deleteSavedCookies();
```

- **返回**: `Result<(), String>`

---

## 音频流解析

### `fetch_audio_streams(String video_id)`
**获取视频的所有音频流**

```dart
final streams = await RustLib.fetchAudioStreams('BV1xx411c7mD');
for (var stream in streams) {
  print('ID: ${stream.id}');
  print('URL: ${stream.baseUrl}');
  print('音质: ${stream.bandwidth} bps');
  print('编码: ${stream.codecs}');
}
```

- **参数**: `video_id` - 视频 ID（支持 BV 号或 AV 号）
- **返回**: `Result<Vec<AudioStreamDto>, String>`
- **说明**:
  - 按音质从高到低排序
  - 包含普通音轨、杜比音轨、FLAC 无损音轨

---

### `fetch_best_audio(String video_id)`
**获取最佳音质音频流**

```dart
final best = await RustLib.fetchBestAudio('BV1xx411c7mD');
print('最佳音质: ${best.codecs}');
print('播放 URL: ${best.baseUrl}');
```

- **参数**: `video_id` - 视频 ID（支持 BV 号或 AV 号）
- **返回**: `Result<AudioStreamDto, String>`
- **说明**: 返回带宽最高的音频流

---

## 视频搜索

### `search_videos(String keyword, int page)`
**搜索视频**

```dart
// 搜索关键词
final results = await RustLib.searchVideos('音乐', 1);

// 直接搜索 BV/AV 号
final results = await RustLib.searchVideos('BV1xx411c7mD', 1);

for (var video in results) {
  print('标题: ${video.title}');
  print('BV号: ${video.bvid}');
  print('UP主: ${video.author}');
}
```

- **参数**:
  - `keyword` - 搜索关键词（支持普通关键词、BV 号、AV 号）
  - `page` - 页码（从 1 开始）
- **返回**: `Result<Vec<VideoSearchResultDto>, String>`

---

### `get_video_info(String video_id)`
**获取视频详细信息**

```dart
final info = await RustLib.getVideoInfo('BV1xx411c7mD');
print('标题: ${info.title}');
print('简介: ${info.description}');
print('播放数: ${info.view}');
print('点赞数: ${info.like}');

// 获取分P列表
for (var page in info.pages) {
  print('P${page.page}: ${page.part}');
  print('CID: ${page.cid}');
}
```

- **参数**: `video_id` - 视频 ID（支持 BV 号或 AV 号）
- **返回**: `Result<VideoInfoDto, String>`
- **说明**: 包含分P列表，每个分P有独立的 `cid`

---

## 收藏夹管理

### `get_music_favorite_folder_id()`
**获取"歌曲"收藏夹 ID**

```dart
final folderId = await RustLib.getMusicFavoriteFolderId();
if (folderId == 0) {
  print('未找到"歌曲"收藏夹');
} else {
  print('歌曲收藏夹 ID: $folderId');
}
```

- **返回**: `Result<u64, String>`
- **说明**: 未找到时返回 `0`

---

### `get_favorite_folders()`
**获取所有收藏夹列表**

```dart
final folders = await RustLib.getFavoriteFolders();
for (var folder in folders) {
  print('ID: ${folder.id}');
  print('标题: ${folder.title}');
  print('视频数: ${folder.mediaCount}');
}
```

- **返回**: `Result<Vec<FavoriteFolderDto>, String>`

---

### `get_favorite_resources(int folder_id, int page, int page_size)`
**获取收藏夹内容（分页）**

```dart
final resources = await RustLib.getFavoriteResources(
  123456,  // folder_id
  1,        // page
  20,       // page_size
);
```

- **参数**:
  - `folder_id` - 收藏夹 ID
  - `page` - 页码（从 1 开始）
  - `page_size` - 每页数量（默认 20）
- **返回**: `Result<Vec<FavoriteResourceDto>, String>`

---

### `get_all_music_resources()`
**获取"歌曲"收藏夹的所有资源**

```dart
final songs = await RustLib.getAllMusicResources();
print('共 ${songs.length} 首歌曲');

for (var song in songs) {
  print('${song.title} - ${song.author}');
  print('BV: ${song.bvid}');

  // 获取音频流
  final audio = await RustLib.fetchBestAudio(song.bvid);
}
```

- **返回**: `Result<Vec<FavoriteResourceDto>, String>`
- **说明**: 自动翻页获取所有资源

---

### `create_favorite_folder(...)`
**创建收藏夹**

```dart
final folderId = await RustLib.createFavoriteFolder(
  '我的收藏',        // title - 必填
  '我的音乐收藏',    // intro - 可选
  0,                  // privacy - 0=公开, 1=私密
  'https://...',     // cover - 可选
);
print('新建收藏夹 ID: $folderId');
```

- **参数**:
  - `title` - 收藏夹标题（必填）
  - `intro` - 简介（可选）
  - `privacy` - 是否公开（可选，0=公开，1=私密）
  - `cover` - 封面 URL（可选）
- **返回**: `Result<u64, String>`
- **说明**: 返回新建收藏夹的 ID

---

## 数据类型 (DTO)

### `QrCodeDataDto`
```dart
{
  'url': String,        // 二维码图片 URL
  'qrcodeKey': String,  // 二维码 key
}
```

---

### `LoginStatusDto`
```dart
{
  'code': int,     // 状态码
  'message': String, // 状态消息
}
```

---

### `AudioStreamDto`
```dart
{
  'id': int,                    // 音频流 ID
  'baseUrl': String,            // 基础播放 URL
  'backupUrls': List<String>,   // 备用 URL 列表
  'bandwidth': int,             // 带宽（音质）
  'codecs': String,             // 编码格式
}
```

---

### `VideoSearchResultDto`
```dart
{
  'title': String,       // 标题
  'description': String,  // 简介
  'bvid': String,        // BV 号
  'aid': int,            // AV 号
  'author': String,      // UP 主
  'cover': String,       // 封面 URL
  'duration': int,       // 时长（秒）
  'view': int,           // 播放数
  'pubdate': int,        // 投稿时间
}
```

---

### `VideoInfoDto`
```dart
{
  'title': String,              // 标题
  'description': String,         // 简介
  'bvid': String,               // BV 号
  'aid': int,                   // AV 号
  'author': String,             // UP 主
  'mid': int,                   // UP 主 ID
  'cover': String,              // 封面 URL
  'duration': int,              // 时长（秒）
  'view': int,                  // 播放数
  'like': int,                  // 点赞数
  'pubdate': int,               // 投稿时间
  'pages': List<VideoPageDto>,  // 分P列表
}
```

---

### `VideoPageDto`
```dart
{
  'page': int,      // 分P序号（从 1 开始）
  'cid': int,       // 分P CID（用于获取音频流）
  'part': String,   // 分P标题
  'duration': int,  // 时长（秒）
}
```

---

### `FavoriteFolderDto`
```dart
{
  'id': int,             // 收藏夹 ID (media_id)
  'title': String,       // 收藏夹标题
  'cover': String,       // 封面 URL
  'mediaCount': int,     // 视频数量
}
```

---

### `FavoriteResourceDto`
```dart
{
  'bvid': String,      // BV 号
  'aid': int,          // AV 号
  'title': String,     // 标题
  'intro': String,     // 简介
  'author': String,    // UP 主
  'cover': String,     // 封面
  'duration': int,     // 时长（秒）
  'favTime': int,      // 收藏时间
}
```

---

## 典型使用流程

### 1. 登录流程
```dart
// 1. 初始化
await RustLib.init();
await RustLib.setupStorage(await getApplicationDocumentsDirectory().path);

// 2. 检查是否已登录
final loggedIn = await RustLib.isLoggedIn();
if (!loggedIn) {
  // 3. 尝试加载已保存的 Cookie
  final hasSaved = await RustLib.loadSavedCookies();
  if (!hasSaved) {
    // 4. 生成二维码
    final qrData = await RustLib.generateQrcode();

    // 5. 显示二维码并开始轮询
    Timer.periodic(Duration(seconds: 2), (timer) async {
      final status = await RustLib.pollQrcodeStatus(qrData.qrcodeKey);

      if (status.code == 2) {
        // 登录成功
        timer.cancel();
      } else if (status.code == 3) {
        // 过期，重新生成
        timer.cancel();
      }
    });
  }
}
```

---

### 2. 播放音乐流程
```dart
// 1. 获取"歌曲"收藏夹
final folderId = await RustLib.getMusicFavoriteFolderId();
if (folderId == 0) {
  // 创建"歌曲"收藏夹
  await RustLib.createFavoriteFolder('歌曲', null, 0, null);
}

// 2. 获取所有歌曲
final songs = await RustLib.getAllMusicResources();

// 3. 播放第一首
final firstSong = songs.first;
final audio = await RustLib.fetchBestAudio(firstSong.bvid);

// 4. 使用 audio.baseUrl 播放
player.play(audio.baseUrl);
```

---

### 3. 搜索并收藏流程
```dart
// 1. 搜索视频
final results = await RustLib.searchVideos('周杰伦', 1);

// 2. 获取视频详情
final info = await RustLib.getVideoInfo(results[0].bvid);

// 3. 获取音频
final audio = await RustLib.fetchBestAudio(info.bvid);

// 4. 播放
player.play(audio.baseUrl);
```

---

## 注意事项

1. **异步调用**: 所有接口都是异步的，需要使用 `await`
2. **错误处理**: 所有返回值都是 `Result<T, String>`，需要处理错误
3. **客户端初始化**: 大部分接口需要先调用 `generate_qrcode()` 或 `load_saved_cookies()` 初始化全局客户端
4. **Cookie 保存**: 登录成功后自动保存 Cookie，下次启动可直接加载
5. **音频流 URL**:
   - `baseUrl` 是主播放地址
   - `backupUrls` 是备用地址
   - URL 有时效性，建议播放前获取

---

## API 状态码

### 登录相关
- `0` - 等待扫码
- `1` - 已扫码，等待确认
- `2` - 登录成功
- `3` - 二维码已过期
- `-1` - 错误

---

## 更新日志

- **v1.0.0** - 初始版本
  - 二维码登录
  - Cookie 管理
  - 音频流解析
  - 视频搜索
  - 收藏夹管理
