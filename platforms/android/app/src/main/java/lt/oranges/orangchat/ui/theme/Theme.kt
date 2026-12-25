package lt.oranges.orangchat.ui.theme

import android.content.res.Configuration
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalView

enum class ThemePreference { SYSTEM, DARK, LIGHT }

enum class ThemePreset(
    val id: String,
    val displayName: String,
    val description: String,
    val isDark: Boolean,
    val swatches: List<Color>,
    val colors: OrangColors,
) {
    OBSIDIAN(
        id = "obsidian",
        displayName = "Oranges.lt Obsidian",
        description = "Pure #0A0A0A architectural obsidian with monochrome controls.",
        isDark = true,
        swatches = listOf(Color(0xFF0A0A0A), Color(0xFF0F0F0F), Color(0xFF1E1E1E), Color(0xFFF5F5F5)),
        colors = ObsidianOrangColors,
    ),
    DEFAULT_DARK(
        id = "default-dark",
        displayName = "Default Dark",
        description = "Classic OrangChat slate dark with crisp monochrome contrast.",
        isDark = true,
        swatches = listOf(Color(0xFF08090C), Color(0xFF14151B), Color(0xFF24262F), Color(0xFFF3F4F7)),
        colors = DarkOrangColors,
    ),
    LIGHT(
        id = "light",
        displayName = "Light",
        description = "Crisp daylight surfaces with deep charcoal ink.",
        isDark = false,
        swatches = listOf(Color(0xFFE6E7EC), Color(0xFFF5F6F9), Color(0xFFFFFFFF), Color(0xFF14161C)),
        colors = LightOrangColors,
    ),
    AMOLED(
        id = "amoled",
        displayName = "AMOLED Pitch Black",
        description = "True #000000 pixels engineered for OLED displays.",
        isDark = true,
        swatches = listOf(Color(0xFF000000), Color(0xFF050505), Color(0xFF181818), Color(0xFFFAFAFA)),
        colors = AmoledOrangColors,
    ),
    MIDNIGHT(
        id = "midnight",
        displayName = "Midnight Indigo",
        description = "Deep indigo night sky with electric cobalt accents.",
        isDark = true,
        swatches = listOf(Color(0xFF090C1C), Color(0xFF131936), Color(0xFF253060), Color(0xFF6366F1)),
        colors = MidnightOrangColors,
    ),
    SUNSET(
        id = "sunset",
        displayName = "Sunset Ember",
        description = "Warm plum twilight glowing with rose coral.",
        isDark = true,
        swatches = listOf(Color(0xFF140C12), Color(0xFF22151F), Color(0xFF3A2534), Color(0xFFFB7185)),
        colors = SunsetOrangColors,
    ),
    FOREST(
        id = "forest",
        displayName = "Forest Moss",
        description = "Calm pine canopy with vivid moss emerald highlights.",
        isDark = true,
        swatches = listOf(Color(0xFF09110C), Color(0xFF132119), Color(0xFF233A2D), Color(0xFF34D399)),
        colors = ForestOrangColors,
    ),
    SAKURA(
        id = "sakura",
        displayName = "Sakura Dusk",
        description = "Velvety dusk mauve kissed with cherry blossom pink.",
        isDark = true,
        swatches = listOf(Color(0xFF160F19), Color(0xFF231929), Color(0xFF3A2B44), Color(0xFFF472B6)),
        colors = SakuraOrangColors,
    ),
    CYBER(
        id = "cyber",
        displayName = "Cyber Neon",
        description = "Synthwave carbon grid charged with electric cyan.",
        isDark = true,
        swatches = listOf(Color(0xFF070912), Color(0xFF101528), Color(0xFF1F2A4C), Color(0xFF22D3EE)),
        colors = CyberOrangColors,
    ),
    NORD(
        id = "nord",
        displayName = "Nord Frost",
        description = "Arctic slate blues inspired by the Nord palette.",
        isDark = true,
        swatches = listOf(Color(0xFF242933), Color(0xFF2E3440), Color(0xFF434C5E), Color(0xFF88C0D0)),
        colors = NordOrangColors,
    ),
    CRIMSON(
        id = "crimson",
        displayName = "Crimson Velvet",
        description = "Smoky obsidian burgundy with bold scarlet accents.",
        isDark = true,
        swatches = listOf(Color(0xFF12090B), Color(0xFF201216), Color(0xFF382026), Color(0xFFEF4444)),
        colors = CrimsonOrangColors,
    ),
    TERMINAL(
        id = "terminal",
        displayName = "Retro Terminal",
        description = "CRT phosphor green on pitch-dark console glass.",
        isDark = true,
        swatches = listOf(Color(0xFF040A05), Color(0xFF0B170E), Color(0xFF19321F), Color(0xFF22C55E)),
        colors = TerminalOrangColors,
    ),
    OCEANIC(
        id = "oceanic",
        displayName = "Oceanic Deep",
        description = "Abyssal teal depths illuminated by bright aqua.",
        isDark = true,
        swatches = listOf(Color(0xFF071318), Color(0xFF10242D), Color(0xFF1F4151), Color(0xFF38BDF8)),
        colors = OceanicOrangColors,
    ),
    SOLARIZED(
        id = "solarized",
        displayName = "Solarized Warm",
        description = "Warm espresso slate paired with golden amber.",
        isDark = true,
        swatches = listOf(Color(0xFF14110E), Color(0xFF211D18), Color(0xFF383028), Color(0xFFEAB308)),
        colors = SolarizedOrangColors,
    );

    companion object {
        fun fromId(id: String?): ThemePreset =
            entries.firstOrNull { it.id.equals(id, ignoreCase = true) } ?: OBSIDIAN
    }
}

private fun OrangColors.toMaterialScheme() = if (isDark) {
    darkColorScheme(
        primary = primary,
        onPrimary = inkOnPrimary,
        primaryContainer = primarySoft,
        onPrimaryContainer = primary,
        secondary = inkSecondary,
        onSecondary = ink,
        background = surface1,
        onBackground = ink,
        surface = surface2,
        onSurface = ink,
        surfaceVariant = surface3,
        onSurfaceVariant = inkSecondary,
        surfaceContainer = surface3,
        surfaceContainerHigh = surface4,
        surfaceContainerHighest = surface4,
        surfaceContainerLow = surface1,
        surfaceContainerLowest = surface0,
        outline = borderStrong,
        outlineVariant = border,
        error = danger,
        onError = ink,
    )
} else {
    lightColorScheme(
        primary = primary,
        onPrimary = inkOnPrimary,
        primaryContainer = primarySoft,
        onPrimaryContainer = primary,
        secondary = inkSecondary,
        onSecondary = ink,
        background = surface1,
        onBackground = ink,
        surface = surface2,
        onSurface = ink,
        surfaceVariant = surface3,
        onSurfaceVariant = inkSecondary,
        surfaceContainer = surface3,
        surfaceContainerHigh = surface4,
        surfaceContainerHighest = surface4,
        surfaceContainerLow = surface1,
        surfaceContainerLowest = surface0,
        outline = borderStrong,
        outlineVariant = border,
        error = danger,
        onError = surface4,
    )
}

@Composable
fun OrangChatTheme(
    preference: ThemePreference = ThemePreference.DARK,
    preset: ThemePreset? = null,
    content: @Composable () -> Unit,
) {
    val systemDark = isSystemInDarkTheme()
    val colors = if (preset != null) {
        if (preference == ThemePreference.SYSTEM) {
            if (systemDark) {
                if (preset.isDark) preset.colors else ObsidianOrangColors
            } else {
                LightOrangColors
            }
        } else {
            preset.colors
        }
    } else {
        val dark = when (preference) {
            ThemePreference.SYSTEM -> systemDark
            ThemePreference.DARK -> true
            ThemePreference.LIGHT -> false
        }
        if (dark) ObsidianOrangColors else LightOrangColors
    }

    val view = LocalView.current
    if (!view.isInEditMode) {
        DisposableEffect(view, colors.isDark) {
            val transparent = android.graphics.Color.TRANSPARENT
            val bars = if (colors.isDark) {
                SystemBarStyle.dark(transparent)
            } else {
                SystemBarStyle.light(transparent, transparent)
            }
            (view.context as? ComponentActivity)?.enableEdgeToEdge(bars, bars)
            onDispose { }
        }
    }

    // sheets pick their bar icons from this and not from the app theme
    val system = LocalConfiguration.current
    val configuration = remember(system, colors.isDark) {
        val night = if (colors.isDark) Configuration.UI_MODE_NIGHT_YES else Configuration.UI_MODE_NIGHT_NO
        Configuration(system).apply {
            uiMode = (uiMode and Configuration.UI_MODE_NIGHT_MASK.inv()) or night
        }
    }

    CompositionLocalProvider(
        LocalOrangColors provides colors,
        LocalConfiguration provides configuration,
    ) {
        MaterialTheme(
            colorScheme = colors.toMaterialScheme(),
            typography = OrangTypography,
            shapes = OrangShapes,
            content = content,
        )
    }
}