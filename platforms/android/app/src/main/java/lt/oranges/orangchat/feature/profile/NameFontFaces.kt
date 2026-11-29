package lt.oranges.orangchat.feature.profile

import android.content.Context
import lt.oranges.orangchat.util.BACKEND_ORIGIN

data class NameFontFaces(val css: String, val urls: Set<String>)

private val FACE_BLOCK = Regex("""@font-face\s*\{[^}]*\}""")
private val FAMILY = Regex("""font-family:\s*"([^"]+)"""")
private val SRC_URL = Regex("""url\("(/fonts/[^"]+)"\)""")

private object FaceSheet {
    @Volatile
    private var byFamily: Map<String, NameFontFaces>? = null

    fun load(context: Context): Map<String, NameFontFaces> = byFamily ?: synchronized(this) {
        byFamily ?: parse(context).also { byFamily = it }
    }

    private fun parse(context: Context): Map<String, NameFontFaces> {
        val sheet = runCatching {
            context.assets.open("name-fonts.css").bufferedReader().use { it.readText() }
        }.getOrNull() ?: return emptyMap()

        val grouped = mutableMapOf<String, MutableList<String>>()
        for (match in FACE_BLOCK.findAll(sheet)) {
            val block = match.value
            val family = FAMILY.find(block)?.groupValues?.get(1) ?: continue
            grouped.getOrPut(family) { mutableListOf() } += block
        }
        return grouped.mapValues { (_, blocks) ->
            val urls = mutableSetOf<String>()
            val css = blocks.joinToString("\n") { block ->
                SRC_URL.replace(block) { m ->
                    val absolute = BACKEND_ORIGIN.trimEnd('/') + m.groupValues[1]
                    urls += absolute
                    """url("$absolute")"""
                }
            }
            NameFontFaces(css, urls)
        }
    }
}

fun nameFontFaces(context: Context, cssFamily: String): NameFontFaces? =
    FaceSheet.load(context)[cssFamily]