package lt.oranges.orangchat.ui.components

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathFillType
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntRect
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Popup
import androidx.compose.ui.window.PopupPositionProvider
import androidx.compose.ui.window.PopupProperties
import lt.oranges.orangchat.data.model.CommunityTag
import lt.oranges.orangchat.ui.theme.OrangTheme
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.sin

data class CommunityTagIconSpec(
    val id: String,
    val label: String,
    val defaultColor: Int,
)

val COMMUNITY_TAG_ICONS: List<CommunityTagIconSpec> = listOf(
    CommunityTagIconSpec("leaf", "Leaf", 0x4ADE80),
    CommunityTagIconSpec("sword", "Sword", 0x38BDF8),
    CommunityTagIconSpec("heart", "Heart", 0xFB7185),
    CommunityTagIconSpec("flame", "Flame", 0xFF7A18),
    CommunityTagIconSpec("drop", "Drop", 0x22D3EE),
    CommunityTagIconSpec("skull", "Skull", 0xE5E7EB),
    CommunityTagIconSpec("moon", "Moon", 0xA78BFA),
    CommunityTagIconSpec("bolt", "Bolt", 0xFACC15),
    CommunityTagIconSpec("star", "Star", 0xFACC15),
    CommunityTagIconSpec("mushroom", "Mushroom", 0xEF4444),
    CommunityTagIconSpec("crown", "Crown", 0xFACC15),
    CommunityTagIconSpec("shield", "Shield", 0x818CF8),
    CommunityTagIconSpec("gem", "Gem", 0x22D3EE),
    CommunityTagIconSpec("cat", "Cat", 0xF472B6),
    CommunityTagIconSpec("gamepad", "Gamepad", 0x818CF8),
    CommunityTagIconSpec("rocket", "Rocket", 0x34D399),
)

val COMMUNITY_TAG_COLORS: List<Int> = listOf(
    0x4ADE80,
    0x34D399,
    0x22D3EE,
    0x38BDF8,
    0x818CF8,
    0xA78BFA,
    0xF472B6,
    0xFB7185,
    0xEF4444,
    0xFF7A18,
    0xFACC15,
    0xE5E7EB,
)

fun communityTagIconSpec(iconId: String): CommunityTagIconSpec =
    COMMUNITY_TAG_ICONS.firstOrNull { it.id == iconId } ?: COMMUNITY_TAG_ICONS[3] // flame fallback

fun communityTagColor(iconId: String, color: Int?): Color {
    val rgb = color ?: communityTagIconSpec(iconId).defaultColor
    return Color((rgb and 0xFFFFFF) or (0xFF shl 24))
}

private class TagPopupPositionProvider(private val gapPx: Int) : PopupPositionProvider {
    override fun calculatePosition(
        anchorBounds: IntRect,
        windowSize: IntSize,
        layoutDirection: LayoutDirection,
        popupContentSize: IntSize,
    ): IntOffset {
        val centeredX = anchorBounds.left + (anchorBounds.width - popupContentSize.width) / 2
        val x = centeredX.coerceIn(0, (windowSize.width - popupContentSize.width).coerceAtLeast(0))
        val above = anchorBounds.top - popupContentSize.height - gapPx
        val y = if (above >= 0) above else anchorBounds.bottom + gapPx
        return IntOffset(x, y)
    }
}

val LocalCommunityTagClick = compositionLocalOf<((CommunityTag) -> Unit)?> { null }

@Composable
fun CommunityTagBadge(
    tag: CommunityTag,
    modifier: Modifier = Modifier,
    compact: Boolean = false,
    interactive: Boolean = true,
) {
    val label = tag.tag.trim().uppercase()
    if (label.isEmpty()) return
    val c = OrangTheme.colors
    val shape = RoundedCornerShape(4.dp)
    val iconTint = remember(tag.icon, tag.color) { communityTagColor(tag.icon, tag.color) }
    val onTagClick = LocalCommunityTagClick.current
    var tooltipOpen by remember(tag) { mutableStateOf(false) }
    val gapPx = with(LocalDensity.current) { 6.dp.roundToPx() }
    val popupPosition = remember(gapPx) { TagPopupPositionProvider(gapPx) }
    val serverLabel = tag.serverName.ifBlank { label }
    val clickMod = when {
        !interactive -> Modifier
        onTagClick != null -> Modifier.clickable(role = Role.Button) { onTagClick(tag) }
        else -> Modifier.clickable(role = Role.Button) { tooltipOpen = !tooltipOpen }
    }

    Box(modifier = modifier) {
        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(if (compact) 3.dp else 4.dp),
            modifier = Modifier
                .semantics { contentDescription = "Community Tag: $label from $serverLabel" }
                .clip(shape)
                .background(c.surface2, shape)
                .border(1.dp, c.borderStrong, shape)
                .then(clickMod)
                .padding(horizontal = if (compact) 4.dp else 5.dp, vertical = 1.dp),
        ) {
            CommunityTagIcon(
                iconId = tag.icon,
                tint = iconTint,
                modifier = Modifier.size(if (compact) 11.dp else 12.dp),
            )
            Text(
                text = label,
                color = c.ink,
                fontSize = if (compact) 9.sp else 10.sp,
                fontWeight = FontWeight.Bold,
                letterSpacing = 0.4.sp,
                maxLines = 1,
                overflow = TextOverflow.Clip,
            )
        }

        if (tooltipOpen) {
            Popup(
                popupPositionProvider = popupPosition,
                onDismissRequest = { tooltipOpen = false },
                properties = PopupProperties(
                    focusable = true,
                    dismissOnBackPress = true,
                    dismissOnClickOutside = true,
                ),
            ) {
                val popupShape = RoundedCornerShape(6.dp)
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    modifier = Modifier
                        .widthIn(max = 260.dp)
                        .background(c.surface3, popupShape)
                        .border(1.dp, c.borderStrong, popupShape)
                        .padding(horizontal = 10.dp, vertical = 7.dp),
                ) {
                    CommunityTagIcon(
                        iconId = tag.icon,
                        tint = iconTint,
                        modifier = Modifier.size(14.dp),
                    )
                    Text(
                        text = "Community Tag · $serverLabel",
                        color = c.ink,
                        fontSize = 12.sp,
                        fontWeight = FontWeight.Medium,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                    )
                }
            }
        }
    }
}

@Composable
fun CommunityTagIcon(
    iconId: String,
    tint: Color,
    modifier: Modifier = Modifier,
) {
    Canvas(modifier = modifier) {
        val sx = size.width / 24f
        val sy = size.height / 24f
        when (iconId.lowercase()) {
            "leaf" -> drawLeafIcon(tint, sx, sy)
            "sword" -> drawSwordIcon(tint, sx, sy)
            "heart" -> drawHeartIcon(tint, sx, sy)
            "flame" -> drawFlameIcon(tint, sx, sy)
            "drop" -> drawDropIcon(tint, sx, sy)
            "skull" -> drawSkullIcon(tint, sx, sy)
            "moon" -> drawMoonIcon(tint, sx, sy)
            "bolt" -> drawBoltIcon(tint, sx, sy)
            "star" -> drawStarIcon(tint, sx, sy)
            "mushroom" -> drawMushroomIcon(tint, sx, sy)
            "crown" -> drawCrownIcon(tint, sx, sy)
            "shield" -> drawShieldIcon(tint, sx, sy)
            "gem" -> drawGemIcon(tint, sx, sy)
            "cat" -> drawCatIcon(tint, sx, sy)
            "gamepad" -> drawGamepadIcon(tint, sx, sy)
            "rocket" -> drawRocketIcon(tint, sx, sy)
            else -> drawFlameIcon(tint, sx, sy)
        }
    }
}

private fun DrawScope.drawLeafIcon(tint: Color, sx: Float, sy: Float) {
    val leaf = Path().apply {
        fillType = PathFillType.EvenOdd
        moveTo(19.8f * sx, 4.2f * sy)
        cubicTo(12.2f * sx, 4.0f * sy, 6.2f * sx, 7.6f * sy, 5.4f * sx, 16.4f * sy)
        cubicTo(5.3f * sx, 17.5f * sy, 6.5f * sx, 18.7f * sy, 7.6f * sx, 18.6f * sy)
        cubicTo(16.4f * sx, 17.8f * sy, 20.0f * sx, 11.8f * sy, 19.8f * sx, 4.2f * sy)
        close()
        // midrib vein cutout
        moveTo(8.5f * sx, 15.5f * sy)
        lineTo(15.2f * sx, 8.8f * sy)
        lineTo(16.1f * sx, 9.7f * sy)
        lineTo(9.4f * sx, 16.4f * sy)
        close()
    }
    drawPath(leaf, color = tint)
    drawLine(
        color = tint,
        start = Offset(4.0f * sx, 20.0f * sy),
        end = Offset(8.5f * sx, 15.5f * sy),
        strokeWidth = 2.1f * ((sx + sy) * 0.5f),
        cap = StrokeCap.Round,
    )
}

private fun DrawScope.drawSwordIcon(tint: Color, sx: Float, sy: Float) {
    val blade = Path().apply {
        moveTo(20.5f * sx, 3.5f * sy)
        lineTo(15.8f * sx, 4.5f * sy)
        lineTo(8.6f * sx, 11.7f * sy)
        lineTo(12.3f * sx, 15.4f * sy)
        lineTo(19.5f * sx, 8.2f * sy)
        close()
    }
    drawPath(blade, color = tint)
    val unit = (sx + sy) * 0.5f
    // crossguard
    drawLine(
        color = tint,
        start = Offset(6.5f * sx, 10.5f * sy),
        end = Offset(13.5f * sx, 17.5f * sy),
        strokeWidth = 2.6f * unit,
        cap = StrokeCap.Round,
    )
    // handle
    drawLine(
        color = tint,
        start = Offset(9.5f * sx, 14.5f * sy),
        end = Offset(4.8f * sx, 19.2f * sy),
        strokeWidth = 2.5f * unit,
        cap = StrokeCap.Round,
    )
    // pommel
    drawCircle(
        color = tint,
        radius = 1.9f * unit,
        center = Offset(4.2f * sx, 19.8f * sy),
    )
}

private fun DrawScope.drawHeartIcon(tint: Color, sx: Float, sy: Float) {
    val heart = Path().apply {
        moveTo(12.0f * sx, 20.8f * sy)
        cubicTo(5.2f * sx, 16.2f * sy, 2.5f * sx, 12.2f * sy, 2.5f * sx, 8.4f * sy)
        cubicTo(2.5f * sx, 5.2f * sy, 4.9f * sx, 3.2f * sy, 7.8f * sx, 3.2f * sy)
        cubicTo(9.7f * sx, 3.2f * sy, 11.2f * sx, 4.2f * sy, 12.0f * sx, 5.8f * sy)
        cubicTo(12.8f * sx, 4.2f * sy, 14.3f * sx, 3.2f * sy, 16.2f * sx, 3.2f * sy)
        cubicTo(19.1f * sx, 3.2f * sy, 21.5f * sx, 5.2f * sy, 21.5f * sx, 8.4f * sy)
        cubicTo(21.5f * sx, 12.2f * sy, 18.8f * sx, 16.2f * sy, 12.0f * sx, 20.8f * sy)
        close()
    }
    drawPath(heart, color = tint)
}

private fun DrawScope.drawFlameIcon(tint: Color, sx: Float, sy: Float) {
    val flame = Path().apply {
        fillType = PathFillType.EvenOdd
        moveTo(12.2f * sx, 2.0f * sy)
        cubicTo(16.6f * sx, 6.2f * sy, 19.8f * sx, 9.8f * sy, 19.8f * sx, 14.2f * sy)
        cubicTo(19.8f * sx, 18.7f * sy, 16.3f * sx, 22.0f * sy, 12.0f * sx, 22.0f * sy)
        cubicTo(7.7f * sx, 22.0f * sy, 4.2f * sx, 18.7f * sy, 4.2f * sx, 14.2f * sy)
        cubicTo(4.2f * sx, 11.4f * sy, 5.6f * sx, 8.8f * sy, 7.6f * sx, 7.0f * sy)
        cubicTo(7.4f * sx, 9.2f * sy, 8.4f * sx, 10.6f * sy, 9.5f * sx, 10.6f * sy)
        cubicTo(9.2f * sx, 7.4f * sy, 10.4f * sx, 4.4f * sy, 12.2f * sx, 2.0f * sy)
        close()
        // inner cutout
        moveTo(12.0f * sx, 13.0f * sy)
        cubicTo(13.8f * sx, 14.6f * sy, 14.6f * sx, 16.0f * sy, 14.6f * sx, 17.3f * sy)
        cubicTo(14.6f * sx, 18.9f * sy, 13.5f * sx, 20.0f * sy, 12.0f * sx, 20.0f * sy)
        cubicTo(10.5f * sx, 20.0f * sy, 9.4f * sx, 18.9f * sy, 9.4f * sx, 17.3f * sy)
        cubicTo(9.4f * sx, 16.0f * sy, 10.2f * sx, 14.6f * sy, 12.0f * sx, 13.0f * sy)
        close()
    }
    drawPath(flame, color = tint)
}

private fun DrawScope.drawDropIcon(tint: Color, sx: Float, sy: Float) {
    val drop = Path().apply {
        fillType = PathFillType.EvenOdd
        moveTo(12.0f * sx, 2.2f * sy)
        cubicTo(15.8f * sx, 7.2f * sy, 19.2f * sx, 10.8f * sy, 19.2f * sx, 14.8f * sy)
        cubicTo(19.2f * sx, 18.8f * sy, 16.0f * sx, 21.8f * sy, 12.0f * sx, 21.8f * sy)
        cubicTo(8.0f * sx, 21.8f * sy, 4.8f * sx, 18.8f * sy, 4.8f * sx, 14.8f * sy)
        cubicTo(4.8f * sx, 10.8f * sy, 8.2f * sx, 7.2f * sy, 12.0f * sx, 2.2f * sy)
        close()
        // specular highlight cutout
        addOval(Rect(7.4f * sx, 13.4f * sy, 9.6f * sx, 17.2f * sy))
    }
    drawPath(drop, color = tint)
}

private fun DrawScope.drawSkullIcon(tint: Color, sx: Float, sy: Float) {
    val skull = Path().apply {
        fillType = PathFillType.EvenOdd
        moveTo(12.0f * sx, 2.5f * sy)
        cubicTo(6.8f * sx, 2.5f * sy, 3.2f * sx, 6.0f * sy, 3.2f * sx, 10.8f * sy)
        cubicTo(3.2f * sx, 13.8f * sy, 4.7f * sx, 15.9f * sy, 7.2f * sx, 17.0f * sy)
        lineTo(7.2f * sx, 20.5f * sy)
        lineTo(10.0f * sx, 20.5f * sy)
        lineTo(10.0f * sx, 18.8f * sy)
        lineTo(11.3f * sx, 18.8f * sy)
        lineTo(11.3f * sx, 20.5f * sy)
        lineTo(12.7f * sx, 20.5f * sy)
        lineTo(12.7f * sx, 18.8f * sy)
        lineTo(14.0f * sx, 18.8f * sy)
        lineTo(14.0f * sx, 20.5f * sy)
        lineTo(16.8f * sx, 20.5f * sy)
        lineTo(16.8f * sx, 17.0f * sy)
        cubicTo(19.3f * sx, 15.9f * sy, 20.8f * sx, 13.8f * sy, 20.8f * sx, 10.8f * sy)
        cubicTo(20.8f * sx, 6.0f * sy, 17.2f * sx, 2.5f * sy, 12.0f * sx, 2.5f * sy)
        close()
        // eyes
        addOval(Rect(6.4f * sx, 9.0f * sy, 10.4f * sx, 13.0f * sy))
        addOval(Rect(13.6f * sx, 9.0f * sy, 17.6f * sx, 13.0f * sy))
        // nose
        moveTo(12.0f * sx, 13.3f * sy)
        lineTo(10.7f * sx, 15.6f * sy)
        lineTo(13.3f * sx, 15.6f * sy)
        close()
    }
    drawPath(skull, color = tint)
}

private fun DrawScope.drawMoonIcon(tint: Color, sx: Float, sy: Float) {
    val moon = Path().apply {
        moveTo(14.6f * sx, 3.0f * sy)
        cubicTo(8.3f * sx, 3.0f * sy, 3.4f * sx, 7.6f * sy, 3.4f * sx, 13.2f * sy)
        cubicTo(3.4f * sx, 18.4f * sy, 7.9f * sx, 21.8f * sy, 13.2f * sx, 21.6f * sy)
        cubicTo(16.6f * sx, 21.4f * sy, 19.6f * sx, 19.6f * sy, 21.0f * sx, 16.8f * sy)
        cubicTo(18.6f * sx, 17.5f * sy, 16.0f * sx, 17.0f * sy, 13.9f * sx, 15.3f * sy)
        cubicTo(10.9f * sx, 12.8f * sy, 10.5f * sx, 7.6f * sy, 14.6f * sx, 3.0f * sy)
        close()
    }
    drawPath(moon, color = tint)
}

private fun DrawScope.drawBoltIcon(tint: Color, sx: Float, sy: Float) {
    val bolt = Path().apply {
        moveTo(14.0f * sx, 1.8f * sy)
        lineTo(4.8f * sx, 13.2f * sy)
        lineTo(11.3f * sx, 13.2f * sy)
        lineTo(9.8f * sx, 22.2f * sy)
        lineTo(19.4f * sx, 10.4f * sy)
        lineTo(12.8f * sx, 10.4f * sy)
        close()
    }
    drawPath(bolt, color = tint)
}

private fun DrawScope.drawStarIcon(tint: Color, sx: Float, sy: Float) {
    val star = Path().apply {
        val cx = 12.0f
        val cy = 12.2f
        val outerR = 9.8f
        val innerR = 4.3f
        for (i in 0 until 10) {
            val angle = -PI / 2.0 + i * PI / 5.0
            val r = if (i % 2 == 0) outerR else innerR
            val x = (cx + r * cos(angle).toFloat()) * sx
            val y = (cy + r * sin(angle).toFloat()) * sy
            if (i == 0) moveTo(x, y) else lineTo(x, y)
        }
        close()
    }
    drawPath(star, color = tint)
}

private fun DrawScope.drawMushroomIcon(tint: Color, sx: Float, sy: Float) {
    val cap = Path().apply {
        fillType = PathFillType.EvenOdd
        moveTo(2.8f * sx, 13.5f * sy)
        cubicTo(2.8f * sx, 7.0f * sy, 6.8f * sx, 3.0f * sy, 12.0f * sx, 3.0f * sy)
        cubicTo(17.2f * sx, 3.0f * sy, 21.2f * sx, 7.0f * sy, 21.2f * sx, 13.5f * sy)
        close()
        addOval(Rect(6.2f * sx, 7.4f * sy, 9.2f * sx, 10.4f * sy))
        addOval(Rect(14.0f * sx, 6.4f * sy, 16.8f * sx, 9.2f * sy))
        addOval(Rect(11.2f * sx, 10.0f * sy, 13.6f * sx, 12.4f * sy))
    }
    drawPath(cap, color = tint)
    val stem = Path().apply {
        moveTo(8.8f * sx, 14.2f * sy)
        lineTo(15.2f * sx, 14.2f * sy)
        lineTo(15.8f * sx, 20.6f * sy)
        cubicTo(15.8f * sx, 21.4f * sy, 14.2f * sx, 21.8f * sy, 12.0f * sx, 21.8f * sy)
        cubicTo(9.8f * sx, 21.8f * sy, 8.2f * sx, 21.4f * sy, 8.2f * sx, 20.6f * sy)
        close()
    }
    drawPath(stem, color = tint)
}

private fun DrawScope.drawCrownIcon(tint: Color, sx: Float, sy: Float) {
    val crown = Path().apply {
        moveTo(2.6f * sx, 17.8f * sy)
        lineTo(2.6f * sx, 7.2f * sy)
        lineTo(7.8f * sx, 11.6f * sy)
        lineTo(12.0f * sx, 4.6f * sy)
        lineTo(16.2f * sx, 11.6f * sy)
        lineTo(21.4f * sx, 7.2f * sy)
        lineTo(21.4f * sx, 17.8f * sy)
        close()
        addRect(Rect(2.6f * sx, 19.2f * sy, 21.4f * sx, 21.4f * sy))
    }
    drawPath(crown, color = tint)
}

private fun DrawScope.drawShieldIcon(tint: Color, sx: Float, sy: Float) {
    val shield = Path().apply {
        fillType = PathFillType.EvenOdd
        moveTo(12.0f * sx, 2.4f * sy)
        lineTo(20.4f * sx, 5.6f * sy)
        lineTo(20.4f * sx, 11.6f * sy)
        cubicTo(20.4f * sx, 16.4f * sy, 16.8f * sx, 20.0f * sy, 12.0f * sx, 21.8f * sy)
        cubicTo(7.2f * sx, 20.0f * sy, 3.6f * sx, 16.4f * sy, 3.6f * sx, 11.6f * sy)
        lineTo(3.6f * sx, 5.6f * sy)
        close()
        moveTo(12.0f * sx, 6.2f * sy)
        lineTo(16.6f * sx, 8.0f * sy)
        lineTo(16.6f * sx, 11.5f * sy)
        cubicTo(16.6f * sx, 14.3f * sy, 14.7f * sx, 16.6f * sy, 12.0f * sx, 17.8f * sy)
        close()
    }
    drawPath(shield, color = tint)
}

private fun DrawScope.drawGemIcon(tint: Color, sx: Float, sy: Float) {
    val gem = Path().apply {
        fillType = PathFillType.EvenOdd
        moveTo(6.8f * sx, 3.6f * sy)
        lineTo(17.2f * sx, 3.6f * sy)
        lineTo(21.6f * sx, 9.4f * sy)
        lineTo(12.0f * sx, 21.2f * sy)
        lineTo(2.4f * sx, 9.4f * sy)
        close()
        // facet highlight cutout
        moveTo(9.2f * sx, 6.0f * sy)
        lineTo(14.8f * sx, 6.0f * sy)
        lineTo(16.2f * sx, 9.2f * sy)
        lineTo(7.8f * sx, 9.2f * sy)
        close()
    }
    drawPath(gem, color = tint)
}

private fun DrawScope.drawCatIcon(tint: Color, sx: Float, sy: Float) {
    val cat = Path().apply {
        fillType = PathFillType.EvenOdd
        moveTo(4.0f * sx, 3.6f * sy)
        lineTo(9.2f * sx, 7.2f * sy)
        lineTo(14.8f * sx, 7.2f * sy)
        lineTo(20.0f * sx, 3.6f * sy)
        lineTo(20.4f * sx, 13.0f * sy)
        cubicTo(20.4f * sx, 17.6f * sy, 16.8f * sx, 20.8f * sy, 12.0f * sx, 20.8f * sy)
        cubicTo(7.2f * sx, 20.8f * sy, 3.6f * sx, 17.6f * sy, 3.6f * sx, 13.0f * sy)
        close()
        // eyes
        addOval(Rect(7.2f * sx, 11.4f * sy, 10.0f * sx, 14.2f * sy))
        addOval(Rect(14.0f * sx, 11.4f * sy, 16.8f * sx, 14.2f * sy))
        // nose
        moveTo(10.8f * sx, 15.2f * sy)
        lineTo(13.2f * sx, 15.2f * sy)
        lineTo(12.0f * sx, 16.8f * sy)
        close()
    }
    drawPath(cat, color = tint)
}

private fun DrawScope.drawGamepadIcon(tint: Color, sx: Float, sy: Float) {
    val pad = Path().apply {
        fillType = PathFillType.EvenOdd
        moveTo(6.4f * sx, 6.8f * sy)
        lineTo(17.6f * sx, 6.8f * sy)
        cubicTo(20.4f * sx, 6.8f * sy, 22.0f * sx, 9.2f * sy, 21.8f * sx, 13.0f * sy)
        lineTo(21.2f * sx, 17.4f * sy)
        cubicTo(20.9f * sx, 19.2f * sy, 19.0f * sx, 19.8f * sy, 17.6f * sx, 18.4f * sy)
        lineTo(15.4f * sx, 16.2f * sy)
        lineTo(8.6f * sx, 16.2f * sy)
        lineTo(6.4f * sx, 18.4f * sy)
        cubicTo(5.0f * sx, 19.8f * sy, 3.1f * sx, 19.2f * sy, 2.8f * sx, 17.4f * sy)
        lineTo(2.2f * sx, 13.0f * sy)
        cubicTo(2.0f * sx, 9.2f * sy, 3.6f * sx, 6.8f * sy, 6.4f * sx, 6.8f * sy)
        close()
        // d-pad cutout
        addRect(Rect(5.2f * sx, 10.8f * sy, 9.8f * sx, 12.6f * sy))
        addRect(Rect(6.6f * sx, 9.4f * sy, 8.4f * sx, 14.0f * sy))
        // action buttons
        addOval(Rect(14.8f * sx, 9.2f * sy, 17.0f * sx, 11.4f * sy))
        addOval(Rect(17.0f * sx, 11.6f * sy, 19.2f * sx, 13.8f * sy))
    }
    drawPath(pad, color = tint)
}

private fun DrawScope.drawRocketIcon(tint: Color, sx: Float, sy: Float) {
    val body = Path().apply {
        fillType = PathFillType.EvenOdd
        moveTo(12.0f * sx, 2.0f * sy)
        cubicTo(15.6f * sx, 5.2f * sy, 16.8f * sx, 9.6f * sy, 16.4f * sx, 15.8f * sy)
        lineTo(7.6f * sx, 15.8f * sy)
        cubicTo(7.2f * sx, 9.6f * sy, 8.4f * sx, 5.2f * sy, 12.0f * sx, 2.0f * sy)
        close()
        // window cutout
        addOval(Rect(10.0f * sx, 8.4f * sy, 14.0f * sx, 12.4f * sy))
    }
    drawPath(body, color = tint)
    val finsAndFlame = Path().apply {
        // left fin
        moveTo(7.6f * sx, 12.4f * sy)
        lineTo(3.6f * sx, 17.2f * sy)
        lineTo(7.6f * sx, 16.4f * sy)
        close()
        // right fin
        moveTo(16.4f * sx, 12.4f * sy)
        lineTo(20.4f * sx, 17.2f * sy)
        lineTo(16.4f * sx, 16.4f * sy)
        close()
        // exhaust flame
        moveTo(9.8f * sx, 17.0f * sy)
        lineTo(14.2f * sx, 17.0f * sy)
        lineTo(12.0f * sx, 22.0f * sy)
        close()
    }
    drawPath(finsAndFlame, color = tint)
}