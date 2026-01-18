import 'package:audio_service/audio_service.dart';
import 'package:cached_network_image/cached_network_image.dart';
import 'package:flutter/material.dart';
import 'package:provider/provider.dart';
import 'package:rxdart/rxdart.dart';
import 'package:nerune/src/rust/api/bilibili.dart';
import '../services/audio_handler.dart';
import 'dart:math';

class PlayerPage extends StatefulWidget {
  const PlayerPage({super.key});

  @override
  State<PlayerPage> createState() => _PlayerPageState();
}

class _PlayerPageState extends State<PlayerPage> {
  final DraggableScrollableController _sheetController = DraggableScrollableController();
  bool _isDragging = false;
  double _dragValue = 0.0;

  @override
  void dispose() {
    _sheetController.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final audioHandler = Provider.of<NeruneAudioHandler>(context, listen: false);

    return Scaffold(
      extendBodyBehindAppBar: true,
      appBar: AppBar(
        leading: IconButton(
          icon: const Icon(Icons.keyboard_arrow_down),
          onPressed: () => Navigator.of(context).pop(),
        ),
        title: const SizedBox.shrink(),
        backgroundColor: Colors.transparent,
        elevation: 0,
      ),
      body: Stack(
        children: [
          // Main Player Content
          Positioned.fill(
            child: GestureDetector(
              onTap: () {
                // Minimize sheet if it's expanded
                if (_sheetController.isAttached && _sheetController.size > 0.13) {
                  _sheetController.animateTo(
                    0.12,
                    duration: const Duration(milliseconds: 300),
                    curve: Curves.fastOutSlowIn,
                  );
                }
              },
              behavior: HitTestBehavior.translucent,
              child: Padding(
                padding: const EdgeInsets.only(bottom: 80), // Space for sheet handle/playlist hint
                child: _buildPlayerContent(context, audioHandler),
              ),
            ),
          ),
          
          // Draggable Playlist Sheet
          DraggableScrollableSheet(
            controller: _sheetController,
            initialChildSize: 0.12,
            minChildSize: 0.12,
            maxChildSize: 0.75,
            snap: true,
            builder: (context, scrollController) {
              return _buildPlaylistSheet(context, scrollController, audioHandler);
            },
          ),
        ],
      ),
    );
  }

  Widget _buildPlayerContent(BuildContext context, NeruneAudioHandler audioHandler) {
    return StreamBuilder<MediaItem?>(
        stream: audioHandler.mediaItem,
        builder: (context, snapshot) {
          final mediaItem = snapshot.data;
          if (mediaItem == null) return const SizedBox.shrink();

          return Column(
            children: [
              const SizedBox(height: 100), // Top spacing for AppBar
              
              // Artwork
              Expanded(
                child: Center(
                  child: Hero(
                    tag: 'album_art_${mediaItem.id}',
                    child: Padding(
                      padding: const EdgeInsets.all(32.0),
                      child: Container(
                        decoration: BoxDecoration(
                          borderRadius: BorderRadius.circular(24), // Softer corners
                          boxShadow: [
                            BoxShadow(
                              color: Colors.black.withOpacity(0.15),
                              blurRadius: 24,
                              offset: const Offset(0, 12),
                            ),
                          ],
                        ),
                        child: ClipRRect(
                          borderRadius: BorderRadius.circular(24),
                          child: AspectRatio(
                            aspectRatio: 1,
                            child: mediaItem.artUri != null
                                ? CachedNetworkImage(
                                    imageUrl: mediaItem.artUri.toString(),
                                    fit: BoxFit.cover,
                                    placeholder: (_, _) => Container(color: Colors.grey[200]),
                                    errorWidget: (_, _, _) =>
                                        const Icon(Icons.music_note, size: 80),
                                  )
                                : ColoredBox(
                                    color: Colors.grey[300]!,
                                    child: const Icon(Icons.music_note, size: 80),
                                  ),
                          ),
                        ),
                      ),
                    ),
                  ),
                ),
              ),

              // Metadata
              Padding(
                padding: const EdgeInsets.symmetric(horizontal: 32.0),
                child: Column(
                  children: [
                    Text(
                      mediaItem.title,
                      style: Theme.of(context).textTheme.titleLarge
                          ?.copyWith(fontWeight: FontWeight.bold, fontSize: 24),
                      textAlign: TextAlign.center,
                      maxLines: 2,
                      overflow: TextOverflow.ellipsis,
                    ),
                    const SizedBox(height: 8),
                    if (mediaItem.artist != null)
                      Text(
                        mediaItem.artist!,
                        style: Theme.of(context).textTheme.titleMedium
                            ?.copyWith(
                              color: Theme.of(context).colorScheme.secondary,
                              fontSize: 18,
                            ),
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                      ),
                    
                    const SizedBox(height: 16),
                    if (mediaItem.extras?['current_quality_label'] != null)
                      GestureDetector(
                        onTap: () => _showQualityPicker(context, audioHandler, mediaItem),
                        child: Container(
                          padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 6),
                          decoration: BoxDecoration(
                            color: Theme.of(context).colorScheme.surfaceContainerHighest,
                            borderRadius: BorderRadius.circular(16),
                          ),
                          child: Row(
                            mainAxisSize: MainAxisSize.min,
                            children: [
                              Icon(Icons.high_quality_rounded, size: 16, color: Theme.of(context).colorScheme.onSurfaceVariant),
                              const SizedBox(width: 6),
                              Text(
                                mediaItem.extras!['current_quality_label'].toString(),
                                style: Theme.of(context).textTheme.labelMedium?.copyWith(
                                  color: Theme.of(context).colorScheme.onSurfaceVariant,
                                  fontWeight: FontWeight.w600,
                                ),
                              ),
                            ],
                          ),
                        ),
                      ),
                  ],
                ),
              ),

              const SizedBox(height: 32),

              // Progress Bar
              StreamBuilder<PositionData>(
                stream: Rx.combineLatest3<Duration, Duration, Duration?, PositionData>(
                  audioHandler.positionStream,
                  audioHandler.bufferedPositionStream,
                  audioHandler.durationStream,
                  (position, bufferedPosition, duration) => 
                      PositionData(position, bufferedPosition, duration ?? Duration.zero),
                ),
                builder: (context, snapshot) {
                  final posData = snapshot.data ?? PositionData(Duration.zero, Duration.zero, Duration.zero);
                  final position = posData.position;
                  final bufferedPosition = posData.bufferedPosition;
                  final duration = mediaItem.duration ?? posData.duration;
                  
                  final maxDuration = duration.inMilliseconds.toDouble() > 0
                      ? duration.inMilliseconds.toDouble()
                      : 1.0;
                  final sliderValue = _isDragging 
                      ? _dragValue 
                      : min(position.inMilliseconds.toDouble(), maxDuration);
                  final bufferedValue = min(bufferedPosition.inMilliseconds.toDouble(), maxDuration);

                  return Column(
                    children: [
                      SliderTheme(
                        data: SliderTheme.of(context).copyWith(
                          trackHeight: 4,
                          thumbShape: const RoundSliderThumbShape(enabledThumbRadius: 6),
                          activeTrackColor: Theme.of(context).colorScheme.primary,
                          inactiveTrackColor: Theme.of(context).colorScheme.primary.withOpacity(0.1),
                          thumbColor: Theme.of(context).colorScheme.primary,
                          overlayColor: Theme.of(context).colorScheme.primary.withOpacity(0.2),
                          secondaryActiveTrackColor: Colors.grey[400], // Buffer color
                        ),
                        child: Slider(
                          value: min(sliderValue, maxDuration),
                          secondaryTrackValue: bufferedValue,
                          max: maxDuration,
                          onChangeStart: (value) {
                            setState(() {
                              _isDragging = true;
                              _dragValue = value;
                            });
                          },
                          onChanged: (value) {
                            setState(() {
                              _dragValue = value;
                            });
                          },
                          onChangeEnd: (value) {
                            setState(() {
                              _isDragging = false;
                            });
                            audioHandler.seek(
                              Duration(milliseconds: value.toInt()),
                            );
                          },
                        ),
                      ),
                      Padding(
                        padding: const EdgeInsets.symmetric(horizontal: 24),
                        child: Row(
                          mainAxisAlignment: MainAxisAlignment.spaceBetween,
                          children: [
                            Text(
                              _formatDuration(_isDragging ? Duration(milliseconds: _dragValue.toInt()) : position),
                              style: Theme.of(context).textTheme.bodySmall?.copyWith(color: Colors.grey[600]),
                            ),
                            Text(
                              _formatDuration(duration),
                              style: Theme.of(context).textTheme.bodySmall?.copyWith(color: Colors.grey[600]),
                            ),
                          ],
                        ),
                      ),
                    ],
                  );
                },
              ),

              const SizedBox(height: 24),

              // Controls
              Row(
                mainAxisAlignment: MainAxisAlignment.center,
                children: [
                  IconButton(
                    iconSize: 36,
                    icon: const Icon(Icons.skip_previous_rounded),
                    onPressed: audioHandler.skipToPrevious,
                    color: Theme.of(context).colorScheme.onSurface,
                  ),
                  const SizedBox(width: 32),
                  StreamBuilder<PlaybackState>(
                    stream: audioHandler.playbackState,
                    builder: (context, snapshot) {
                      final playing = snapshot.data?.playing ?? false;
                      final processingState = snapshot.data?.processingState ?? AudioProcessingState.idle;
                      final bool isBuffering = processingState == AudioProcessingState.buffering || 
                                              processingState == AudioProcessingState.loading;

                      return Container(
                        width: 72,
                        height: 72,
                        decoration: BoxDecoration(
                          color: Theme.of(context).colorScheme.primaryContainer,
                          shape: BoxShape.circle,
                          boxShadow: [
                             BoxShadow(
                               color: Theme.of(context).colorScheme.primary.withOpacity(0.3),
                               blurRadius: 16,
                               offset: const Offset(0, 8),
                             )
                          ]
                        ),
                        child: IconButton(
                          iconSize: 36,
                          icon: isBuffering 
                              ? SizedBox(
                                  width: 24, 
                                  height: 24, 
                                  child: CircularProgressIndicator(
                                    strokeWidth: 3, 
                                    color: Theme.of(context).colorScheme.onPrimaryContainer
                                  )
                                )
                              : Icon(playing ? Icons.pause_rounded : Icons.play_arrow_rounded),
                          color: Theme.of(context).colorScheme.onPrimaryContainer,
                          onPressed: playing
                              ? audioHandler.pause
                              : audioHandler.play,
                        ),
                      );
                    },
                  ),
                  const SizedBox(width: 32),
                  IconButton(
                    iconSize: 36,
                    icon: const Icon(Icons.skip_next_rounded),
                    onPressed: audioHandler.skipToNext,
                    color: Theme.of(context).colorScheme.onSurface,
                  ),
                ],
              ),
              const SizedBox(height: 48),
            ],
          );
        },
      );
  }

  Widget _buildPlaylistSheet(
    BuildContext context,
    ScrollController scrollController,
    NeruneAudioHandler audioHandler,
  ) {
    return Container(
      clipBehavior: Clip.hardEdge,
      decoration: BoxDecoration(
        color: Theme.of(context).scaffoldBackgroundColor,
        borderRadius: const BorderRadius.vertical(top: Radius.circular(28)),
        boxShadow: [
          BoxShadow(
            color: Colors.black.withOpacity(0.12),
            blurRadius: 16,
            spreadRadius: 2,
            offset: const Offset(0, -4),
          ),
        ],
      ),
      child: StreamBuilder<QueueState>(
        stream: _queueStateStream(audioHandler),
        builder: (context, snapshot) {
          final queueState = snapshot.data;
          final queue = queueState?.queue ?? []; // Parts of CURRENT video
          final mediaItem = queueState?.mediaItem;
          final contextList = queueState?.contextList ?? [];
          final contextIndex = queueState?.contextIndex ?? 0;

          return CustomScrollView(
            controller: scrollController,
            slivers: [
              SliverPersistentHeader(
                delegate: _PlaylistHeaderDelegate(
                  context: context,
                  count: contextList.length,
                  currentIndex: contextIndex,
                ),
                pinned: true,
              ),
              if (contextList.isEmpty) 
                const SliverFillRemaining(
                  hasScrollBody: false,
                    child: Center(
                      child: Text("列表为空", style: TextStyle(color: Colors.grey)),
                    )
                )
              else 
                SliverList(
                  delegate: SliverChildBuilderDelegate(
                    (context, index) {
                      final video = contextList[index];
                      final isCurrentVideo = index == contextIndex;
                      final primaryColor = Theme.of(context).colorScheme.primary;
                      
                      // If this is the current video, show it expanded with parts (queue)
                      if (isCurrentVideo) {
                         return Column(
                           crossAxisAlignment: CrossAxisAlignment.stretch,
                           children: [
                             // Video Header (Highlighted)
                             Container(
                               color: primaryColor.withOpacity(0.05),
                               padding: const EdgeInsets.symmetric(horizontal: 20, vertical: 12),
                               child: Row(
                                 children: [
                                   Icon(Icons.play_circle_fill_rounded, color: primaryColor, size: 20),
                                   const SizedBox(width: 12),
                                   Expanded(
                                     child: Text(
                                       video.title,
                                       maxLines: 1,
                                       overflow: TextOverflow.ellipsis,
                                       style: TextStyle(
                                          fontWeight: FontWeight.bold,
                                          color: primaryColor,
                                       ),
                                     ),
                                   ),
                                 ],
                               ),
                             ),
                             // Parts List (The Queue)
                             if (queue.isNotEmpty)
                               ...queue.asMap().entries.map((entry) {
                                  final i = entry.key;
                                  final item = entry.value;
                                  final isPlayingPart = item.id == mediaItem?.id;
                                  
                                  return InkWell(
                                    onTap: () {
                                      audioHandler.skipToQueueItem(i);
                                    },
                                    child: Padding(
                                      padding: const EdgeInsets.fromLTRB(44, 10, 20, 10), // Indented
                                      child: Row(
                                        children: [
                                          SizedBox(
                                            width: 24,
                                            child: isPlayingPart 
                                              ? Icon(Icons.volume_up_rounded, size: 16, color: primaryColor)
                                              : Text("P${i+1}", 
                                                  style: TextStyle(fontSize: 11, color: Colors.grey[500], fontWeight: FontWeight.bold)),
                                          ),
                                          const SizedBox(width: 8),
                                          Expanded(
                                            child: Text(
                                              // Display part name nicely. 
                                              // Title format is usually "Title - Px: PartName" or similar
                                              // Just use title as is, or try to split if consistent
                                              item.title,
                                              maxLines: 1,
                                              overflow: TextOverflow.ellipsis,
                                              style: TextStyle(
                                                fontSize: 13,
                                                color: isPlayingPart ? primaryColor : Theme.of(context).textTheme.bodyMedium?.color,
                                                fontWeight: isPlayingPart ? FontWeight.w500 : FontWeight.normal
                                              ),
                                            ),
                                          ),
                                          Text(
                                            _formatDuration(item.duration),
                                             style: TextStyle(fontSize: 11, color: Colors.grey[500]),
                                          )
                                        ],
                                      ),
                                    ),
                                  );
                               })
                           ],
                         );
                      } else {
                        // Other videos (collapsed)
                        return InkWell(
                          onTap: () {
                             audioHandler.playContext(contextList, index);
                          },
                          child: Padding(
                            padding: const EdgeInsets.symmetric(horizontal: 20, vertical: 12),
                            child: Row(
                              children: [
                                SizedBox(
                                  width: 24,
                                  child: Text('${index + 1}', 
                                      style: TextStyle(
                                        color: Colors.grey[400],
                                        fontWeight: FontWeight.w500,
                                        fontSize: 13),
                                      textAlign: TextAlign.center,
                                    ),
                                ),
                                const SizedBox(width: 12),
                                Expanded(
                                  child: Column(
                                    crossAxisAlignment: CrossAxisAlignment.start,
                                    children: [
                                      Text(
                                        video.title,
                                        maxLines: 1,
                                        overflow: TextOverflow.ellipsis,
                                        style: const TextStyle(fontSize: 14),
                                      ),
                                      Text(
                                        video.author,
                                        maxLines: 1,
                                        overflow: TextOverflow.ellipsis,
                                        style: TextStyle(fontSize: 11, color: Colors.grey[600]),
                                      ),
                                    ],
                                  ),
                                ),
                              ],
                            ),
                          ),
                        );
                      }
                    },
                    childCount: contextList.length,
                  ),
                ),
                // Padding for bottom safety
                const SliverPadding(padding: EdgeInsets.only(bottom: 30)),
            ],
          );
        }
      ),
    );
  }

  String _formatDuration(Duration? duration) {
    if (duration == null) return '--:--';
    final minutes = duration.inMinutes;
    final seconds = duration.inSeconds % 60;
    return '$minutes:${seconds.toString().padLeft(2, '0')}';
  }

  void _showQualityPicker(BuildContext context, NeruneAudioHandler handler, MediaItem item) {
    showModalBottomSheet(
      context: context,
      backgroundColor: Theme.of(context).scaffoldBackgroundColor,
      shape: const RoundedRectangleBorder(borderRadius: BorderRadius.vertical(top: Radius.circular(24))),
      builder: (context) {
        final qualities = (item.extras?['quality_list'] as List?) ?? [];
        return SizedBox(
          height: 300, // Fixed height or max height constraint
          child: Column(
            children: [
               Padding(
                 padding: const EdgeInsets.symmetric(horizontal: 24, vertical: 20),
                 child: Row(
                   children: [
                     Text(
                       "选择音质",
                       style: Theme.of(context).textTheme.titleLarge?.copyWith(fontWeight: FontWeight.bold),
                     ),
                   ],
                 ),
               ),
               Expanded(
                 child: qualities.isEmpty 
                 ? const Center(child: Text("暂无可选音质"))
                 : SingleChildScrollView(
                    child: Column(
                      children: qualities.map((q) {
                          final isSelected = q['selected'] == true;
                          final color = Theme.of(context).colorScheme.primary;
                          return ListTile(
                            contentPadding: const EdgeInsets.symmetric(horizontal: 24),
                            title: Text(
                              q['label'].toString(),
                              style: TextStyle(
                                fontWeight: isSelected ? FontWeight.bold : FontWeight.normal,
                                color: isSelected ? color : null,
                              ),
                            ),
                            trailing: isSelected ? Icon(Icons.check_circle_rounded, color: color) : null,
                            onTap: () {
                                handler.customAction('setQuality', {'index': q['index']});
                                Navigator.pop(context);
                            },
                          );
                      }).toList(),
                    ),
                 ),
               ),
               const SizedBox(height: 12),
            ],
          ),
        );
      }
    );
  }

  Stream<QueueState> _queueStateStream(NeruneAudioHandler audioHandler) {
    return Rx.combineLatest4<List<MediaItem>, MediaItem?, List<FavoriteResourceDto>, int, QueueState>(
      audioHandler.queue,
      audioHandler.mediaItem,
      audioHandler.contextListStream,
      audioHandler.contextIndexStream,
      (queue, mediaItem, contextList, contextIndex) => QueueState(
         queue: queue, 
         mediaItem: mediaItem,
         contextList: contextList,
         contextIndex: contextIndex
      ),
    );
  }
}

class QueueState {
  final List<MediaItem> queue;
  final MediaItem? mediaItem;
  final List<FavoriteResourceDto> contextList;
  final int contextIndex;

  QueueState({
    required this.queue, 
    required this.mediaItem,
    required this.contextList,
    required this.contextIndex,
  });
}

class _PlaylistHeaderDelegate extends SliverPersistentHeaderDelegate {
  final BuildContext context;
  final int count;
  final int currentIndex;

  _PlaylistHeaderDelegate({
    required this.context,
    required this.count,
    required this.currentIndex,
  });

  @override
  Widget build(BuildContext context, double shrinkOffset, bool overlapsContent) {
    return Container(
      color: Theme.of(context).scaffoldBackgroundColor,
      child: Column(
        children: [
          const SizedBox(height: 12),
          Center(
            child: Container(
              width: 40,
              height: 5,
              decoration: BoxDecoration(
                color: Colors.grey[300],
                borderRadius: BorderRadius.circular(2.5),
              ),
            ),
          ),
          Padding(
            padding: const EdgeInsets.fromLTRB(24, 20, 24, 16),
            child: Row(
              children: [
                 Icon(Icons.queue_music_rounded, size: 22, color: Theme.of(context).colorScheme.primary),
                 const SizedBox(width: 12),
                 Text(
                   '播放列表',
                   style: Theme.of(context).textTheme.titleMedium?.copyWith(
                     fontWeight: FontWeight.bold,
                   ),
                 ),
                 const Spacer(),
                 Text(
                   "${currentIndex + 1}/$count",
                   style: TextStyle(color: Colors.grey[600], fontSize: 12)
                 ),
              ],
            ),
          ),
          const Divider(height: 1, thickness: 0.5),
        ],
      ),
    );
  }

  @override
  double get maxExtent => 78.0;

  @override
  double get minExtent => 78.0;

  @override
  bool shouldRebuild(covariant _PlaylistHeaderDelegate oldDelegate) {
    return oldDelegate.count != count || oldDelegate.currentIndex != currentIndex;
  }
}


class PositionData {
  final Duration position;
  final Duration bufferedPosition;
  final Duration duration;

  PositionData(this.position, this.bufferedPosition, this.duration);
}
