package dev.oxispan

import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.runtime.Composable
import androidx.compose.runtime.snapshots.Snapshot
import androidx.compose.ui.Modifier
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class ViewsTest {
    @Test
    fun videoSaysWhatTheUserDidAndKeepsIt() {
        val node = Node(1, Kind.Video, Props(title = "A clip", source = Source.Url("https://example.com/clip.mp4")))
        val reported = mutableListOf<Boolean>()
        val video = VideoProps(node) { reported += it }
        assertEquals(Source.Url("https://example.com/clip.mp4"), video.source)
        assertEquals("A clip", video.description)
        assertFalse(video.playing)

        video.played(true)
        assertTrue(video.playing)
        assertEquals(listOf(true), reported)
        assertEquals(true, node.props.playing)
    }

    @Test
    fun mapPinsAreKeyedByNodeAndAlwaysReported() {
        val tree = Tree({})
        tree.apply(
            Batch(
                1uL,
                listOf(
                    Op.Create(1, Kind.Map, Props(title = "Places")),
                    Op.Create(2, Kind.Pin, Props(title = "First", coordinate = Coordinate(45.0, 9.0), symbol = Symbol.Location)),
                    Op.Create(3, Kind.Pin, Props(title = "Second", coordinate = Coordinate(46.0, 10.0))),
                    Op.Place(0, 1, null),
                    Op.Place(1, 2, null),
                    Op.Place(1, 3, 2),
                ),
            ),
        )
        val node = tree.root.children.single()
        val chosen = mutableListOf<NodeId>()
        val map = MapProps(node) { chosen += it }
        assertEquals("Places", map.description)
        val pins = map.pins
        assertEquals(listOf("First", "Second"), pins.map(PinProps::title))
        assertEquals(listOf(Symbol.Location, null), pins.map(PinProps::symbol))
        assertEquals(Coordinate(45.0, 9.0), pins.first().coordinate)
        assertEquals(listOf(2, 3), pins.map(PinProps::key))

        pins[0].chosen()
        pins[0].chosen()
        assertEquals(listOf(2, 2), chosen)
        assertEquals(listOf("First", "Second"), map.pins.map(PinProps::title))
    }

    private class Probe : ViewContent {
        val calls = mutableListOf<String>()

        @Composable
        override fun Content(modifier: Modifier, padding: PaddingValues) {}

        override fun pause() { calls += "pause" }

        override fun resume() { calls += "resume" }

        override fun release() { calls += "release" }
    }

    @Test
    fun slotStartsAndPausesWithItsHolders() {
        val probe = Probe()
        val slot = ViewSlot(probe)
        slot.show()
        slot.hide()
        slot.show()
        assertEquals(listOf("resume", "pause", "resume"), probe.calls)
    }

    @Test
    fun forgottenSlotIsReleasedWhenItsLastHolderGoes() {
        val probe = Probe()
        val slot = ViewSlot(probe)
        slot.show()
        slot.forget()
        assertEquals(listOf("resume"), probe.calls)
        slot.hide()
        assertEquals(listOf("resume", "pause", "release"), probe.calls)
    }

    @Test
    fun forgottenSlotNobodyShowsIsReleasedAtOnce() {
        val probe = Probe()
        val slot = ViewSlot(probe)
        slot.forget()
        assertEquals(listOf("release"), probe.calls)
        assertTrue(slot.isReleased)
    }

    @Test
    fun releaseIsSnapshotState() {
        val slot = ViewSlot(Probe())
        val snapshot = Snapshot.takeMutableSnapshot()
        try {
            snapshot.enter { slot.release() }
            assertFalse(slot.isReleased)
            snapshot.apply()
        } finally {
            snapshot.dispose()
        }
        assertTrue(slot.isReleased)
    }
}
