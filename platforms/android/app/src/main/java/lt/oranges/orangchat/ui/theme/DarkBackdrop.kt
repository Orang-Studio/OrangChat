package lt.oranges.orangchat.ui.theme

import androidx.activity.ComponentActivity
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalView
import androidx.core.view.WindowCompat

// screens sit between the system bars, this paints under the bars too
fun Modifier.windowBackdrop(color: Color): Modifier = drawBehind {
    drawRect(color, topLeft = Offset(-size.width, -size.height), size = size * 3f)
}

// for screens that are dark in every theme, call it next to windowBackdrop
@Composable
fun LightBarIcons() {
    val view = LocalView.current
    val isDark = OrangTheme.colors.isDark
    DisposableEffect(view, isDark) {
        val bars = (view.context as? ComponentActivity)?.window
            ?.let { WindowCompat.getInsetsController(it, view) }
        bars?.isAppearanceLightStatusBars = false
        bars?.isAppearanceLightNavigationBars = false
        onDispose {
            bars?.isAppearanceLightStatusBars = !isDark
            bars?.isAppearanceLightNavigationBars = !isDark
        }
    }
}
