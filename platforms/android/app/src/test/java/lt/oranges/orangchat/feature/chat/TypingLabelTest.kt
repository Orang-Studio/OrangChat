package lt.oranges.orangchat.feature.chat

import org.junit.Assert.assertEquals
import org.junit.Test

class TypingLabelTest {
    @Test
    fun groupsTypersByPhrase() {
        assertEquals("", typingLabel(emptyList()))
        assertEquals("A is typing…", typingLabel(listOf("A" to null)))
        assertEquals("A is using the keyboard…", typingLabel(listOf("A" to "is using the keyboard")))
        assertEquals("A and B are typing…", typingLabel(listOf("A" to null, "B" to null)))
        assertEquals(
            "A is using the keyboard and B is typing…",
            typingLabel(listOf("A" to "is using the keyboard", "B" to null)),
        )
        assertEquals("A and B zooms…", typingLabel(listOf("A" to "zooms...", "B" to "zooms")))
    }
}