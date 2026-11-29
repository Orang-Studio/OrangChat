package lt.oranges.orangchat.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.dp
import lt.oranges.orangchat.ui.theme.OrangRadius
import lt.oranges.orangchat.ui.theme.OrangTheme

private val HUES = listOf(
    Color.Red, Color.Yellow, Color.Green, Color.Cyan, Color.Blue, Color.Magenta, Color.Red,
)

fun colorToHex(rgb: Int): String = "#%06X".format(rgb and 0xFFFFFF)

fun hexToColor(text: String): Int? {
    val body = text.trim().removePrefix("#")
    if (body.length != 6) return null
    return body.toIntOrNull(16)
}

private fun hsvToRgb(h: Float, s: Float, v: Float): Int {
    val hsv = floatArrayOf(h.coerceIn(0f, 360f), s.coerceIn(0f, 1f), v.coerceIn(0f, 1f))
    return android.graphics.Color.HSVToColor(hsv) and 0xFFFFFF
}

private fun rgbToHsv(rgb: Int): FloatArray {
    val hsv = FloatArray(3)
    android.graphics.Color.colorToHSV(rgb or (0xFF shl 24), hsv)
    return hsv
}

@Composable
fun ColorPicker(
    value: Int,
    onValue: (Int) -> Unit,
    modifier: Modifier = Modifier,
) {
    val c = OrangTheme.colors
    val density = LocalDensity.current

    var hue by remember { mutableStateOf(rgbToHsv(value)[0]) }
    val hsv = remember(value, hue) {
        val read = rgbToHsv(value)
        floatArrayOf(hue, read[1], read[2])
    }
    var hex by remember(value) { mutableStateOf(colorToHex(value)) }

    var squareSize by remember { mutableStateOf(Offset.Zero) }
    var barWidth by remember { mutableStateOf(0f) }

    fun emitFromSquare(pos: Offset) {
        if (squareSize.x <= 0f || squareSize.y <= 0f) return
        val s = (pos.x / squareSize.x).coerceIn(0f, 1f)
        val v = 1f - (pos.y / squareSize.y).coerceIn(0f, 1f)
        onValue(hsvToRgb(hue, s, v))
    }

    fun emitFromBar(x: Float) {
        if (barWidth <= 0f) return
        hue = ((x / barWidth).coerceIn(0f, 1f)) * 360f
        onValue(hsvToRgb(hue, hsv[1].coerceAtLeast(0.01f), hsv[2].coerceAtLeast(0.01f)))
    }

    Column(modifier = modifier, verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .aspectRatio(1.6f)
                .clip(RoundedCornerShape(OrangRadius.lg))
                .background(Color(hsvToRgb(hue, 1f, 1f) or (0xFF shl 24)))
                .background(Brush.horizontalGradient(listOf(Color.White, Color.Transparent)))
                .background(Brush.verticalGradient(listOf(Color.Transparent, Color.Black)))
                .border(1.dp, c.borderStrong, RoundedCornerShape(OrangRadius.lg))
                .pointerInput(hue) {
                    squareSize = Offset(size.width.toFloat(), size.height.toFloat())
                    detectTapGestures { emitFromSquare(it) }
                }
                .pointerInput(hue) {
                    squareSize = Offset(size.width.toFloat(), size.height.toFloat())
                    detectDragGestures { change, _ ->
                        change.consume()
                        emitFromSquare(change.position)
                    }
                },
        ) {
            if (squareSize.x > 0f) {
                val x = with(density) { (hsv[1] * squareSize.x).toDp() }
                val y = with(density) { ((1f - hsv[2]) * squareSize.y).toDp() }
                Box(
                    modifier = Modifier
                        .offset(x - 8.dp, y - 8.dp)
                        .size(16.dp)
                        .clip(CircleShape)
                        .background(Color(value or (0xFF shl 24)))
                        .border(2.dp, Color.White, CircleShape),
                )
            }
        }

        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(18.dp)
                .clip(CircleShape)
                .background(Brush.horizontalGradient(HUES))
                .border(1.dp, c.borderStrong, CircleShape)
                .pointerInput(Unit) {
                    barWidth = size.width.toFloat()
                    detectTapGestures { emitFromBar(it.x) }
                }
                .pointerInput(Unit) {
                    barWidth = size.width.toFloat()
                    detectDragGestures { change, _ ->
                        change.consume()
                        emitFromBar(change.position.x)
                    }
                },
        ) {
            if (barWidth > 0f) {
                val x = with(density) { ((hue / 360f) * barWidth).toDp() }
                Box(
                    modifier = Modifier
                        .offset(x - 9.dp, 0.dp)
                        .size(18.dp)
                        .clip(CircleShape)
                        .background(Color(hsvToRgb(hue, 1f, 1f) or (0xFF shl 24)))
                        .border(2.dp, Color.White, CircleShape),
                )
            }
        }

        Row(
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(
                modifier = Modifier
                    .size(34.dp)
                    .clip(RoundedCornerShape(OrangRadius.lg))
                    .background(Color(value or (0xFF shl 24)))
                    .border(1.dp, c.borderStrong, RoundedCornerShape(OrangRadius.lg)),
            )
            OrangTextField(
                value = hex,
                onValueChange = { text ->
                    hex = text.take(7)
                    hexToColor(text)?.let {
                        hue = rgbToHsv(it)[0]
                        onValue(it)
                    }
                },
                label = "Hex",
                modifier = Modifier.fillMaxWidth(),
            )
        }
    }
}

@Composable
fun ColorSwatchField(
    value: Int?,
    onValue: (Int?) -> Unit,
    title: String,
    modifier: Modifier = Modifier,
    presets: List<Int> = emptyList(),
    clearable: Boolean = true,
    clearLabel: String = "Clear",
) {
    val c = OrangTheme.colors
    var open by remember { mutableStateOf(false) }

    Box(
        modifier = modifier
            .size(34.dp)
            .clip(RoundedCornerShape(OrangRadius.lg))
            .background(if (value != null) Color(value or (0xFF shl 24)) else c.surface2)
            .border(1.dp, c.borderStrong, RoundedCornerShape(OrangRadius.lg))
            .clickable { open = true },
    )

    if (open) {
        var draft by remember { mutableStateOf(value ?: 0xFF6A1A) }
        OrangDialog(onDismiss = { open = false }, title = title) {
            Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                ColorPicker(value = draft, onValue = { draft = it })
                if (presets.isNotEmpty()) {
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        presets.take(8).forEach { preset ->
                            Box(
                                modifier = Modifier
                                    .size(26.dp)
                                    .clip(CircleShape)
                                    .background(Color(preset or (0xFF shl 24)))
                                    .border(
                                        if (draft == preset) 3.dp else 1.dp,
                                        if (draft == preset) c.ink else c.borderStrong,
                                        CircleShape,
                                    )
                                    .clickable { draft = preset },
                            )
                        }
                    }
                }
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    OrangButton(
                        text = "OK",
                        onClick = {
                            onValue(draft)
                            open = false
                        },
                    )
                    if (clearable) {
                        OrangButton(
                            text = clearLabel,
                            onClick = {
                                onValue(null)
                                open = false
                            },
                            variant = ButtonVariant.Ghost,
                        )
                    }
                }
            }
        }
    }
}