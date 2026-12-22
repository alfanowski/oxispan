package dev.ferrux

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class ViewsTest {
    @Test
    fun videoSaysWhatTheUserDidAndKeepsIt() {
        val node = Node(1, Kind.Video, Props(title = "A clip", source = Source.Url("https://example.com/clip.mp4")))
        val reported = mutableListOf<Boolean>()
        val video: VideoProps = VideoDescription(node) { reported += it }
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
                1,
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
        val map: MapProps = MapDescription(node) { chosen += it }
        assertEquals("Places", map.description)
        val pins = map.pins
        assertEquals(listOf("First", "Second"), pins.map(PinProps::title))
        assertEquals(listOf(Symbol.Location, null), pins.map(PinProps::symbol))
        assertEquals(Coordinate(45.0, 9.0), pins.first().coordinate)
        assertNotEquals(pins[0].key, pins[1].key)

        pins[0].chosen()
        pins[0].chosen()
        assertEquals(listOf(2, 2), chosen)
        assertEquals(listOf("First", "Second"), map.pins.map(PinProps::title))
    }
}
