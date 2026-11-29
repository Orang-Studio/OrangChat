package lt.oranges.orangchat.util

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Test
import java.io.File

class LocaleResolutionTest {
    @Test
    fun regionalEnglishLocalesResolveToStandardEnglishNotPirate() {
        val known = listOf("en", "lt", "es", "en-x-pirate", "en-x-lolcat")
        assertEquals("en", RemoteI18n.resolveSystemCode("en-LT", known))
        assertEquals("en", RemoteI18n.resolveSystemCode("en-GB", known))
        assertEquals("en", RemoteI18n.resolveSystemCode("en-AU", known))
        assertEquals("en", RemoteI18n.resolveSystemCode("en-US", known))
        assertEquals("en", RemoteI18n.resolveSystemCode("en", known))
        assertEquals("lt", RemoteI18n.resolveSystemCode("lt-LT", known))
    }

    @Test
    fun explicitPrivateUseTagStillMatchesWhenKnown() {
        val known = listOf("en", "en-x-pirate", "en-x-lolcat")
        assertEquals("en-x-pirate", RemoteI18n.resolveSystemCode("en-x-pirate", known))
        assertEquals("en-x-lolcat", RemoteI18n.resolveSystemCode("en-x-lolcat", known))
    }

    @Test
    fun androidResDirHasNoPrivateUseEnglishFallbackDirectories() {
        val resDir = File("src/main/res")
        if (resDir.isDirectory) {
            val dirs = resDir.listFiles()?.map { it.name }.orEmpty()
            assertFalse("values-b+en+x+pirate must not be in res/", "values-b+en+x+pirate" in dirs)
            assertFalse("values-b+en+x+lolcat must not be in res/", "values-b+en+x+lolcat" in dirs)
        }
    }
}