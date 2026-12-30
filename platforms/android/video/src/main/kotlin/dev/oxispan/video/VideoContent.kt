package dev.oxispan.video

import android.content.Context
import android.net.Uri
import android.util.Log
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.Player as Media3Player
import androidx.media3.common.util.ExperimentalApi
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.ui.compose.material3.Player
import dev.oxispan.Module
import dev.oxispan.Registry
import dev.oxispan.Source
import dev.oxispan.Unavailable
import dev.oxispan.VideoProps
import dev.oxispan.ViewContent

/** Registers the Media3 Compose video view. */
object VideoViews : Module {
    override fun register(registry: Registry) {
        registry.registerVideo { VideoContent(it) }
    }
}

/**
 * One ExoPlayer per node, kept through composition changes and turns and released with the node.
 * Media3's Material `Player` draws the video and its own controls, slider, times and error text.
 * `Played` is sent only for the user's own play and pause: what the renderer pauses and what
 * ExoPlayer pauses for audio focus or a noisy output is never reported.
 */
private class VideoContent(private val video: VideoProps) : ViewContent {
    private var player by mutableStateOf<ExoPlayer?>(null)
    private var missing by mutableStateOf(false)
    private var hasMedia by mutableStateOf(false)
    private var context: Context? = null
    private var appliedSource: Source? = null
    private var applied = false
    private var paused = true
    private var suppress = false
    private var released = false

    private val listener = object : Media3Player.Listener {
        override fun onPlayWhenReadyChanged(playWhenReady: Boolean, reason: Int) {
            if (reason == Media3Player.PLAY_WHEN_READY_CHANGE_REASON_USER_REQUEST && !suppress) report(playWhenReady)
        }

        override fun onPlaybackStateChanged(playbackState: Int) {
            if (!suppress && playbackState == Media3Player.STATE_ENDED) report(false)
        }
    }

    @androidx.annotation.OptIn(ExperimentalApi::class)
    @Composable
    override fun Content(modifier: Modifier, padding: PaddingValues) {
        val source = video.source
        val description = video.description
        val playing = video.playing
        val appContext = LocalContext.current.applicationContext
        context = appContext
        LaunchedEffect(appContext, source, playing) {
            if (released || paused) return@LaunchedEffect
            apply(appContext, source, playing)
        }
        Box(modifier.fillMaxSize().padding(padding).semantics { contentDescription = description }) {
            if (missing) {
                Unavailable(stringResource(R.string.oxispan_video_unavailable), modifier = Modifier.fillMaxSize())
            } else if (hasMedia) {
                player?.let { Player(player = it, modifier = Modifier.fillMaxSize(), showControls = true) }
            }
        }
    }

    private fun apply(context: Context, source: Source?, playing: Boolean) {
        val p = ensurePlayer(context)
        if (!applied || appliedSource != source) {
            setSource(context, p, source)
        } else if (hasMedia && p.playbackState == Media3Player.STATE_IDLE) {
            // Stopped by `pause`, or by an error that may have passed: it is where it was.
            p.prepare()
        }
        applyPlayback(p, playing)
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

    private fun setSource(context: Context, player: ExoPlayer, source: Source?) {
        appliedSource = source
        applied = true
        val uri = when (source) {
            null -> null
            is Source.Url -> Uri.parse(source.address)
            is Source.Asset -> {
                val id = context.resources.getIdentifier(source.name, "raw", context.packageName)
                if (id == 0) {
                    Log.w("Oxispan", "video asset ${source.name} is not in res/raw")
                    null
                } else {
                    Uri.parse("android.resource://${context.packageName}/$id")
                }
            }
        }
        missing = source is Source.Asset && uri == null
        hasMedia = uri != null
        suppressed {
            player.stop()
            player.clearMediaItems()
            if (uri != null) {
                player.setMediaItem(MediaItem.fromUri(uri))
                player.prepare()
            }
        }
    }

    private fun applyPlayback(player: ExoPlayer, playing: Boolean) {
        if (!hasMedia) {
            if (player.playWhenReady) suppressed { player.pause() }
            return
        }
        if (playing) {
            if (player.playbackState == Media3Player.STATE_ENDED) player.seekTo(0)
            if (!player.playWhenReady) suppressed { player.play() }
        } else if (player.playWhenReady) {
            suppressed { player.pause() }
        }
    }

    private fun report(playing: Boolean) {
        if (video.playing != playing) video.played(playing)
    }

    private inline fun suppressed(action: () -> Unit) {
        suppress = true
        try {
            action()
        } finally {
            suppress = false
        }
    }

    override fun pause() {
        if (paused) return
        paused = true
        // Stopping frees the decoder and keeps the media and the position.
        player?.let {
            suppressed {
                it.pause()
                it.stop()
            }
        }
    }

    override fun resume() {
        if (released || !paused) return
        paused = false
        val context = context ?: return
        apply(context, video.source, video.playing)
    }

    override fun release() {
        if (released) return
        released = true
        player?.removeListener(listener)
        player?.release()
        player = null
    }
}
