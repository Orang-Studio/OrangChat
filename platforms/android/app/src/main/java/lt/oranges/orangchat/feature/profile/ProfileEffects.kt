package lt.oranges.orangchat.feature.profile

import android.graphics.Paint
import android.graphics.Typeface
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Check
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.rotate
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import lt.oranges.orangchat.ui.components.Text
import lt.oranges.orangchat.ui.theme.OrangRadius
import lt.oranges.orangchat.ui.theme.OrangTheme
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.sin

enum class ProfileEffectId(
    val id: String,
    val displayName: String,
    val description: String,
    val accent: Color,
    val previewBg: List<Color>,
) {
    NONE(
        id = "none",
        displayName = "None",
        description = "Clean card with no animated overlay.",
        accent = Color(0xFF71747F),
        previewBg = listOf(Color(0xFF1C1E26), Color(0xFF14151B)),
    ),
    EMBERS(
        id = "embers",
        displayName = "Ember Glow",
        description = "Warm breathing ember glow in the background.",
        accent = Color(0xFFFF6A1A),
        previewBg = listOf(Color(0xFF2B1206), Color(0xFF170A04), Color(0xFF110C0A)),
    ),
    SAKURA(
        id = "sakura",
        displayName = "Sakura Petals",
        description = "Drifting pink cherry blossom petals.",
        accent = Color(0xFFF472B6),
        previewBg = listOf(Color(0xFF2C1322), Color(0xFF1B1019), Color(0xFF130F16)),
    ),
    NEON_RAIN(
        id = "neon-rain",
        displayName = "Neon Rain",
        description = "Cyan and magenta cyber rain streaks.",
        accent = Color(0xFF22D3EE),
        previewBg = listOf(Color(0xFF0B1929), Color(0xFF160F26), Color(0xFF0C0D16)),
    ),
    AURORA(
        id = "aurora",
        displayName = "Aurora Drift",
        description = "Shifting northern-lights ribbon shimmer.",
        accent = Color(0xFF34D399),
        previewBg = listOf(Color(0xFF082420), Color(0xFF101B2C), Color(0xFF111320)),
    ),
    MATRIX(
        id = "matrix",
        displayName = "Digital Rain",
        description = "Subtle cascading green console rain.",
        accent = Color(0xFF22C55E),
        previewBg = listOf(Color(0xFF071D10), Color(0xFF0A140E), Color(0xFF090D0B)),
    ),
    STARFIELD(
        id = "starfield",
        displayName = "Starlight Twinkle",
        description = "Twinkling stars with drifting glints.",
        accent = Color(0xFF93C5FD),
        previewBg = listOf(Color(0xFF0D1630), Color(0xFF121226), Color(0xFF0B0C16)),
    ),
    GLITCH(
        id = "glitch",
        displayName = "VHS Scanlines",
        description = "Chromatic scanline flicker over the card.",
        accent = Color(0xFFE879F9),
        previewBg = listOf(Color(0xFF211028), Color(0xFF131524), Color(0xFF0F1018)),
    );

    companion object {
        fun fromId(id: String?): ProfileEffectId =
            entries.firstOrNull { it.id.equals(id, ignoreCase = true) } ?: NONE
    }
}

private val EFFECT_MARKER_RE = Regex("""/\*\s*oc-effect\s*:\s*([a-z0-9-]+)\s*\*/""", RegexOption.IGNORE_CASE)
private val EFFECT_MARKER_GLOBAL_RE = Regex("""/\*\s*oc-effect\s*:\s*[^\s*]+\s*\*/[ \t]*(?:\r?\n)?""", RegexOption.IGNORE_CASE)

fun extractProfileEffect(css: String?): ProfileEffectId {
    if (css.isNullOrBlank()) return ProfileEffectId.NONE
    val match = EFFECT_MARKER_RE.find(css) ?: return ProfileEffectId.NONE
    return ProfileEffectId.fromId(match.groupValues.getOrNull(1))
}

fun stripProfileEffectFromCss(css: String?): String {
    if (css.isNullOrEmpty()) return ""
    return EFFECT_MARKER_GLOBAL_RE.replace(css, "")
}

fun setProfileEffectInCss(css: String?, effect: ProfileEffectId): String {
    val cleaned = stripProfileEffectFromCss(css)
    if (effect == ProfileEffectId.NONE) return cleaned
    val marker = "/* oc-effect:${effect.id} */"
    return if (cleaned.isEmpty()) marker else "$marker\n$cleaned"
}

@Composable
fun ProfileEffectOverlay(
    effect: ProfileEffectId,
    modifier: Modifier = Modifier,
    reducedMotion: Boolean = false,
) {
    if (effect == ProfileEffectId.NONE) return

    if (reducedMotion) {
        Box(
            modifier = modifier.background(
                Brush.verticalGradient(
                    colors = listOf(
                        effect.accent.copy(alpha = 0.10f),
                        Color.Transparent,
                        effect.accent.copy(alpha = 0.05f),
                    ),
                ),
            ),
        )
        return
    }

    val transition = rememberInfiniteTransition(label = "profileEffect_${effect.id}")
    val phase by transition.animateFloat(
        initialValue = 0f,
        targetValue = 1f,
        animationSpec = infiniteRepeatable(
            animation = tween(durationMillis = 12_000, easing = LinearEasing),
            repeatMode = RepeatMode.Restart,
        ),
        label = "profileEffectPhase",
    )

    Canvas(modifier = modifier.clipToBounds()) {
        when (effect) {
            ProfileEffectId.NONE -> Unit
            ProfileEffectId.EMBERS -> drawEmbers(phase)
            ProfileEffectId.SAKURA -> drawSakura(phase)
            ProfileEffectId.NEON_RAIN -> drawNeonRain(phase)
            ProfileEffectId.AURORA -> drawAurora(phase)
            ProfileEffectId.MATRIX -> drawMatrix(phase)
            ProfileEffectId.STARFIELD -> drawStarfield(phase)
            ProfileEffectId.GLITCH -> drawGlitch(phase)
        }
    }
}

private fun seeded(index: Int, salt: Int): Float {
    val n = ((index * 1103515245 + salt * 12345) xor (index * 2654435761L).toInt()) and 0x7FFFFFFF
    return (n % 10_000) / 10_000f
}

private fun DrawScope.drawEmbers(phase: Float) {
    val breathe = (0.72f + 0.28f * sin((phase * 4f * PI).toDouble()).toFloat()).coerceIn(0.6f, 1f)
    drawRect(
        brush = Brush.radialGradient(
            colors = listOf(
                Color(0xFFFF6A1A).copy(alpha = 0.24f * breathe),
                Color(0xFFFF7A18).copy(alpha = 0.08f * breathe),
                Color.Transparent,
            ),
            center = Offset(size.width * 0.5f, size.height * 1.02f),
            radius = size.maxDimension * 0.78f,
        ),
    )
    drawRect(
        brush = Brush.radialGradient(
            colors = listOf(
                Color(0xFFFF9233).copy(alpha = 0.14f * breathe),
                Color.Transparent,
            ),
            center = Offset(size.width * 0.16f, 0f),
            radius = size.maxDimension * 0.55f,
        ),
    )
}

private fun DrawScope.drawSakura(phase: Float) {
    for (i in 0 until 18) {
        val speed = 1f + (i % 2)
        val progress = (phase * speed + seeded(i, 11)) % 1f
        val xStart = seeded(i, 12) * size.width
        val drift = (progress * 0.28f * size.width) +
            sin((progress * 3f * PI + seeded(i, 13) * 6.28f).toDouble()).toFloat() * 16.dp.toPx()
        val x = (xStart + drift) % (size.width + 24.dp.toPx()) - 12.dp.toPx()
        val y = -12.dp.toPx() + progress * (size.height + 24.dp.toPx())
        val fade = sin(progress * PI).toFloat().coerceIn(0f, 1f)
        val w = (5.5f + seeded(i, 14) * 3.5f).dp.toPx()
        val h = w * 0.56f
        val angle = (progress * 360f + seeded(i, 15) * 360f) % 360f
        val petalColor = if (i % 2 == 0) Color(0xFFF9A8D4) else Color(0xFFF472B6)
        rotate(degrees = angle, pivot = Offset(x, y)) {
            drawOval(
                color = petalColor.copy(alpha = fade * 0.65f),
                topLeft = Offset(x - w / 2f, y - h / 2f),
                size = Size(w, h),
            )
        }
    }
}

private fun DrawScope.drawNeonRain(phase: Float) {
    val streakColorA = Color(0xFF22D3EE)
    val streakColorB = Color(0xFFE879F9)
    for (i in 0 until 20) {
        val speed = 2f + (i % 3)
        val progress = (phase * speed + seeded(i, 21)) % 1f
        val x = seeded(i, 22) * (size.width + 60.dp.toPx()) - 20.dp.toPx()
        val y = -40.dp.toPx() + progress * (size.height + 80.dp.toPx())
        val len = (18f + seeded(i, 23) * 24f).dp.toPx()
        val dx = -len * 0.28f
        val dy = len
        val color = if (i % 3 == 0) streakColorB else streakColorA
        val alpha = sin(progress * PI).toFloat().coerceIn(0f, 1f) * 0.52f
        drawLine(
            color = color.copy(alpha = alpha),
            start = Offset(x, y),
            end = Offset(x + dx, y + dy),
            strokeWidth = 1.4.dp.toPx(),
            cap = StrokeCap.Round,
        )
        drawCircle(
            color = Color.White.copy(alpha = alpha * 0.8f),
            radius = 1.2.dp.toPx(),
            center = Offset(x + dx, y + dy),
        )
    }
}

private fun DrawScope.drawAurora(phase: Float) {
    val ribbons = listOf(
        Triple(Color(0xFF34D399), 0.22f, 0f),
        Triple(Color(0xFF22D3EE), 0.34f, 2.1f),
        Triple(Color(0xFF818CF8), 0.28f, 4.2f),
    )
    val t = phase * 2f * PI.toFloat()
    ribbons.forEachIndexed { idx, (color, baseYFraction, offset) ->
        val path = Path()
        val baseY = size.height * baseYFraction
        val amp = 18.dp.toPx()
        val thickness = (28 + idx * 8).dp.toPx()
        path.moveTo(0f, baseY + sin((t + offset).toDouble()).toFloat() * amp)
        val steps = 8
        for (s in 1..steps) {
            val fx = s.toFloat() / steps
            val px = fx * size.width
            val py = baseY + sin((t + offset + fx * 3.8f).toDouble()).toFloat() * amp +
                cos((t * 0.5f + fx * 2.1f).toDouble()).toFloat() * (amp * 0.45f)
            path.lineTo(px, py)
        }
        path.lineTo(size.width, baseY + thickness)
        path.lineTo(0f, baseY + thickness)
        path.close()
        drawPath(
            path = path,
            brush = Brush.verticalGradient(
                colors = listOf(
                    color.copy(alpha = 0.22f),
                    color.copy(alpha = 0.06f),
                    Color.Transparent,
                ),
                startY = (baseY - amp).coerceAtLeast(0f),
                endY = baseY + thickness * 1.4f,
            ),
        )
    }
}

private const val MATRIX_GLYPHS = "012345678901234567890123456789ABCDEF"

private fun DrawScope.drawMatrix(phase: Float) {
    drawRect(
        brush = Brush.verticalGradient(
            colors = listOf(
                Color(0x28041A0E),
                Color(0x14041A0E),
                Color(0x22041A0E),
            ),
        ),
    )
    val cols = 15
    val colWidth = size.width / cols
    val fontSizePx = (colWidth * 0.56f).coerceIn(8.5.dp.toPx(), 13.dp.toPx())
    val step = fontSizePx * 1.18f
    val tick = (phase * 48f).toInt()
    val paint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        typeface = Typeface.create(Typeface.MONOSPACE, Typeface.BOLD)
        textSize = fontSizePx
        textAlign = Paint.Align.CENTER
    }
    val canvas = drawContext.canvas.nativeCanvas
    val leadColor = Color(0xFFDCFCE7)
    val glowColor = Color(0xCC22C55E).toArgb()
    val trailColor = Color(0xFF22C55E)
    for (col in 0 until cols) {
        val speed = 1f + (col % 3)
        val progress = (phase * speed + seeded(col, 31)) % 1f
        val trailLen = 7 + (col % 4)
        val totalSpan = size.height + (trailLen + 2) * step
        val headY = -step + progress * totalSpan
        val x = col * colWidth + colWidth * 0.5f
        for (k in 0 until trailLen) {
            val y = headY - k * step
            if (y < -fontSizePx || y > size.height + fontSizePx) continue
            val ratio = 1f - k.toFloat() / trailLen
            val glyphIdx = ((col * 7 + k * 13 + tick) % MATRIX_GLYPHS.length + MATRIX_GLYPHS.length) % MATRIX_GLYPHS.length
            val ch = MATRIX_GLYPHS[glyphIdx].toString()
            if (k == 0) {
                paint.color = leadColor.copy(alpha = 0.94f).toArgb()
                paint.setShadowLayer(6f, 0f, 0f, glowColor)
            } else {
                paint.clearShadowLayer()
                paint.color = trailColor.copy(alpha = (ratio * ratio * 0.82f).coerceIn(0.05f, 0.82f)).toArgb()
            }
            canvas.drawText(ch, x, y, paint)
        }
    }
}

private fun DrawScope.drawStarfield(phase: Float) {
    for (i in 0 until 28) {
        val x = seeded(i, 41) * size.width
        val y = seeded(i, 42) * size.height * 0.78f
        val freq = 2f + (i % 3)
        val twinkle = (0.5f + 0.5f * sin((phase * freq * 2f * PI + seeded(i, 43) * 6.28f).toDouble())).toFloat()
        val r = (1f + seeded(i, 44) * 1.4f).dp.toPx()
        val starColor = if (i % 4 == 0) Color(0xFF93C5FD) else Color.White
        drawCircle(
            color = starColor.copy(alpha = 0.15f + twinkle * 0.72f),
            radius = r,
            center = Offset(x, y),
        )
        if (i % 5 == 0 && twinkle > 0.65f) {
            val cross = r * 2.8f
            val alpha = (twinkle - 0.65f) * 2.2f
            drawLine(
                color = starColor.copy(alpha = alpha * 0.7f),
                start = Offset(x - cross, y),
                end = Offset(x + cross, y),
                strokeWidth = 0.8.dp.toPx(),
            )
            drawLine(
                color = starColor.copy(alpha = alpha * 0.7f),
                start = Offset(x, y - cross),
                end = Offset(x, y + cross),
                strokeWidth = 0.8.dp.toPx(),
            )
        }
    }
    val shoot = (phase * 2f) % 1f
    if (shoot < 0.22f) {
        val p = shoot / 0.22f
        val sx = size.width * (0.15f + p * 0.7f)
        val sy = size.height * (0.06f + p * 0.22f)
        val tail = 26.dp.toPx()
        val fade = sin(p * PI).toFloat()
        drawLine(
            color = Color(0xFFBFDBFE).copy(alpha = fade * 0.75f),
            start = Offset(sx, sy),
            end = Offset(sx - tail, sy - tail * 0.32f),
            strokeWidth = 1.4.dp.toPx(),
            cap = StrokeCap.Round,
        )
    }
}

private fun DrawScope.drawGlitch(phase: Float) {
    val lineStep = 4.dp.toPx()
    var y = 0f
    while (y < size.height) {
        drawLine(
            color = Color.White.copy(alpha = 0.035f),
            start = Offset(0f, y),
            end = Offset(size.width, y),
            strokeWidth = 1f,
        )
        y += lineStep
    }
    val scanY = ((phase * 3f) % 1f) * size.height
    drawRect(
        brush = Brush.verticalGradient(
            colors = listOf(
                Color.Transparent,
                Color(0x2222D3EE),
                Color(0x2AE879F9),
                Color.Transparent,
            ),
            startY = (scanY - 18.dp.toPx()).coerceAtLeast(0f),
            endY = scanY + 18.dp.toPx(),
        ),
        topLeft = Offset(0f, (scanY - 18.dp.toPx()).coerceAtLeast(0f)),
        size = Size(size.width, 36.dp.toPx()),
    )
}

@Composable
fun ProfileEffectPicker(
    selected: ProfileEffectId,
    onSelect: (ProfileEffectId) -> Unit,
    modifier: Modifier = Modifier,
) {
    val c = OrangTheme.colors
    val rows = ProfileEffectId.entries.chunked(2)

    Column(
        modifier = modifier.fillMaxWidth(),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        rows.forEach { pair ->
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                pair.forEach { effect ->
                    ProfileEffectTile(
                        effect = effect,
                        selected = effect == selected,
                        onClick = { onSelect(effect) },
                        modifier = Modifier.weight(1f),
                    )
                }
                if (pair.size == 1) {
                    Spacer(modifier = Modifier.weight(1f))
                }
            }
        }
    }
}

@Composable
private fun ProfileEffectTile(
    effect: ProfileEffectId,
    selected: Boolean,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val c = OrangTheme.colors
    val shape = RoundedCornerShape(OrangRadius.sm)

    Column(
        modifier = modifier
            .clip(shape)
            .background(if (selected) c.surface2 else c.surface1)
            .border(
                width = if (selected) 1.5.dp else 1.dp,
                color = if (selected) c.ink else c.border,
                shape = shape,
            )
            .clickable(onClick = onClick),
    ) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(42.dp)
                .background(Brush.linearGradient(effect.previewBg)),
        ) {
            if (effect != ProfileEffectId.NONE) {
                ProfileEffectOverlay(
                    effect = effect,
                    modifier = Modifier.matchParentSize(),
                )
            }
            Box(
                modifier = Modifier
                    .align(Alignment.BottomStart)
                    .padding(6.dp)
                    .size(8.dp)
                    .clip(CircleShape)
                    .background(effect.accent),
            )
            if (selected) {
                Box(
                    modifier = Modifier
                        .align(Alignment.TopEnd)
                        .padding(6.dp)
                        .size(18.dp)
                        .clip(CircleShape)
                        .background(c.ink),
                    contentAlignment = Alignment.Center,
                ) {
                    Icon(
                        imageVector = Icons.Default.Check,
                        contentDescription = null,
                        tint = c.surface0,
                        modifier = Modifier.size(12.dp),
                    )
                }
            }
        }
        Column(
            modifier = Modifier.padding(horizontal = 10.dp, vertical = 8.dp),
            verticalArrangement = Arrangement.spacedBy(2.dp),
        ) {
            Text(
                text = effect.displayName,
                color = c.ink,
                fontSize = 13.sp,
                fontWeight = FontWeight.SemiBold,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Text(
                text = effect.description,
                color = c.inkMuted,
                fontSize = 11.sp,
                maxLines = 2,
                overflow = TextOverflow.Ellipsis,
            )
        }
    }
}