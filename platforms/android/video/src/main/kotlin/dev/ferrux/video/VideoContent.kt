package dev.ferrux.video

import android.content.Context
import android.net.Uri
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.Player
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.ui.compose.ContentFrame
import androidx.media3.ui.compose.material3.buttons.PlayPauseButton
import dev.ferrux.Module
import dev.ferrux.Registry
import dev.ferrux.Source
import dev.ferrux.VideoProps
import dev.ferrux.ViewContent

/** Registers the Media3 Compose video view. */
object VideoViews : Module {
    override fun register(registry: Registry) {
        registry.registerVideo { VideoContent(it) }
    }
}

/**
 * One ExoPlayer per node, kept through composition changes and turns and released with the node.
 * `Played` is sent only for the user's own play and pause: what the renderer pauses and what
 * ExoPlayer pauses for audio focus or a noisy output is never reported.
 */
private class VideoContent(private val video: VideoProps) : ViewContent {
    private var player: ExoPlayer? by mutableStateOf(null)
    private var appliedSource: Source? = null
    private var sourceApplied = false
    private var active by mutableStateOf(true)
    private var suppress = false
    private var ended = false
    private var released = false
    private var hasSource by mutableStateOf(false)
    private var savedPosition = 0L
    private var stopped = false

    private val listener = object : Player.Listener {
        override fun onPlayWhenReadyChanged(playWhenReady: Boolean, reason: Int) {
            if (reason == Player.PLAY_WHEN_READY_CHANGE_REASON_USER_REQUEST && !suppress) report(playWhenReady)
        }

        override fun onPlaybackStateChanged(playbackState: Int) {
            if (suppress) return
            if (playbackState == Player.STATE_ENDED) {
                ended = true
                report(false)
            } else if (ended) {
                ended = false
                report(true)
            }
        }
    }

    @Composable
    override fun Content(modifier: Modifier, padding: PaddingValues) {
        val source = video.source
        val description = video.description
        val playing = video.playing
        val live = active
        val context = LocalContext.current.applicationContext
        LaunchedEffect(context, live, source, playing) {
            if (!live) {
                silence()
                return@LaunchedEffect
            }
            if (released) return@LaunchedEffect
            val p = ensurePlayer(context)
            if (!sourceApplied || appliedSource != source) {
                setSource(p, context, source)
            } else if (stopped) {
                stopped = false
                suppressed {
                    p.seekTo(savedPosition)
                    p.prepare()
                }
            }
            applyPlayback(p, playing)
        }
        if (!live || released) return
        Box(modifier.fillMaxSize().padding(padding).semantics { contentDescription = description }) {
            val p = player
            if (p != null && hasSource) {
                ContentFrame(player = p, modifier = Modifier.fillMaxSize())
                PlayPauseButton(player = p, modifier = Modifier.align(Alignment.Center))
            }
        }
    }

    private fun ensurePlayer(context: Context): ExoPlayer {
        player?.let { return it }
        val attributes = AudioAttributes.Builder()
            .setUsage(C.USAGE_MEDIA)
            .setContentType(C.AUDIO_CONTENT_TYPE_MOVIE)
            .build()
        val created = ExoPlayer.Builder(context)
            .setAudioAttributes(attributes, true)
            .setHandleAudioBecomingNoisy(true)
            .build()
        created.addListener(listener)
        player = created
        return created
    }

    private fun setSource(player: ExoPlayer, context: Context, source: Source?) {
        appliedSource = source
        sourceApplied = true
        hasSource = source != null
        savedPosition = 0L
        stopped = false
        suppressed {
            ended = false
            if (source == null) {
                player.stop()
                player.clearMediaItems()
            } else {
                player.setMediaItem(MediaItem.fromUri(mediaUri(context, source)))
                player.prepare()
            }
        }
    }

    private fun applyPlayback(player: ExoPlayer, playing: Boolean) {
        if (playing) {
            if (ended) {
                ended = false
                player.seekTo(0)
            }
            if (!player.playWhenReady) suppressed { player.play() }
        } else if (player.playWhenReady) {
            suppressed { player.pause() }
        }
    }

    private fun silence() {
        val p = player ?: return
        if (p.playbackState == Player.STATE_IDLE) return
        savedPosition = p.currentPosition
        suppressed {
            if (p.playWhenReady) p.pause()
            p.stop()
        }
        stopped = true
    }

    private inline fun suppressed(action: () -> Unit) {
        suppress = true
        try {
            action()
        } finally {
            suppress = false
        }
    }

    private fun report(playing: Boolean) {
        if (video.playing != playing) video.played(playing)
    }

    private fun mediaUri(context: Context, source: Source): Uri = when (source) {
        is Source.Asset -> {
            val id = context.resources.getIdentifier(source.name, "raw", context.packageName)
            if (id != 0) {
                Uri.parse("android.resource://${context.packageName}/$id")
            } else {
                Uri.parse("android.resource://${context.packageName}/raw/${source.name}")
            }
        }
        is Source.Url -> Uri.parse(source.address)
    }

    override fun pause() {
        if (!active) return
        active = false
        silence()
    }

    override fun resume() {
        if (released || active) return
        active = true
    }

    override fun release() {
        if (released) return
        released = true
        active = false
        player?.let { p ->
            suppressed {
                p.removeListener(listener)
                p.release()
            }
        }
        player = null
        appliedSource = null
        sourceApplied = false
        hasSource = false
        stopped = false
    }
}
