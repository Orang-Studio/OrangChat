package lt.oranges.orangchat.ui.theme

import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.googlefonts.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.googlefonts.GoogleFont
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.TextUnit
import lt.oranges.orangchat.R
import lt.oranges.orangchat.data.model.NameFont
import lt.oranges.orangchat.data.model.User
import lt.oranges.orangchat.feature.profile.LocalNameFonts

private val provider = GoogleFont.Provider(
    providerAuthority = "com.google.android.gms.fonts",
    providerPackage = "com.google.android.gms",
    certificates = R.array.com_google_android_gms_fonts_certs,
)

private val families = mutableMapOf<String, FontFamily>()

fun nameFontFamily(font: NameFont): FontFamily? {
    val family = font.androidFamily?.takeIf { it.isNotBlank() } ?: return null
    families[family]?.let { return it }
    return synchronized(families) {
        families.getOrPut(family) {
            val google = GoogleFont(family)
            FontFamily(
                buildList {
                    add(Font(googleFont = google, fontProvider = provider, weight = FontWeight.Normal))
                    if (font.bold) {
                        add(Font(googleFont = google, fontProvider = provider, weight = FontWeight.Bold))
                    }
                },
            )
        }
    }
}

fun nameColor(value: Int) = Color(0xFF000000.toInt() or (value and 0xFFFFFF))

@Composable
fun nameTextStyle(user: User?, base: TextStyle = LocalTextStyle.current): TextStyle {
    val catalog = LocalNameFonts.current
    val font = user?.nameFont?.let { catalog[it] }
    val color = user?.nameColor
    val end = user?.nameColorEnd
    return remember(base, color, end, font) {
        if (color == null && font == null) return@remember base
        var style = base
        val family = font?.let { nameFontFamily(it) }
        if (family != null) {
            style = style.copy(
                fontFamily = family,
                fontWeight = if (font.bold) style.fontWeight else FontWeight.Normal,
            )
        }
        if (color != null) {
            style = if (end != null) {
                style.copy(brush = Brush.horizontalGradient(listOf(nameColor(color), nameColor(end))))
            } else {
                style.copy(color = nameColor(color))
            }
        }
        style
    }
}

@Composable
fun UserNameText(
    user: User?,
    text: String,
    modifier: Modifier = Modifier,
    color: Color = Color.Unspecified,
    fontSize: TextUnit = TextUnit.Unspecified,
    fontWeight: FontWeight? = null,
    overrideColor: Color = Color.Unspecified,
    maxLines: Int = Int.MAX_VALUE,
    overflow: TextOverflow = TextOverflow.Clip,
    textAlign: TextAlign? = null,
    style: TextStyle = LocalTextStyle.current,
) {
    val base = style.merge(TextStyle(color = color, fontSize = fontSize, fontWeight = fontWeight))
    var resolved = nameTextStyle(user, base)
    if (overrideColor != Color.Unspecified) {
        resolved = resolved.copy(brush = null).copy(color = overrideColor)
    }
    Text(
        text = text,
        modifier = modifier,
        style = resolved,
        maxLines = maxLines,
        overflow = overflow,
        textAlign = textAlign,
    )
}