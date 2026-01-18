import 'package:audio_service/audio_service.dart';
import 'package:flutter/material.dart';
import 'package:provider/provider.dart';
import 'package:path_provider/path_provider.dart';
import 'package:cached_network_image/cached_network_image.dart';
import 'src/rust/frb_generated.dart';
import 'src/rust/api/bilibili.dart';
import 'providers/auth_provider.dart';
import 'pages/login_page.dart';
import 'services/audio_handler.dart';
import 'widgets/mini_player.dart';
import 'pages/player_page.dart';
import 'globals.dart';

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  print('Nerune: Flutter binding initialized');

  // 初始化 Rust bridge
  try {
    print('Nerune: Initializing RustLib...');
    await RustLib.init();
    print('Nerune: RustLib initialized');
  } catch (e) {
    print('Nerune: RustLib init error: $e');
  }

  // 设置存储路径
  try {
    print('Nerune: Setting up storage...');
    final appDir = await getApplicationDocumentsDirectory();
    print('Nerune: App dir: ${appDir.path}');
    await setupStorage(path: appDir.path);
    print('Nerune: Storage setup complete');
  } catch (e) {
    print('Nerune: Storage setup error: $e');
  }

  // Initialize Audio Service
  NeruneAudioHandler? audioHandler;
  try {
    print('Nerune: Initializing AudioService...');
    audioHandler = await AudioService.init(
      builder: () => NeruneAudioHandler(),
      config: const AudioServiceConfig(
        androidNotificationChannelId: 'com.nerune.app.channel.audio',
        androidNotificationChannelName: 'Nerune Audio',
        androidNotificationOngoing: true,
      ),
    );
    print('Nerune: AudioService initialized');
  } catch (e) {
    print('Nerune: AudioService init error (CRITICAL): $e');
    print('Nerune: App will continue without audio service');
    // 创建一个降级的 handler
    audioHandler = NeruneAudioHandler();
  }
  
  runApp(NeruneApp(audioHandler: audioHandler));
}

class NeruneApp extends StatelessWidget {
  final NeruneAudioHandler audioHandler;

  const NeruneApp({super.key, required this.audioHandler});

  @override
  Widget build(BuildContext context) {
    return MultiProvider(
      providers: [
        ChangeNotifierProvider(create: (_) => AuthProvider()),
        Provider<NeruneAudioHandler>(create: (_) => audioHandler),
        Provider<AudioHandler>.value(value: audioHandler),
      ],
      child: MaterialApp(
        navigatorKey: navigatorKey,
        title: 'Nerune',
        debugShowCheckedModeBanner: false,
        theme: ThemeData(
          colorScheme: ColorScheme.fromSeed(
            seedColor: Colors.pink,
            brightness: Brightness.light,
          ),
          useMaterial3: true,
        ),
        home: const SplashScreen(),
        onGenerateRoute: (settings) {
          switch (settings.name) {
            case '/login':
              return MaterialPageRoute(builder: (_) => const LoginPage());
            case '/home':
              return MaterialPageRoute(builder: (_) => const HomePage());
            case '/player':
              return PageRouteBuilder(
                pageBuilder: (_, _, _) => const PlayerPage(),
                transitionsBuilder: (_, animation, _, child) {
                  return FadeTransition(opacity: animation, child: child);
                },
              );
            default:
              return MaterialPageRoute(builder: (_) => const SplashScreen());
          }
        },
        builder: (context, child) {
          return Scaffold(
            resizeToAvoidBottomInset: false,
            body: Stack(
              children: [
                if (child != null) child,
                const Positioned(
                  left: 0,
                  right: 0,
                  bottom: 0,
                  child: MiniPlayer(),
                ),
              ],
            ),
          );
        },
      ),
    );
  }
}

/// 启动画面 - 自动导航到登录页或主页
class SplashScreen extends StatefulWidget {
  const SplashScreen({super.key});

  @override
  State<SplashScreen> createState() => _SplashScreenState();
}

class _SplashScreenState extends State<SplashScreen> {
  bool _hasNavigated = false;

  @override
  Widget build(BuildContext context) {
    return Consumer<AuthProvider>(
      builder: (context, auth, _) {
        // 只在初始化完成后导航，且只导航一次
        if (!_hasNavigated && auth.state != LoginState.initializing) {
          WidgetsBinding.instance.addPostFrameCallback((_) {
            if (!_hasNavigated) {
              _hasNavigated = true;
              if (auth.isLoggedIn) {
                Navigator.of(context).pushReplacementNamed('/home');
              } else {
                Navigator.of(context).pushReplacementNamed('/login');
              }
            }
          });
        }

        return Scaffold(
          backgroundColor: const Color(0xFFF6F8FA),
          body: Center(
            child: Column(
              mainAxisAlignment: MainAxisAlignment.center,
              children: [
                Container(
                  padding: const EdgeInsets.all(16),
                  decoration: BoxDecoration(
                    color: const Color(0xFFFB7299).withValues(alpha: 0.1),
                    shape: BoxShape.circle,
                  ),
                  child: const Icon(
                    Icons.tv,
                    size: 48,
                    color: Color(0xFFFB7299),
                  ),
                ),
                const SizedBox(height: 32),
                const CircularProgressIndicator(
                  valueColor: AlwaysStoppedAnimation<Color>(Color(0xFFFB7299)),
                ),
                const SizedBox(height: 24),
                Text(
                  auth.state == LoginState.initializing
                      ? '正在检查登录状态...'
                      : '正在启动...',
                  style: TextStyle(fontSize: 16, color: Colors.grey[600]),
                ),
              ],
            ),
          ),
        );
      },
    );
  }
}

/// 主页
class HomePage extends StatefulWidget {
  const HomePage({super.key});

  @override
  State<HomePage> createState() => _HomePageState();
}

class _HomePageState extends State<HomePage> {
  late Future<List<FavoriteResourceDto>> _musicFuture;

  @override
  void initState() {
    super.initState();
    _musicFuture = _loadMusic();
  }

  Future<List<FavoriteResourceDto>> _loadMusic() async {
    print('Nerune: _loadMusic start');
    try {
      // Check/Create music folder
      // Using default top-level functions from API import
      print('Nerune: getMusicFavoriteFolderId call');
      final folderId = await getMusicFavoriteFolderId();
      print('Nerune: getMusicFavoriteFolderId result: $folderId');

      if (folderId == BigInt.zero) {
        print('Nerune: Creating favorite folder...');
        await createFavoriteFolder(
          title: '歌曲',
          intro: null,
          privacy: 0,
          cover: null,
        );
        print('Nerune: Favorite folder created');
      }
      print('Nerune: getAllMusicResources call');
      final result = await getAllMusicResources();
      print('Nerune: getAllMusicResources result count: ${result.length}');
      return result;
    } catch (e, stack) {
      print('Nerune: _loadMusic error: $e');
      print(stack);
      rethrow;
    }
  }

  @override
  Widget build(BuildContext context) {
    // Getting the handler to set playlist
    final audioHandler = Provider.of<NeruneAudioHandler>(
      context,
      listen: false,
    );

    return Scaffold(
      appBar: AppBar(
        title: const Text(
          '我的音乐',
          style: TextStyle(fontWeight: FontWeight.bold),
        ),
        elevation: 0,
        scrolledUnderElevation: 0,
        actions: [
          IconButton(
            icon: const Icon(Icons.logout),
            onPressed: () {
              context.read<AuthProvider>().logout();
              Navigator.of(context).pushReplacementNamed('/login');
            },
          ),
        ],
      ),
      body: FutureBuilder<List<FavoriteResourceDto>>(
        future: _musicFuture,
        builder: (context, snapshot) {
          if (snapshot.connectionState == ConnectionState.waiting) {
            return const Center(child: CircularProgressIndicator());
          }
          if (snapshot.hasError) {
            return Center(
              child: Padding(
                padding: const EdgeInsets.all(16.0),
                child: Column(
                  mainAxisAlignment: MainAxisAlignment.center,
                  children: [
                    const Icon(Icons.error_outline, size: 48, color: Colors.grey),
                    const SizedBox(height: 16),
                    Text('加载失败: ${snapshot.error}', textAlign: TextAlign.center),
                    const SizedBox(height: 16),
                    FilledButton.icon(
                      onPressed: () {
                        setState(() {
                          _musicFuture = _loadMusic();
                        });
                      },
                      icon: const Icon(Icons.refresh),
                      label: const Text('重试'),
                    ),
                  ],
                ),
              ),
            );
          }
          final songs = snapshot.data ?? [];

          if (songs.isEmpty) {
            return const Center(
              child: Column(
                mainAxisSize: MainAxisSize.min,
                children: [
                  Icon(Icons.music_off, size: 64, color: Colors.grey),
                  SizedBox(height: 16),
                  Text('暂无歌曲', style: TextStyle(color: Colors.grey)),
                ],
              ),
            );
          }

          return ListView.builder(
            itemCount: songs.length,
            padding: const EdgeInsets.fromLTRB(16, 8, 16, 100), // Space for MiniPlayer
            itemBuilder: (context, index) {
              final song = songs[index];
              return _VideoCard(
                song: song, 
                onPlay: () {
                   audioHandler.playContext(songs, index);
                   Navigator.of(context).pushNamed('/player');
                },
                onPlayPart: (partIndex) {
                   audioHandler.playContext(songs, index, initialPartIndex: partIndex);
                   Navigator.of(context).pushNamed('/player');
                }
              );
            },
          );
        },
      ),
    );
  }
}

class _VideoCard extends StatefulWidget {
  final FavoriteResourceDto song;
  final VoidCallback onPlay;
  final Function(int partIndex)? onPlayPart;

  const _VideoCard({required this.song, required this.onPlay, this.onPlayPart});

  @override
  State<_VideoCard> createState() => _VideoCardState();
}

class _VideoCardState extends State<_VideoCard> with AutomaticKeepAliveClientMixin {
  bool _expanded = false;
  Future<List<VideoPageDto>>? _pagesFuture;

  @override
  bool get wantKeepAlive => true; // Keep state when scrolling

  void _toggleExpand() {
    setState(() {
      _expanded = !_expanded;
      if (_expanded && _pagesFuture == null) {
        // Load pages on first expand
        _pagesFuture = fetchVideoPages(videoId: widget.song.bvid);
      }
    });
  }

  @override
  Widget build(BuildContext context) {
    super.build(context);
    final theme = Theme.of(context);
    
    return Card(
      elevation: 0,
      color: theme.colorScheme.surfaceContainer,
      margin: const EdgeInsets.only(bottom: 12),
      clipBehavior: Clip.antiAlias,
      shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(16)),
      child: InkWell(
        onTap: widget.onPlay,
        child: Column(
          children: [
            // Main content
            Padding(
              padding: const EdgeInsets.all(12),
              child: Row(
                children: [
                  // Cover
                  Hero(
                    tag: 'album_art_${widget.song.bvid}',
                    child: Container(
                      width: 80,
                      height: 80,
                      decoration: BoxDecoration(
                        borderRadius: BorderRadius.circular(12),
                        image: DecorationImage(
                          image: CachedNetworkImageProvider(widget.song.cover),
                          fit: BoxFit.cover,
                        ),
                      ),
                      child: Container(
                        decoration: BoxDecoration(
                          borderRadius: BorderRadius.circular(12),
                          color: Colors.black12,
                        ),
                        child: const Icon(Icons.play_arrow_rounded, color: Colors.white, size: 32),
                      ),
                    ),
                  ),
                  const SizedBox(width: 16),
                  
                  // Text Info
                  Expanded(
                    child: Column(
                       crossAxisAlignment: CrossAxisAlignment.start,
                       children: [
                         Text(
                           widget.song.title,
                           maxLines: 2,
                           overflow: TextOverflow.ellipsis,
                           style: theme.textTheme.titleMedium?.copyWith(
                             fontWeight: FontWeight.bold,
                             height: 1.2,
                           ),
                         ),
                         const SizedBox(height: 6),
                         Row(
                           children: [
                             Icon(Icons.person_rounded, size: 14, color: theme.colorScheme.secondary),
                             const SizedBox(width: 4),
                             Expanded(
                               child: Text(
                                 widget.song.author,
                                 maxLines: 1,
                                 overflow: TextOverflow.ellipsis,
                                 style: theme.textTheme.bodySmall?.copyWith(
                                   color: theme.colorScheme.secondary,
                                 ),
                               ),
                             ),
                           ],
                         ),
                       ],
                    ),
                  ),
                  
                  // Expand Button
                  IconButton(
                    icon: Icon(
                      _expanded ? Icons.keyboard_arrow_up_rounded : Icons.keyboard_arrow_down_rounded,
                      color: theme.colorScheme.onSurfaceVariant,
                    ),
                    onPressed: _toggleExpand,
                  ),
                ],
              ),
            ),
            
            // Expanded Pages List
            AnimatedCrossFade(
              firstChild: const SizedBox(width: double.infinity),
              secondChild: _buildExpandedContent(theme),
              crossFadeState: _expanded ? CrossFadeState.showSecond : CrossFadeState.showFirst,
              duration: const Duration(milliseconds: 300),
            ),
          ],
        ),
      ),
    );
  }

  Widget _buildExpandedContent(ThemeData theme) {
    return Container(
      width: double.infinity,
      color: theme.colorScheme.surface.withOpacity(0.5),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          // Description section
          if (widget.song.intro.isNotEmpty) ...[
            const Divider(height: 1),
             Padding(
               padding: const EdgeInsets.all(16.0),
               child: Column(
                 crossAxisAlignment: CrossAxisAlignment.start,
                 children: [
                    Text("简介", style: theme.textTheme.labelMedium?.copyWith(color: theme.colorScheme.primary, fontWeight: FontWeight.bold)),
                    const SizedBox(height: 4),
                    Text(
                      widget.song.intro,
                      style: theme.textTheme.bodyMedium?.copyWith(color: theme.colorScheme.onSurfaceVariant),
                      maxLines: 3,
                      overflow: TextOverflow.ellipsis,
                    ),
                 ],
               ),
             ),
          ],
          
          const Divider(height: 1),
          // Pages list
          _buildPagesList(theme),
        ],
      ),
    );
  }

  Widget _buildPagesList(ThemeData theme) {
    return FutureBuilder<List<VideoPageDto>>(
      future: _pagesFuture,
      builder: (context, snapshot) {
        if (snapshot.connectionState == ConnectionState.waiting) {
          return const Padding(
            padding: EdgeInsets.all(24.0),
            child: Center(child: SizedBox(width: 24, height: 24, child: CircularProgressIndicator(strokeWidth: 2))),
          );
        }
        
        final pages = snapshot.data ?? [];
        if (snapshot.hasError || pages.isEmpty) {
           if (snapshot.hasError) {
             return Padding(
               padding: const EdgeInsets.all(16),
               child: Text("加载分P失败: ${snapshot.error}", style: TextStyle(color: theme.colorScheme.error)),
             );
           }
           return const SizedBox.shrink(); 
        }

        return Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Padding(
                padding: const EdgeInsets.fromLTRB(16, 12, 16, 4),
                child: Text(
                  "分P列表 (${pages.length})",
                  style: theme.textTheme.labelMedium?.copyWith(color: theme.colorScheme.primary, fontWeight: FontWeight.bold),
                ),
              ),
              ...pages.asMap().entries.map((entry) {
                  final index = entry.key;
                  final page = entry.value;
                  return InkWell(
                    onTap: () async {
                         if (widget.onPlayPart != null) {
                            widget.onPlayPart!(index);
                         } else {
                            widget.onPlay();
                         }
                    },
                    child: _buildPageTile(theme, page, index + 1),
                  );
              }),
              const SizedBox(height: 12),
            ],
          );
      },
    );
  }
  
  // Helper to build tile
  Widget _buildPageTile(ThemeData theme, VideoPageDto page, int index) {
     return Padding(
        padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 12),
        child: Row(
          children: [
            Text(
              "P$index",
              style: TextStyle(
                color: theme.colorScheme.onSurfaceVariant,
                fontSize: 12,
                fontWeight: FontWeight.bold,
              ),
            ),
            const SizedBox(width: 12),
            Expanded(
              child: Text(
                page.part_,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: theme.textTheme.bodyMedium,
              ),
            ),
            Text(
              _formatDuration(Duration(seconds: page.duration.toInt())),
              style: theme.textTheme.bodySmall,
            ),
          ],
        ),
     );
  }

  String _formatDuration(Duration duration) {
    final minutes = duration.inMinutes;
    final seconds = duration.inSeconds % 60;
    return '$minutes:${seconds.toString().padLeft(2, '0')}';
  }
}
