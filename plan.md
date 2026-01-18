# Android Bilibili 视频播放应用 - 实现方案

## 项目概述

基于现有的 Flutter + Rust 架构，实现一个 Android 应用，支持 Bilibili 账号自动登录、Cookie 管理、视频解析和播放功能。

**技术栈**：
- 前端：Flutter (Dart)
- 后端：Rust (通过 flutter_rust_bridge 集成)
- 视频播放：video_player / better_player
- 二维码：mobile_scanner / qr_code_scanner
- 本地存储：shared_preferences / hive

**参考项目**：selfani (已有完整的 Rust 实现)

---

## 架构设计

```
┌─────────────────────────────────────────────────────────┐
│                     Flutter UI Layer                    │
│  ┌──────────┐  ┌──────────┐  ┌──────────┐  ┌────────┐  │
│  │登录页面  │  │视频列表  │  │视频详情  │  │播放器  │  │
│  └──────────┘  └──────────┘  └──────────┘  └────────┘  │
└─────────────────────┬───────────────────────────────────┘
                      │ flutter_rust_bridge
┌─────────────────────┴───────────────────────────────────┐
│                    Rust Backend Layer                   │
│  ┌──────────────┐  ┌──────────────┐  ┌───────────────┐  │
│  │  Auth Module │  │ Video Module │  │ Storage Module│  │
│  │  - 登录鉴权  │  │  - 视频解析  │  │  - Cookie管理  │  │
│  │  - WBI签名   │  │  - URL获取   │  │  - 本地存储    │  │
│  └──────────────┘  └──────────────┘  └───────────────┘  │
└─────────────────────┬───────────────────────────────────┘
                      │ HTTP
┌─────────────────────┴───────────────────────────────────┐
│                   Bilibili API                          │
└─────────────────────────────────────────────────────────┘
```

---

## 实现步骤

### 阶段一：Rust 后端开发 (flutter_rust_bridge)

#### 1.1 数据结构定义

在 `rust/src/api/` 下创建以下模块：

```rust
// rust/src/api/bilibili.rs

// 数据结构
pub struct QrCodeData {
    pub url: String,
    pub qrcode_key: String,
}

pub enum LoginStatus {
    Waiting,
    Scanned,
    Confirmed,
    Expired,
    Error(String),
}

pub struct VideoInfo {
    pub avid: u64,
    pub cid: u64,
    pub title: String,
    pub cover: String,
    pub duration: u32,
}

pub struct PlayUrlData {
    pub video_urls: Vec<VideoTrack>,
    pub audio_urls: Vec<AudioTrack>,
}

pub struct VideoTrack {
    pub id: i32,
    pub quality: String,
    pub base_url: String,
    pub backup_urls: Vec<String>,
    pub bandwidth: u64,
    pub width: u32,
    pub height: u32,
    pub codec: String,
}

pub struct AudioTrack {
    pub id: i32,
    pub base_url: String,
    pub backup_urls: Vec<String>,
    pub bandwidth: u64,
    pub codec: String,
}
```

#### 1.2 核心功能实现

**文件结构**：
```
rust/src/api/
├── mod.rs              # 模块导出
├── bilibili.rs         # Bilibili API 核心
├── auth.rs             # 登录鉴权
├── video.rs            # 视频解析
└── storage.rs          # 本地存储
```

**主要 API 函数** (通过 `#[flutter_rust_bridge::frb]` 暴露)：

```rust
// auth.rs
#[flutter_rust_bridge::frb]
pub async fn generate_qrcode() -> Result<QrCodeData, String>;

#[flutter_rust_bridge::frb]
pub async fn poll_qrcode_status(qrcode_key: String) -> Result<LoginStatus, String>;

#[flutter_rust_bridge::frb]
pub fn save_cookies(cookies_json: String) -> Result<(), String>;

#[flutter_rust_bridge::frb]
pub fn load_cookies() -> Result<Option<String>, String>;

#[flutter_rust_bridge::frb]
pub fn is_logged_in() -> bool;

// video.rs
#[flutter_rust_bridge::frb]
pub async fn get_video_info(url: String) -> Result<VideoInfo, String>;

#[flutter_rust_bridge::frb]
pub async fn get_play_url(avid: u64, cid: u64) -> Result<PlayUrlData, String>;

// WBI 签名
#[flutter_rust_bridge::frb]
pub async fn sign_wbi(params: Vec<(String, String)>) -> Result<String, String>;
```

#### 1.3 复用 selfani 代码

**需要复用的模块**：
- `selfani/src/login.rs` → `rust/src/api/auth.rs`
- `selfani/src/cookies.rs` → `rust/src/api/storage.rs`
- `selfani/src/wbi.rs` → `rust/src/api/bilibili.rs`
- `selfani/src/playurl.rs` → `rust/src/api/video.rs`

**改造要点**：
1. 移除 CLI 相关代码 (如 `indicatif::ProgressBar`)
2. 移除 `println!`，改用 `log::` 或返回 Result
3. 将 Cookie 存储路径改为 Android 应用目录
4. 适配 `flutter_rust_bridge` 的数据类型要求

#### 1.4 Cookie 存储改造

```rust
// storage.rs
use flutter_rust_bridge::ffi::RustAutoOpaque;
use std::sync::Arc;
use tokio::sync::Mutex;

pub type CookieStoreMutex = Arc<Mutex<CookieStore>>;

// 获取 Android 应用数据目录
#[cfg(target_os = "android")]
fn get_app_data_dir() -> PathBuf {
    // 通过 JNI 获取应用数据目录
    // 或使用 flutter_rust_bridge 提供的路径 API
}

// Cookie 持久化到应用目录
pub fn get_cookie_path() -> PathBuf {
    let mut dir = get_app_data_dir();
    dir.push("cookies.json");
    dir
}
```

---

### 阶段二：Flutter UI 开发

#### 2.1 依赖添加

**pubspec.yaml**：
```yaml
dependencies:
  flutter:
    sdk: flutter

  # Rust bridge
  rust_lib_nerune:
    path: rust_builder
  flutter_rust_bridge: 2.11.1

  # 视频播放
  video_player: ^2.8.0
  # 或 better_player: ^0.0.83

  # 二维码
  mobile_scanner: ^4.0.0

  # 网络请求
  dio: ^5.4.0

  # 状态管理
  provider: ^6.1.0

  # 本地存储
  shared_preferences: ^2.2.0

  # UI 组件
  flutter_svg: ^2.0.0
  cached_network_image: ^3.3.0

  # 工具
  path_provider: ^2.1.0
  permission_handler: ^11.0.0
```

#### 2.2 状态管理设计

```dart
// lib/providers/auth_provider.dart
class AuthProvider extends ChangeNotifier {
  bool _isLoggedIn = false;
  String? _qrcodeKey;
  String? _qrcodeUrl;
  LoginStatus? _loginStatus;

  Future<void> init() async {
    _isLoggedIn = await RustLib.isLoggedIn();
    notifyListeners();
  }

  Future<void> startLogin() async {
    final result = await RustLib.generateQrcode();
    _qrcodeKey = result.qrcodeKey;
    _qrcodeUrl = result.url;
    notifyListeners();

    _startPolling();
  }

  void _startPolling() async {
    Timer.periodic(Duration(seconds: 2), (timer) async {
      if (_qrcodeKey == null) return;

      final status = await RustLib.pollQrcodeStatus(
        qrcodeKey: _qrcodeKey!,
      );

      _loginStatus = status;

      if (status is LoginConfirmed) {
        _isLoggedIn = true;
        timer.cancel();
        notifyListeners();
      } else if (status is LoginExpired || status is LoginError) {
        timer.cancel();
        notifyListeners();
      }
    });
  }
}
```

```dart
// lib/providers/video_provider.dart
class VideoProvider extends ChangeNotifier {
  List<VideoInfo> _videos = [];
  PlayUrlData? _currentPlayData;
  bool _isLoading = false;

  Future<void> parseVideo(String url) async {
    _isLoading = true;
    notifyListeners();

    try {
      final info = await RustLib.getVideoInfo(url: url);
      final playData = await RustLib.getPlayUrl(
        avid: info.avid,
        cid: info.cid,
      );

      _currentPlayData = playData;
      notifyListeners();
    } catch (e) {
      // 错误处理
    } finally {
      _isLoading = false;
      notifyListeners();
    }
  }

  String getBestVideoUrl() {
    // 选择最高画质
    if (_currentPlayData == null) return '';
    final videos = _currentPlayData!.videoUrls;
    videos.sort((a, b) => b.bandwidth.compareTo(a.bandwidth));
    return videos.first.baseUrl;
  }
}
```

#### 2.3 页面设计

**登录页面** (`lib/pages/login_page.dart`):
```dart
class LoginPage extends StatelessWidget {
  @override
  Widget build(BuildContext context) {
    return Consumer<AuthProvider>(
      builder: (context, auth, child) {
        if (auth.isLoggedIn) {
          return HomePage();
        }

        if (auth.qrcodeUrl == null) {
          return Center(
            child: ElevatedButton(
              onPressed: () => auth.startLogin(),
              child: Text('扫码登录'),
            ),
          );
        }

        return Column(
          children: [
            // 显示二维码
            QrImageView(data: auth.qrcodeUrl!),
            // 状态提示
            Text(_getStatusText(auth.loginStatus)),
            // 用 B 站 App 扫码
            Text('请使用 Bilibili App 扫码登录'),
          ],
        );
      },
    );
  }
}
```

**视频播放页面** (`lib/pages/player_page.dart`):
```dart
class PlayerPage extends StatelessWidget {
  final VideoInfo video;

  @override
  Widget build(BuildContext context) {
    return Consumer<VideoProvider>(
      builder: (context, videoProv, child) {
        final url = videoProv.getBestVideoUrl();

        return VideoPlayerScreen(
          videoUrl: url,
          title: video.title,
        );
      },
    );
  }
}

class VideoPlayerScreen extends StatefulWidget {
  final String videoUrl;
  final String title;

  @override
  _VideoPlayerScreenState createState() => _VideoPlayerScreenState();
}

class _VideoPlayerScreenState extends State<VideoPlayerScreen> {
  late VideoPlayerController _controller;

  @override
  void initState() {
    super.initState();
    _controller = VideoPlayerController.networkUrl(
      Uri.parse(widget.videoUrl),
      videoPlayerOptions: VideoPlayerOptions(
        // 设置请求头，带上 Cookie
        mixWithOthers: true,
      ),
    );

    // 添加 Cookie 请求头
    _controller.initialize().then((_) {
      setState(() {});
    });
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(title: Text(widget.title)),
      body: _controller.value.isInitialized
          ? AspectRatio(
              aspectRatio: _controller.value.aspectRatio,
              child: VideoPlayer(_controller),
            )
          : Center(child: CircularProgressIndicator()),
      floatingActionButton: FloatingActionButton(
        onPressed: () {
          setState(() {
            _controller.value.isPlaying
                ? _controller.pause()
                : _controller.play();
          });
        },
        child: Icon(
          _controller.value.isPlaying ? Icons.pause : Icons.play_arrow,
        ),
      ),
    );
  }
}
```

---

### 阶段三：Android 原生集成

#### 3.1 权限配置

**android/app/src/main/AndroidManifest.xml**:
```xml
<manifest>
    <uses-permission android:name="android.permission.INTERNET" />
    <uses-permission android:name="android.permission.CAMERA" />
    <uses-permission android:name="android.permission.READ_EXTERNAL_STORAGE" />
    <uses-permission android:name="android.permission.WRITE_EXTERNAL_STORAGE" />

    <application
        android:usesCleartextTraffic="true"
        ...>
        ...
    </application>
</manifest>
```

#### 3.2 Rust FFI 配置

确保 `rust_builder/Cargo.toml` 配置正确：

```toml
[package]
name = "rust_lib_nerune"
version = "0.1.0"
edition = "2021"
crate-type = ["cdylib", "staticlib"]

[lib]
name = "rust_lib_nerune"
crate-type = ["cdylib", "staticlib"]

[dependencies]
flutter_rust_bridge = "2.11.1"
# ... 其他依赖

[target.'cfg(target_os = "android")'.dependencies]
# Android 特定依赖
```

---

### 阶段四：高级功能

#### 4.1 视频缓存

使用 `dio` 的缓存适配器或 `flutter_cache_manager`：

```dart
final cachedManager = DefaultCacheManager();
final file = await cachedManager.getSingleFile(videoUrl);
```

#### 4.2 播放列表

```dart
class PlaylistProvider extends ChangeNotifier {
  List<VideoInfo> _playlist = [];
  int _currentIndex = 0;

  void addToPlaylist(VideoInfo video) {
    _playlist.add(video);
    notifyListeners();
  }

  VideoInfo? get nextVideo {
    if (_currentIndex + 1 < _playlist.length) {
      _currentIndex++;
      notifyListeners();
      return _playlist[_currentIndex];
    }
    return null;
  }
}
```

#### 4.3 播放历史

```dart
class HistoryProvider extends ChangeNotifier {
  final List<VideoInfo> _history = [];

  Future<void> addToHistory(VideoInfo video) async {
    _history.insert(0, video);
    if (_history.length > 50) _history.removeLast();

    // 持久化到本地
    final prefs = await SharedPreferences.getInstance();
    await prefs.setStringList(
      'history',
      _history.map((v) => jsonEncode(v.toJson())).toList(),
    );
  }
}
```

#### 4.4 系统播放卡片 (Notification Media Controls)

使用 `audio_service` 插件实现 Android 系统播放卡片，支持后台播放和锁屏控制：

**依赖配置**：
```yaml
dependencies:
  audio_service: ^0.18.0
  # audio_service 需要的依赖
  just_audio: ^0.9.36
  rxdart: ^0.27.7
```

**AndroidManifest.xml 配置**：
```xml
<manifest>
    <application>
        <!-- 前台服务声明 -->
        <service
            android:name="com.ryanheise.audioservice.AudioService"
            android:foregroundServiceType="mediaPlayback"
            android:exported="false">
            <intent-filter>
                <action android:name="android.media.browse.MediaBrowserService" />
            </intent-filter>
        </service>

        <!-- 用于接收媒体按钮事件 -->
        <receiver
            android:name="com.ryanheise.audioservice.MediaButtonReceiver"
            android:exported="false">
            <intent-filter>
                <action android:name="android.intent.action.MEDIA_BUTTON" />
            </intent-filter>
        </receiver>
    </application>
</manifest>
```

**实现播放服务**：
```dart
// lib/services/audio_player_handler.dart
import 'package:audio_service/audio_service.dart';
import 'package:just_audio/just_audio.dart';

class AudioPlayerHandler extends BaseAudioHandler {
  final _player = AudioPlayer();

  AudioPlayerHandler() {
    // 监听播放状态变化
    _player.playbackEventStream.map(_transformEvent).pipe(playbackState);
    _player.positionStream.pipe(position);

    // 监听播放完成后自动播放下一集
    _player.sequenceStream.listen((sequence) {
      if (sequence.isNotEmpty) {
        mediaItem.add(sequence.effective.first.tag as MediaItem);
      }
    });

    _player.playerStateStream.listen((state) {
      if (state.processingState == ProcessingState.completed) {
        // 播放完成，自动播放下一个
        skipToNext();
      }
    });
  }

  // 将播放状态转换为系统播放卡片状态
  PlaybackState _transformEvent(PlaybackEvent event) {
    return PlaybackState(
      controls: [
        MediaControl.skipToPrevious,
        if (_player.playing) MediaControl.pause else MediaControl.play,
        MediaControl.stop,
        MediaControl.skipToNext,
      ],
      systemActions: const {
        MediaAction.seek,
        MediaAction.seekForward,
        MediaAction.seekBackward,
      },
      androidCompactActionIndices: const [0, 1, 3],
      processingState: const {
        ProcessingState.idle: AudioProcessingState.idle,
        ProcessingState.loading: AudioProcessingState.loading,
        ProcessingState.buffering: AudioProcessingState.buffering,
        ProcessingState.ready: AudioProcessingState.ready,
        ProcessingState.completed: AudioProcessingState.completed,
      }[_player.processingState]!,
      playing: _player.playing,
      updatePosition: _player.position,
      bufferedPosition: _player.bufferedPosition,
      speed: _player.speed,
      queueIndex: event.currentIndex,
    );
  }

  @override
  Future<void> play() => _player.play();

  @override
  Future<void> pause() => _player.pause();

  @override
  Future<void> seek(Duration position) => _player.seek(position);

  @override
  Future<void> stop() => _player.stop();

  @override
  Future<void> skipToNext() async {
    // 从播放列表获取下一个视频
    final nextVideo = await PlaylistProvider().getNextVideo();
    if (nextVideo != null) {
      await playVideo(nextVideo);
    }
  }

  @override
  Future<void> skipToPrevious() async {
    // 播放上一个视频
    final prevVideo = await PlaylistProvider().getPreviousVideo();
    if (prevVideo != null) {
      await playVideo(prevVideo);
    }
  }

  // 播放指定视频
  Future<void> playVideo(VideoInfo video) async {
    final playData = await RustLib.getPlayUrl(
      avid: video.avid,
      cid: video.cid,
    );

    final bestQuality = playData.videoUrls
        .reduce((a, b) => a.bandwidth > b.bandwidth ? a : b);

    final mediaItem = MediaItem(
      id: video.avid.toString(),
      title: video.title,
      artist: 'Bilibili',
      artUri: Uri.parse(video.cover),
      duration: Duration(seconds: video.duration),
    );

    await _player.setUrl(
      bestQuality.baseUrl,
      headers: await _getBiliHeaders(),
    );

    this.mediaItem.add(mediaItem);
    await _player.play();
  }

  // 获取 Bilibili 请求头
  Future<Map<String, String>> _getBiliHeaders() async {
    final cookies = await RustLib.loadCookies();
    return {
      'Referer': 'https://www.bilibili.com',
      'User-Agent': 'Mozilla/5.0 (Linux; Android 12) ...',
      if (cookies != null) 'Cookie': cookies,
    };
  }
}
```

**初始化播放服务**：
```dart
// lib/main.dart
Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  await RustLib.init();

  // 初始化 audio_service
  await AudioService.init(
    builder: () => AudioPlayerHandler(),
    config: const AudioServiceConfig(
      androidNotificationChannelId: 'nerune.channel.audio',
      androidNotificationChannelName: 'Bilibili 播放',
      androidNotificationOngoing: true,
      androidShowNotificationBadge: false,
      androidNotificationIcon: 'mipmap/ic_launcher',
      androidStopForegroundOnPause: false,
    ),
  );

  runApp(MyApp());
}
```

**在播放页面中使用**：
```dart
class PlayerPage extends StatefulWidget {
  final VideoInfo video;

  @override
  _PlayerPageState createState() => _PlayerPageState();
}

class _PlayerPageState extends State<PlayerPage> {
  // 使用 StreamBuilder 监听播放状态
  @override
  Widget build(BuildContext context) {
    return Scaffold(
      body: Column(
        children: [
          // BetterPlayer 控件
          BetterPlayer(
            controller: _betterPlayerController,
          ),

          // 与系统播放卡片同步的自定义控制栏
          StreamBuilder<MediaState>(
            stream: AudioService.mediaState,
            builder: (context, snapshot) {
              final mediaState = snapshot.data;
              return PlaybackControls(mediaState: mediaState);
            },
          ),
        ],
      ),
    );
  }
}
```

#### 4.5 高级播放器配置（拖拽进度、流式播放）

使用 `better_player` 实现完整的播放器功能：

**依赖配置**：
```yaml
dependencies:
  better_player: ^0.0.83
```

**播放器配置**：
```dart
// lib/services/better_player_service.dart
class BetterPlayerService {
  late BetterPlayerController _controller;

  BetterPlayerController get controller => _controller;

  Future<void> initializePlayer(VideoInfo video) async {
    final playData = await RustLib.getPlayUrl(
      avid: video.avid,
      cid: video.cid,
    );

    final bestVideo = playData.videoUrls
        .reduce((a, b) => a.bandwidth > b.bandwidth ? a : b);

    final bestAudio = playData.audioUrls
        .reduce((a, b) => a.bandwidth > b.bandwidth ? a : b);

    final cookies = await RustLib.loadCookies();

    _controller = BetterPlayerController(
      BetterPlayerConfiguration(
        // 自动播放
        autoPlay: true,

        // 循环播放
        looping: false,

        // 宽高比
        aspectRatio: 16 / 9,

        // 拖拽配置
        controlsConfiguration: BetterPlayerControlsConfiguration(
          showPlayButton: true,
          showControls: true,
          enableProgressBar: true,
          enableProgressBarDrag: true,  // 支持拖拽进度条
          enableSkips: true,            // 支持快进/快退
          enableMute: true,
          enableFullscreen: true,
          enablePip: true,               // 画中画模式

          // 进度条拖拽手感配置
          progressBarPlayedColor: Colors.red,
          progressBarBufferedColor: Colors.grey,
          progressBarHandleColor: Colors.white,
          progressBarHandleSize: 12.0,

          // 快进/快退按钮
          enablePlayPause: true,
          skipForwardIcon: Icons.replay_10,
          skipBackwardIcon: Icons.replay_10,
          skipForwardDurationInMilliseconds: 10000,  // 10秒
          skipBackwardDurationInMilliseconds: 10000, // 10秒
        ),

        // 流式播放配置
        autoDetectFullscreenAspectRatio: true,
        autoDetectFullscreenDeviceOrientation: true,

        // 缓存配置
        cacheConfiguration: BetterPlayerCacheConfiguration(
          useCache: true,
          preCacheSize: 10 * 1024 * 1024,    // 预缓存 10MB
          maxCacheSize: 100 * 1024 * 1024,   // 最大缓存 100MB
          maxCacheFileSize: 50 * 1024 * 1024, // 单文件最大 50MB
        ),

        // 画质选择配置
        allowedQualities: _buildQualityList(playData.videoUrls),

        // 错误处理
        errorBuilder: (context, errorMessage) {
          return Center(
            child: Column(
              mainAxisAlignment: MainAxisAlignment.center,
              children: [
                Icon(Icons.error, color: Colors.red, size: 48),
                SizedBox(height: 16),
                Text('播放失败: $errorMessage'),
                ElevatedButton(
                  onPressed: () => retry(),
                  child: Text('重试'),
                ),
              ],
            ),
          );
        },

        // 画中画配置
        pipConfiguration: BetterPlayerPipConfiguration(
          enabled: true,
          androidPipEnableAutoOnEnteringPipMode: true,
        ),

        // 加载指示器
        loadingWidget: Center(
          child: CircularProgressIndicator(),
        ),

        // 请求头（添加 Cookie）
        headers: {
          'Referer': 'https://www.bilibili.com',
          'User-Agent': 'Mozilla/5.0 (Linux; Android 12) ...',
          if (cookies != null) 'Cookie': cookies,
        },
      ),

      // 数据源配置（DASH 流）
      BetterPlayerDataSource(
        BetterPlayerDataSourceType.network,
        bestVideo.baseUrl,
        notificationConfiguration: BetterPlayerNotificationConfiguration(
          showNotification: true,
          title: video.title,
          author: 'Bilibili',
          imageUrl: video.cover,
        ),
        subtitles: _buildSubtitles(playData.subtitles),
        videoFormat: BetterPlayerVideoFormat.dash,  // DASH 格式
        cacheConfiguration: BetterPlayerCacheConfiguration(
          useCache: true,
          preCacheSize: 10 * 1024 * 1024,
        ),
        // 音视频轨（DASH 需要）
        videoTracks: _buildVideoTracks(playData.videoUrls),
        audioTracks: _buildAudioTracks(playData.audioUrls),
      ),
    );

    await _controller.setupDataSource(_controller.dataSource!);
  }

  // 构建画质列表
  static List<BetterPlayerVideoQuality> _buildQualityList(
    List<VideoTrack> tracks,
  ) {
    return tracks.map((track) {
      return BetterPlayerVideoQuality(
        tracks.indexOf(track),
        '${track.width}p (${_getCodecName(track.codec)})',
      );
    }).toList();
  }

  // 构建视频轨
  static List<BetterPlayerAsmsTrack> _buildVideoTracks(
    List<VideoTrack> tracks,
  ) {
    return tracks.map((track) {
      return BetterPlayerAsmsTrack(
        track.id,
        track.width,
        track.height,
        track.bandwidth,
        track.codec,
        track.baseUrl,
      );
    }).toList();
  }

  // 构建音频轨
  static List<BetterPlayerAsmsTrack> _buildAudioTracks(
    List<AudioTrack> tracks,
  ) {
    return tracks.map((track) {
      return BetterPlayerAsmsTrack(
        track.id,
        0,
        0,
        track.bandwidth,
        track.codec,
        track.baseUrl,
      );
    }).toList();
  }

  // 字幕支持
  static List<BetterPlayerSubtitlesSource> _buildSubtitles(
    List<Subtitle>? subtitles,
  ) {
    if (subtitles == null) return [];
    return subtitles.map((sub) {
      return BetterPlayerSubtitlesSource(
        type: BetterPlayerSubtitlesSourceType.network,
        name: sub.language,
        url: sub.url,
      );
    }).toList();
  }

  // 获取编码名称
  static String _getCodecName(String codec) {
    switch (codec.toLowerCase()) {
      case 'avc':
      case 'h264':
        return 'H.264';
      case 'hev':
      case 'h265':
        return 'H.265';
      case 'av1':
        return 'AV1';
      default:
        return codec.toUpperCase();
    }
  }
}
```

**使用示例**：
```dart
// lib/pages/player_page.dart
class _PlayerPageState extends State<PlayerPage> {
  late BetterPlayerService _playerService;

  @override
  void initState() {
    super.initState();
    _playerService = BetterPlayerService();
    _initializePlayer();
  }

  Future<void> _initializePlayer() async {
    await _playerService.initializePlayer(widget.video);
    setState(() {});
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(title: Text(widget.video.title)),
      body: Column(
        children: [
          // 播放器
          AspectRatio(
            aspectRatio: 16 / 9,
            child: BetterPlayer(
              controller: _playerService.controller,
            ),
          ),

          // 自定义控制栏（可选）
          PlayerControls(
            controller: _playerService.controller,
            onQualityChanged: (quality) {
              // 切换画质
              _playerService.controller.setVideoQuality(quality);
            },
            onSpeedChanged: (speed) {
              // 切换播放速度
              _playerService.controller.setSpeed(speed);
            },
          ),
        ],
      ),
    );
  }

  @override
  void dispose() {
    _playerService.controller.dispose();
    super.dispose();
  }
}
```

#### 4.6 离线缓存（视频下载）

实现视频离线缓存功能，支持后台下载和断点续传：

**依赖配置**：
```yaml
dependencies:
  flutter_downloader: ^1.11.0
  workmanager: ^0.5.0
  path_provider: ^2.1.0
  permission_handler: ^11.0.0
```

**AndroidManifest.xml 添加下载服务**：
```xml
<provider
    android:name="vn.hunghd.flutterdownloader.DownloadedFileProvider"
    android:authorities="${applicationId}.flutter_downloader.provider"
    android:exported="false"
    android:grantUriPermissions="true">
    <meta-data
        android:name="android.support.FILE_PROVIDER_PATHS"
        android:resource="@xml/provider_paths" />
</provider>

<service
    android:name="vn.hunghd.flutterdownloader.DownloadTaskService"
    android:enabled="true"
    android:exported="false" />

<receiver
    android:name="vn.hunghd.flutterdownloader.DownloadReceiver"
    android:enabled="true">
    <intent-filter>
        <action android:name="android.intent.action.BOOT_COMPLETED" />
    </intent-filter>
</receiver>
```

**下载管理服务**：
```dart
// lib/services/download_service.dart
import 'dart:isolate';
import 'package:flutter_downloader/flutter_downloader.dart';
import 'package:path_provider/path_provider.dart';
import 'package:permission_handler/permission_handler.dart';

class DownloadService {
  static final DownloadService _instance = DownloadService._internal();
  factory DownloadService() => _instance;
  DownloadService._internal();

  List<DownloadTask> _downloadTasks = [];
  final StreamController<List<DownloadTask>> _tasksController =
      StreamController.broadcast();

  Stream<List<DownloadTask>> get tasksStream => _tasksController.stream;

  /// 初始化下载服务
  Future<void> initialize() async {
    await FlutterDownloader.initialize(
      debug: true,
      ignoreSsl: true,
    );

    // 监听下载状态
    FlutterDownloader.registerCallback(_downloadCallback);

    // 加载已有任务
    await _loadExistingTasks();
  }

  /// 请求存储权限
  Future<bool> _requestStoragePermission() async {
    if (Platform.isAndroid) {
      final status = await Permission.storage.request();
      return status.isGranted;
    }
    return true;
  }

  /// 下载视频
  Future<String?> downloadVideo(VideoInfo video) async {
    if (!await _requestStoragePermission()) {
      throw Exception('存储权限被拒绝');
    }

    final playData = await RustLib.getPlayUrl(
      avid: video.avid,
      cid: video.cid,
    );

    // 选择最高画质
    final bestVideo = playData.videoUrls
        .reduce((a, b) => a.bandwidth > b.bandwidth ? a : b);

    // 获取保存目录
    final saveDir = await _getDownloadDirectory();
    final fileName = _sanitizeFileName('${video.title}_${video.avid}.mp4');

    // 构建下载请求（带 Cookie）
    final cookies = await RustLib.loadCookies();
    final headers = {
      'Referer': 'https://www.bilibili.com',
      'User-Agent': 'Mozilla/5.0 (Linux; Android 12) ...',
      if (cookies != null) 'Cookie': cookies,
    };

    final taskId = await FlutterDownloader.enqueue(
      url: bestVideo.baseUrl,
      savedDir: saveDir.path,
      fileName: fileName,
      headers: headers,
      showNotification: true,
      openFileFromNotification: true,
      saveInPublicStorageDir: true,
    );

    // 保存任务信息
    final task = DownloadTask(
      taskId: taskId,
      video: video,
      status: DownloadTaskStatus.enqueued,
      progress: 0,
      savedPath: '${saveDir.path}/$fileName',
    );

    _downloadTasks.add(task);
    _tasksController.add(List.from(_downloadTasks));

    // 保存到数据库
    await _saveTaskToDatabase(task);

    return taskId;
  }

  /// 批量下载（播放列表）
  Future<void> downloadPlaylist(List<VideoInfo> videos) async {
    for (final video in videos) {
      try {
        await downloadVideo(video);
        // 避免并发过多，每下载一个等待一下
        await Future.delayed(Duration(milliseconds: 500));
      } catch (e) {
        print('下载失败: ${video.title}, 错误: $e');
      }
    }
  }

  /// 暂停下载
  Future<void> pauseDownload(String taskId) async {
    await FlutterDownloader.pause(taskId);
    _updateTaskStatus(taskId, DownloadTaskStatus.paused);
  }

  /// 恢复下载
  Future<void> resumeDownload(String taskId) async {
    await FlutterDownloader.resume(taskId);
    _updateTaskStatus(taskId, DownloadTaskStatus.running);
  }

  /// 取消下载
  Future<void> cancelDownload(String taskId) async {
    await FlutterDownloader.cancel(taskId: taskId);
    _downloadTasks.removeWhere((t) => t.taskId == taskId);
    _tasksController.add(List.from(_downloadTasks));
    await _removeTaskFromDatabase(taskId);
  }

  /// 删除已下载文件
  Future<void> deleteDownload(String taskId) async {
    final task = _downloadTasks.firstWhere((t) => t.taskId == taskId);
    final file = File(task.savedPath);
    if (await file.exists()) {
      await file.delete();
    }
    _downloadTasks.removeWhere((t) => t.taskId == taskId);
    _tasksController.add(List.from(_downloadTasks));
    await _removeTaskFromDatabase(taskId);
  }

  /// 下载回调
  static void _downloadCallback(
    String id,
    DownloadTaskStatus status,
    int progress,
  ) {
    final instance = DownloadService();
    instance._updateTaskStatus(id, status, progress);

    if (status == DownloadTaskStatus.complete) {
      print('下载完成: $id');
    } else if (status == DownloadTaskStatus.failed) {
      print('下载失败: $id');
    }
  }

  void _updateTaskStatus(
    String taskId,
    DownloadTaskStatus status, [
    int progress = 0,
  ]) {
    final index = _downloadTasks.indexWhere((t) => t.taskId == taskId);
    if (index != -1) {
      _downloadTasks[index] = _downloadTasks[index].copyWith(
        status: status,
        progress: progress,
      );
      _tasksController.add(List.from(_downloadTasks));
    }
  }

  /// 获取下载目录
  Future<Directory> _getDownloadDirectory() async {
    if (Platform.isAndroid) {
      // Android: 使用外部存储
      final directory = await getExternalStorageDirectory();
      final downloadDir = Directory('${directory!.path}/Bilibili');
      if (!await downloadDir.exists()) {
        await downloadDir.create(recursive: true);
      }
      return downloadDir;
    } else {
      // iOS: 使用应用文档目录
      final directory = await getApplicationDocumentsDirectory();
      final downloadDir = Directory('${directory.path}/downloads');
      if (!await downloadDir.exists()) {
        await downloadDir.create(recursive: true);
      }
      return downloadDir;
    }
  }

  /// 清理文件名
  String _sanitizeFileName(String name) {
    // 移除非法字符
    final illegalChars = RegExp(r'[<>:"/\\|?*]');
    return name.replaceAll(illegalChars, '_');
  }

  /// 加载已有任务
  Future<void> _loadExistingTasks() async {
    final tasks = await FlutterDownloader.loadTasks();
    if (tasks != null) {
      // 从数据库加载详细信息
      for (final task in tasks) {
        final videoInfo = await _loadVideoFromDatabase(task.taskId);
        if (videoInfo != null) {
          _downloadTasks.add(DownloadTask(
            taskId: task.taskId,
            video: videoInfo,
            status: task.status,
            progress: task.progress,
            savedPath: task.savedPath ?? '',
          ));
        }
      }
      _tasksController.add(List.from(_downloadTasks));
    }
  }

  /// 从数据库加载任务（简化版，实际应使用 sqflite）
  Future<void> _saveTaskToDatabase(DownloadTask task) async {
    // TODO: 使用 sqflite 或 hive 实现
    final prefs = await SharedPreferences.getInstance();
    final tasksJson = prefs.getString('download_tasks') ?? '[]';
    final tasksList = jsonDecode(tasksJson) as List;
    tasksList.add(task.toJson());
    await prefs.setString('download_tasks', jsonEncode(tasksList));
  }

  Future<void> _removeTaskFromDatabase(String taskId) async {
    final prefs = await SharedPreferences.getInstance();
    final tasksJson = prefs.getString('download_tasks') ?? '[]';
    final tasksList = jsonDecode(tasksJson) as List;
    tasksList.removeWhere((t) => t['taskId'] == taskId);
    await prefs.setString('download_tasks', jsonEncode(tasksList));
  }

  Future<VideoInfo?> _loadVideoFromDatabase(String taskId) async {
    // TODO: 从数据库加载
    return null;
  }

  /// 获取已下载的视频列表
  Future<List<DownloadTask>> getDownloadedVideos() async {
    return _downloadTasks
        .where((t) => t.status == DownloadTaskStatus.complete)
        .toList();
  }

  dispose() {
    _tasksController.close();
  }
}

/// 下载任务数据模型
class DownloadTask {
  final String taskId;
  final VideoInfo video;
  final DownloadTaskStatus status;
  final int progress;
  final String savedPath;

  DownloadTask({
    required this.taskId,
    required this.video,
    required this.status,
    required this.progress,
    required this.savedPath,
  });

  DownloadTask copyWith({
    DownloadTaskStatus? status,
    int? progress,
  }) {
    return DownloadTask(
      taskId: taskId,
      video: video,
      status: status ?? this.status,
      progress: progress ?? this.progress,
      savedPath: savedPath,
    );
  }

  Map<String, dynamic> toJson() {
    return {
      'taskId': taskId,
      'video': video.toJson(),
      'status': status.index,
      'progress': progress,
      'savedPath': savedPath,
    };
  }

  factory DownloadTask.fromJson(Map<String, dynamic> json) {
    return DownloadTask(
      taskId: json['taskId'],
      video: VideoInfo.fromJson(json['video']),
      status: DownloadTaskStatus.values[json['status']],
      progress: json['progress'],
      savedPath: json['savedPath'],
    );
  }
}
```

**下载页面 UI**：
```dart
// lib/pages/downloads_page.dart
class DownloadsPage extends StatefulWidget {
  @override
  _DownloadsPageState createState() => _DownloadsPageState();
}

class _DownloadsPageState extends State<DownloadsPage> {
  final DownloadService _downloadService = DownloadService();
  List<DownloadTask> _tasks = [];

  @override
  void initState() {
    super.initState();
    _downloadService.tasksStream.listen((tasks) {
      setState(() {
        _tasks = tasks;
      });
    });
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(
        title: Text('下载管理'),
        actions: [
          IconButton(
            icon: Icon(Icons.delete_outline),
            onPressed: () => _showClearCompletedDialog(),
          ),
        ],
      ),
      body: _tasks.isEmpty
          ? _buildEmptyView()
          : ListView.builder(
              itemCount: _tasks.length,
              itemBuilder: (context, index) {
                return _buildDownloadItem(_tasks[index]);
              },
            ),
    );
  }

  Widget _buildEmptyView() {
    return Center(
      child: Column(
        mainAxisAlignment: MainAxisAlignment.center,
        children: [
          Icon(Icons.download_outlined, size: 64, color: Colors.grey),
          SizedBox(height: 16),
          Text('暂无下载任务', style: TextStyle(color: Colors.grey)),
        ],
      ),
    );
  }

  Widget _buildDownloadItem(DownloadTask task) {
    final isComplete = task.status == DownloadTaskStatus.complete;
    final isRunning = task.status == DownloadTaskStatus.running;
    final isPaused = task.status == DownloadTaskStatus.paused;

    return Card(
      margin: EdgeInsets.symmetric(horizontal: 16, vertical: 8),
      child: Padding(
        padding: EdgeInsets.all(12),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            // 视频标题和封面
            Row(
              children: [
                ClipRRect(
                  borderRadius: BorderRadius.circular(8),
                  child: CachedNetworkImage(
                    imageUrl: task.video.cover,
                    width: 120,
                    height: 68,
                    fit: BoxFit.cover,
                  ),
                ),
                SizedBox(width: 12),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(
                        task.video.title,
                        maxLines: 2,
                        overflow: TextOverflow.ellipsis,
                        style: TextStyle(fontWeight: FontWeight.bold),
                      ),
                      SizedBox(height: 4),
                      Text(
                        _getStatusText(task),
                        style: TextStyle(
                          color: Colors.grey,
                          fontSize: 12,
                        ),
                      ),
                    ],
                  ),
                ),
              ],
            ),

            // 进度条
            if (isRunning || isPaused) ...[
              SizedBox(height: 12),
              LinearProgressIndicator(
                value: task.progress / 100,
                backgroundColor: Colors.grey[200],
              ),
              SizedBox(height: 4),
              Text(
                '${task.progress}%',
                style: TextStyle(fontSize: 12, color: Colors.grey),
              ),
            ],

            // 操作按钮
            SizedBox(height: 12),
            Row(
              mainAxisAlignment: MainAxisAlignment.end,
              children: [
                if (isRunning)
                  TextButton.icon(
                    icon: Icon(Icons.pause),
                    label: Text('暂停'),
                    onPressed: () => _downloadService.pauseDownload(task.taskId),
                  ),
                if (isPaused)
                  TextButton.icon(
                    icon: Icon(Icons.play_arrow),
                    label: Text('继续'),
                    onPressed: () =>
                        _downloadService.resumeDownload(task.taskId),
                  ),
                if (!isComplete)
                  TextButton.icon(
                    icon: Icon(Icons.cancel),
                    label: Text('取消'),
                    onPressed: () =>
                        _downloadService.cancelDownload(task.taskId),
                  ),
                if (isComplete)
                  TextButton.icon(
                    icon: Icon(Icons.play_circle_outline),
                    label: Text('播放'),
                    onPressed: () => _playDownloadedVideo(task),
                  ),
                IconButton(
                  icon: Icon(Icons.delete, color: Colors.red),
                  onPressed: () => _confirmDelete(task),
                ),
              ],
            ),
          ],
        ),
      ),
    );
  }

  String _getStatusText(DownloadTask task) {
    switch (task.status) {
      case DownloadTaskStatus.enqueued:
        return '等待中...';
      case DownloadTaskStatus.running:
        return '下载中... ${task.progress}%';
      case DownloadTaskStatus.paused:
        return '已暂停';
      case DownloadTaskStatus.complete:
        return '下载完成';
      case DownloadTaskStatus.failed:
        return '下载失败';
      case DownloadTaskStatus.canceled:
        return '已取消';
      default:
        return '';
    }
  }

  void _playDownloadedVideo(DownloadTask task) {
    Navigator.push(
      context,
      MaterialPageRoute(
        builder: (context) => PlayerPage(
          video: task.video,
          localPath: task.savedPath,
        ),
      ),
    );
  }

  void _confirmDelete(DownloadTask task) {
    showDialog(
      context: context,
      builder: (context) => AlertDialog(
        title: Text('确认删除'),
        content: Text('确定要删除这个视频吗？'),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(context),
            child: Text('取消'),
          ),
          TextButton(
            onPressed: () {
              _downloadService.deleteDownload(task.taskId);
              Navigator.pop(context);
            },
            child: Text('删除', style: TextStyle(color: Colors.red)),
          ),
        ],
      ),
    );
  }

  void _showClearCompletedDialog() {
    showDialog(
      context: context,
      builder: (context) => AlertDialog(
        title: Text('清理下载'),
        content: Text('清理所有已完成的下载任务？'),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(context),
            child: Text('取消'),
          ),
          TextButton(
            onPressed: () {
              // 清理已完成任务
              final completedTasks = _tasks
                  .where((t) => t.status == DownloadTaskStatus.complete);
              for (final task in completedTasks) {
                _downloadService.deleteDownload(task.taskId);
              }
              Navigator.pop(context);
            },
            child: Text('清理'),
          ),
        ],
      ),
    );
  }
}
```

**在播放页面支持本地文件**：
```dart
// 修改 PlayerPage 支持本地文件
class PlayerPage extends StatefulWidget {
  final VideoInfo video;
  final String? localPath; // 本地文件路径

  const PlayerPage({
    required this.video,
    this.localPath,
  });

  @override
  _PlayerPageState createState() => _PlayerPageState();
}

class _PlayerPageState extends State<PlayerPage> {
  late BetterPlayerService _playerService;

  @override
  void initState() {
    super.initState();
    _playerService = BetterPlayerService();

    if (widget.localPath != null) {
      // 播放本地文件
      _initializeLocalPlayer();
    } else {
      // 播放在线视频
      _initializePlayer();
    }
  }

  Future<void> _initializeLocalPlayer() async {
    await _playerService.initializeLocalPlayer(
      widget.video,
      widget.localPath!,
    );
    setState(() {});
  }

  // ... 其他代码
}
```

---

## 关键技术点

### 1. WBI 签名实现

参考 `selfani/src/wbi.rs`：

```rust
// 在 Rust 中实现
const MIXIN_KEY_ENC_TAB: [usize; 64] = [
    46, 47, 18, 2, 53, 8, 23, 32, 15, 50, 10, 31, 58, 3, 45, 35,
    27, 43, 5, 49, 33, 9, 42, 19, 29, 28, 14, 39, 12, 38, 41, 13,
    37, 48, 7, 16, 24, 55, 40, 61, 26, 17, 0, 1, 60, 51, 30, 4,
    22, 25, 54, 21, 56, 59, 6, 63, 57, 62, 11, 36, 20, 34, 44, 52,
];

pub fn get_mixin_key(img_key: &str, sub_key: &str) -> String {
    let combined = format!("{}{}", img_key, sub_key);
    let mut result = String::new();
    for &idx in &MIXIN_KEY_ENC_TAB {
        if let Some(ch) = combined.chars().nth(idx) {
            result.push(ch);
        }
    }
    result.chars().take(32).collect()
}
```

### 2. Cookie 持久化

```rust
// Android 平台使用应用私有目录
#[cfg(target_os = "android")]
fn get_app_dir() -> PathBuf {
    // 通过 JNI 获取 context.getFilesDir()
    // 或使用 flutter_rust_bridge 的 Dart 外部函数
}

pub fn save_cookies(store: &CookieStore) -> Result<()> {
    let path = get_app_dir().join("cookies.json");
    let file = File::create(path)?;
    let writer = BufWriter::new(file);
    cookie_store::serde::json::save(store, writer)
}
```

### 3. DASH 流处理

Bilibili 返回 DASH 格式的视频流，需要：

1. 解析 MPD 或直接使用 API 返回的音视频 URL
2. 使用支持 HLS/DASH 的播放器，或：
   - 在 Rust 中用 FFmpeg 转 HLS
   - 使用 `better_player` 支持 DASH

**推荐方案**：使用 `better_player` 支持直接播放 DASH：

```dart
BetterPlayer.network(
  widget.dashUrl,
  betterPlayerConfiguration: BetterPlayerConfiguration(
    aspectRatio: 16 / 9,
    allowedSkips: 100,
  ),
)
```

---

## 测试计划

### 单元测试

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_wbi_sign() {
        let result = sign_wbi(&client, &params).await;
        assert!(result.is_ok());
    }

    #[test]
    fn test_cookie_persistence() {
        let store = CookieStore::default();
        save_cookies(&store).unwrap();
        let loaded = load_cookies().unwrap();
        assert_eq!(store.iter_any().count(), loaded.iter_any().count());
    }
}
```

### 集成测试

```dart
testWidgets('Login flow test', (tester) async {
  // 测试登录流程
});

testWidgets('Video playback test', (tester) async {
  // 测试视频播放
});
```

---

## 部署流程

1. **构建 Rust 库**：
   ```bash
   cd rust_builder
   cargo build --release
   ```

2. **生成 Bridge 代码**：
   ```bash
   flutter_rust_bridge_codegen --rust-input rust/src/api/mod.rs --dart-output lib/src/rust
   ```

3. **构建 APK**：
   ```bash
   flutter build apk --release
   ```

4. **签名 APK**：
   ```bash
   jarsigner -keystore key.jks app-release-unsigned.apk alias_name
   zipalign -v 4 app-release-unsigned.apk app-release.apk
   ```

---

## 注意事项

1. **安全性**：
   - Cookie 敏感数据加密存储
   - 使用 Android Keystore 存储密钥

2. **性能优化**：
   - Rust 后端使用 `tokio` 异步运行时
   - 视频播放使用硬件解码
   - 大列表使用 `ListView.builder`

3. **兼容性**：
   - Android 5.0+ (minSdkVersion: 21)
   - 测试不同 Android 版本

4. **法律风险**：
   - 遵守 Bilibili API 使用条款
   - 仅供学习交流使用

---

## 项目结构

```
nerune/
├── android/                 # Android 原生代码
├── ios/                     # iOS 原生代码 (可选)
├── lib/                     # Flutter 代码
│   ├── main.dart
│   ├── pages/              # 页面
│   │   ├── login_page.dart
│   │   ├── home_page.dart
│   │   ├── player_page.dart
│   │   └── settings_page.dart
│   ├── providers/          # 状态管理
│   │   ├── auth_provider.dart
│   │   ├── video_provider.dart
│   │   └── playlist_provider.dart
│   ├── widgets/            # 自定义组件
│   └── utils/              # 工具类
├── rust/                   # Rust 后端
│   ├── src/
│   │   ├── api/
│   │   │   ├── mod.rs
│   │   │   ├── bilibili.rs    # Bilibili API
│   │   │   ├── auth.rs        # 登录鉴权
│   │   │   ├── video.rs       # 视频解析
│   │   │   └── storage.rs     # 存储
│   │   └── lib.rs
│   └── Cargo.toml
├── rust_builder/           # Flutter-Rust-Bridge
├── selfani/               # 参考实现
├── pubspec.yaml
└── plan.md               # 本文件
```

---

## 开发时间估算

| 阶段 | 任务 | 时间 |
|------|------|------|
| 阶段一 | Rust 后端开发 | 3-4 天 |
| 阶段二 | Flutter UI 开发 | 4-5 天 |
| 阶段三 | Android 集成 | 2-3 天 |
| 阶段四 | 高级功能 | 3-4 天 |
| | 测试 & 优化 | 2-3 天 |
| **总计** | | **14-19 天** |

---

## 参考资料

- [flutter_rust_bridge](https://github.com/fzyzcjy/flutter_rust_bridge)
- [Bilibili API 文档](https://github.com/SocialSisterYi/bilibili-API-collect)
- [better_player](https://pub.dev/packages/better_player)
- [mobile_scanner](https://pub.dev/packages/mobile_scanner)

---

**最后更新**：2025-01-18
