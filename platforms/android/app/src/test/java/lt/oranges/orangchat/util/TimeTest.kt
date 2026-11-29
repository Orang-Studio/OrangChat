package lt.oranges.orangchat.util

import java.time.Instant
import java.time.ZoneOffset
import org.junit.Assert.assertEquals
import org.junit.Test

class TimeTest {
    private val now = Instant.parse("2026-09-16T12:00:00Z").toEpochMilli()

    @Test
    fun `today shows only hours and minutes`() {
        assertEquals("9:57", formatMessageTime("2026-09-16T09:57:00Z", now, ZoneOffset.UTC))
    }

    @Test
    fun `yesterday uses a relative label`() {
        assertEquals(
            "Yesterday at 9:57",
            formatMessageTime("2026-09-15T09:57:00Z", now, ZoneOffset.UTC),
        )
    }

    @Test
    fun `older messages include the numeric date`() {
        assertEquals(
            "09/14/2026 6:16",
            formatMessageTime("2026-09-14T06:16:00Z", now, ZoneOffset.UTC),
        )
    }
}