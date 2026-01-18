import 'dart:async';
import 'dart:io';
import 'package:audio_service/audio_service.dart';
import 'package:audio_session/audio_session.dart';
import 'package:just_audio/just_audio.dart';
import 'package:path_provider/path_provider.dart';
import 'package:flutter_secure_storage/flutter_secure_storage.dart';
import 'package:rxdart/rxdart.dart';
import '../src/rust/api/bilibili.dart'; // Import the top-level functions

class NeruneAudioHandler extends BaseAudioHandler
    with QueueHandler, SeekHandler {
  final _player = AudioPlayer(
    audioLoadConfiguration: AudioLoadConfiguration(
      androidLoadControl: AndroidLoadControl(
        minBufferDuration: const Duration(seconds: 10),
        maxBufferDuration: const Duration(seconds: 50),
        bufferForPlaybackDuration: const Duration(seconds: 2),
        bufferForPlaybackAfterRebufferDuration: const Duration(seconds: 5),
        backBufferDuration: const Duration(seconds: 20),
      ),
      darwinLoadControl: DarwinLoadControl(
        preferredForwardBufferDuration: const Duration(seconds: 10),
      ),
    ),
  );
  final _storage = const FlutterSecureStorage();

  // Custom queue management
  final _playlist = <MediaItem>[];
  int _currentIndex = 0;

  // Current playback context
  List<AudioStreamDto> _currentStreams = [];
  int _preferredQualityIndex = 0;

  // Context Management (Video List)
  List<FavoriteResourceDto> _contextList = [];
  int _contextIndex = 0;
  bool _isLoadingNextVideo = false;

  // Streams for context
  final _contextListSubject = BehaviorSubject<List<FavoriteResourceDto>>.seeded(
    [],
  );
  final _contextIndexSubject = BehaviorSubject<int>.seeded(0);

  Stream<List<FavoriteResourceDto>> get contextListStream =>
      _contextListSubject.stream;
  Stream<int> get contextIndexStream => _contextIndexSubject.stream;

  Stream<Duration> get positionStream => _player.positionStream;
  Stream<Duration> get bufferedPositionStream => _player.bufferedPositionStream;
  Stream<Duration?> get durationStream => _player.durationStream;

  NeruneAudioHandler() {
    _init();
  }

  Future<void> _init() async {
    final session = await AudioSession.instance;
    await session.configure(const AudioSessionConfiguration.music());

    // Load preference
    final indexStr = await _storage.read(key: 'preferred_quality_index');
    if (indexStr != null) {
      _preferredQualityIndex = int.tryParse(indexStr) ?? 0;
    }

    // Broadcast playback state events
    _player.playbackEventStream.map(_transformEvent).pipe(playbackState);

    // Handle player completion (auto-advance)
    _player.processingStateStream.listen((state) {
      if (state == ProcessingState.completed) {
        skipToNext();
      }
    });

    // Handle errors
    _player.playerStateStream.listen(
      (state) {},
      onError: (Object e, StackTrace stackTrace) {
        print('A stream error occurred: $e');
      },
    );
  }

  PlaybackState _transformEvent(PlaybackEvent event) {
    return PlaybackState(
      controls: [
        MediaControl.skipToPrevious,
        if (_player.playing) MediaControl.pause else MediaControl.play,
        MediaControl.skipToNext,
        MediaControl.stop,
      ],
      systemActions: const {
        MediaAction.seek,
        MediaAction.seekForward,
        MediaAction.seekBackward,
      },
      androidCompactActionIndices: const [0, 1, 2],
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
      queueIndex: _currentIndex,
    );
  }

  @override
  Future<void> play() => _player.play();

  @override
  Future<void> pause() => _player.pause();

  @override
  Future<void> stop() => _player.stop();

  @override
  Future<void> seek(Duration position) => _player.seek(position);

  @override
  Future<void> skipToNext() async {
    if (_playlist.isEmpty) return;

    if (_currentIndex < _playlist.length - 1) {
      // Normal skip within the current video (playlist)
      _currentIndex++;
      await _playCurrent();
    } else {
      // End of current video, try to load next video from context
      if (_contextList.isNotEmpty) {
        await _loadNextContextVideo();
      } else {
        _currentIndex = 0; // Loop current playlist if no context
        await _playCurrent();
      }
    }
  }

  @override
  Future<void> skipToPrevious() async {
    if (_playlist.isEmpty) return;

    // Check if we are at the start of the current track
    // If we have played more than 3 sec, restart the track
    if (_player.position.inSeconds > 3) {
      seek(Duration.zero);
      return;
    }

    if (_currentIndex > 0) {
      _currentIndex--;
      await _playCurrent();
    } else {
      // Start of playlist, try to load previous video from context
      if (_contextList.isNotEmpty) {
        await _loadPreviousContextVideo();
      } else {
        _currentIndex = _playlist.length - 1;
        await _playCurrent();
      }
    }
  }

  @override
  Future<void> skipToQueueItem(int index) async {
    if (index < 0 || index >= _playlist.length) return;
    _currentIndex = index;
    await _playCurrent();
  }

  /// Sets the context (list of videos) and plays the video at [index].
  Future<void> playContext(
    List<FavoriteResourceDto> items,
    int index, {
    int initialPartIndex = 0,
  }) async {
    _contextList = items;
    _contextIndex = index;

    _contextListSubject.add(_contextList);

    if (_contextIndex < 0) _contextIndex = 0;
    if (_contextIndex >= _contextList.length) _contextIndex = 0;

    await _loadAndPlayVideo(_contextIndex, initialPartIndex: initialPartIndex);
  }

  Future<void> _loadNextContextVideo() async {
    if (_isLoadingNextVideo) return;
    if (_contextList.isEmpty) return;

    int nextIndex = _contextIndex + 1;
    if (nextIndex >= _contextList.length) nextIndex = 0; // Loop context

    await _loadAndPlayVideo(nextIndex);
  }

  Future<void> _loadPreviousContextVideo() async {
    if (_isLoadingNextVideo) return;
    if (_contextList.isEmpty) return;

    int prevIndex = _contextIndex - 1;
    if (prevIndex < 0) prevIndex = _contextList.length - 1;

    await _loadAndPlayVideo(prevIndex);
  }

  Future<void> _loadAndPlayVideo(int index, {int initialPartIndex = 0}) async {
    _isLoadingNextVideo = true;
    try {
      final video = _contextList[index];
      _contextIndex = index;
      _contextIndexSubject.add(_contextIndex);

      // Notify loading state? (Currently handled by audio_service standard states implicitly)

      print("Nerune: Loading video ${video.title} (${video.bvid})");

      List<VideoPageDto> pages = [];
      try {
        pages = await fetchVideoPages(videoId: video.bvid);
      } catch (e) {
        print("Nerune: Failed to fetch pages for ${video.bvid}: $e");
        // If we fail, try to fallback to single item using DTO info
        // or just skip to next
        _isLoadingNextVideo = false;
      }

      final List<MediaItem> newItems = [];
      if (pages.length > 1) {
        for (final page in pages) {
          newItems.add(
            MediaItem(
              id: '${video.bvid}|${page.cid}',
              title: '${video.title} - ${page.part_}',
              artist: video.author,
              album: video.title, // Grouping info
              artUri: Uri.parse(video.cover),
              duration: Duration(seconds: page.duration.toInt()),
              extras: {'bvid': video.bvid, 'cid': page.cid.toString()},
            ),
          );
        }
      } else {
        // Single page or failed fetch (fallback)
        if (pages.isNotEmpty) {
          final page = pages.first;
          newItems.add(
            MediaItem(
              id: '${video.bvid}|${page.cid}',
              title: video.title,
              artist: video.author,
              album: video.title,
              artUri: Uri.parse(video.cover),
              duration: Duration(seconds: page.duration.toInt()),
              extras: {'bvid': video.bvid, 'cid': page.cid.toString()},
            ),
          );
        } else {
          newItems.add(
            MediaItem(
              id: video.bvid,
              title: video.title,
              artist: video.author,
              album: video.title,
              artUri: Uri.parse(video.cover),
              duration: Duration(seconds: video.duration.toInt()),
              extras: {'bvid': video.bvid},
            ),
          );
        }
      }

      // Ensure initialPartIndex is valid
      int playIndex = initialPartIndex;
      if (playIndex < 0 || playIndex >= newItems.length) {
        playIndex = 0;
      }

      await setPlaylist(newItems, initialIndex: playIndex);
    } catch (e) {
      print("Nerune: Error loading video context: $e");
    } finally {
      _isLoadingNextVideo = false;
    }
  }

  /// Replaces the current queue and plays the item at [index].
  Future<void> setPlaylist(
    List<MediaItem> items, {
    int initialIndex = 0,
  }) async {
    _playlist.clear();
    _playlist.addAll(items);

    // Update the system queue
    queue.add(List.from(_playlist));

    _currentIndex = initialIndex;
    if (_currentIndex >= _playlist.length) _currentIndex = 0;

    await _playCurrent();
  }

  /// Appends items to the queue
  Future<void> addQueueItems(List<MediaItem> items) async {
    _playlist.addAll(items);
    queue.add(List.from(_playlist));
  }

  @override
  Future<dynamic> customAction(
    String name, [
    Map<String, dynamic>? extras,
  ]) async {
    if (name == 'setQuality') {
      final index = extras?['index'] as int?;
      if (index != null && _currentStreams.isNotEmpty) {
        _preferredQualityIndex = index;
        await _storage.write(
          key: 'preferred_quality_index',
          value: index.toString(),
        );

        // Switch stream
        final position = _player.position;
        final playing = _player.playing;
        await _playStreamAtIndex(
          index,
          startPosition: position,
          autoPlay: playing,
        );
      }
    }
    return super.customAction(name, extras);
  }

  Future<void> _playCurrent() async {
    if (_playlist.isEmpty) return;
    final item = _playlist[_currentIndex];

    // Update system media item
    mediaItem.add(item);

    try {
      // Extract bvid and cid from MediaItem
      // Format: id = "bvid|cid" or just "bvid"
      final parts = item.id.split('|');
      final bvid = parts[0];

      // If cid is provided, use it directly; otherwise fetch pages
      BigInt? cid;
      if (parts.length > 1) {
        cid = BigInt.tryParse(parts[1]);
      }

      print("🎵 正在播放: $bvid${cid != null ? ' (cid=$cid)' : ''}");

      // Fetch all available audio streams
      _currentStreams = await fetchAudioStreams(videoId: bvid, cid: cid);

      if (_currentStreams.isEmpty) {
        print("❌ 没有可用的音频流");
        skipToNext();
        return;
      }

      // Determine index based on preference
      int indexToPlay = _preferredQualityIndex;
      if (indexToPlay >= _currentStreams.length) {
        indexToPlay = 0; // Fallback to best available
      }

      await _playStreamAtIndex(indexToPlay, item: item, autoPlay: true);
    } catch (e, stackTrace) {
      print("获取音频流失败: $e");
      print("堆栈跟踪: $stackTrace");
      // Skip to next if error occurs
      skipToNext();
    }
  }

  Future<void> _playStreamAtIndex(
    int index, {
    MediaItem? item,
    Duration? startPosition,
    bool autoPlay = false,
  }) async {
    if (index < 0 || index >= _currentStreams.length) return;

    final stream = _currentStreams[index];
    final currentItem = item ?? mediaItem.value;
    if (currentItem == null) return;

    print("🎵 切换音频流: 音质=${stream.codecs}, 带宽=${stream.bandwidth}");

    // Update MediaItem extras
    final qualityList = _currentStreams.asMap().entries.map((e) {
      final s = e.value;
      return {
        'index': e.key,
        'label':
            '${s.codecs} ${(s.bandwidth / BigInt.from(1000)).toStringAsFixed(0)}k',
        'selected': e.key == index,
      };
    }).toList();

    final newItem = currentItem.copyWith(
      extras: {
        ...?currentItem.extras,
        'quality_list': qualityList,
        'current_quality_index': index,
        'current_quality_label':
            '${stream.codecs} ${(stream.bandwidth / BigInt.from(1000)).toStringAsFixed(0)}k',
      },
    );
    mediaItem.add(newItem);

    final url = stream.baseUrl;
    final cid = currentItem.id.contains('|')
        ? currentItem.id.split('|')[1]
        : null;
    final bvid = currentItem.id.split('|')[0];

    // Cache key includes quality index to avoid conflict
    final cacheDir = await getTemporaryDirectory();
    final cacheKey = cid != null ? '${bvid}_${cid}_q$index' : '${bvid}_q$index';
    final cachePath = '${cacheDir.path}/audio_cache/$cacheKey.mp3';

    // Ensure cache directory exists
    final cacheDirFile = Directory('${cacheDir.path}/audio_cache');
    if (!await cacheDirFile.exists()) {
      await cacheDirFile.create(recursive: true);
    }

    // Create AudioSource with caching and proper headers
    final source = LockCachingAudioSource(
      Uri.parse(url),
      cacheFile: File(cachePath),
      tag: newItem, // Store the metadata
      headers: {
        'Referer': 'https://www.bilibili.com',
        'Origin': 'https://www.bilibili.com',
        'User-Agent':
            'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36',
      },
    );

    await _player.setAudioSource(source, initialPosition: startPosition);
    if (autoPlay) {
      _player.play();
    }
  }
}
