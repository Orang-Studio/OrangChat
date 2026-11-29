package lt.oranges.orangchat.ui.components

import androidx.annotation.DrawableRes
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntRect
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.window.Popup
import androidx.compose.ui.window.PopupPositionProvider
import androidx.compose.ui.window.PopupProperties
import lt.oranges.orangchat.R
import lt.oranges.orangchat.ui.theme.OrangTheme
import lt.oranges.orangchat.util.absoluteUrl

enum class Badge(
    val slug: String,
    val label: String,
    val description: String,
    @DrawableRes val drawableRes: Int,
) {
    BETA("beta", "Beta", "Here since the beta.", R.drawable.ic_badge_beta),
    FOUNDER("founder", "Founder", "Was here at the very beginning.", R.drawable.ic_badge_founder),
    DEVELOPER("developer", "Developer", "Builds and maintains OrangChat.", R.drawable.ic_badge_developer),
    BUGHUNTER("bughunter", "Bug Hunter", "Tracked down bugs in OrangChat.", R.drawable.ic_badge_bughunter),
    CONTRIBUTOR("contributor", "Contributor", "Contributed to OrangChat.", R.drawable.ic_badge_contributor),
    BONFIRE("bonfire", "Bonfire", "Was there for the bonfire.", R.drawable.ic_badge_bonfire),
    BOT("bot", "Bot", "An automated account.", R.drawable.ic_badge_bot);

    val imageUrl: String? get() = absoluteUrl("/badges/$slug.svg")

    companion object {
        fun resolve(slugs: List<String>): List<Badge> =
            entries.filter { it.slug in slugs }
    }
}

private class BadgePopupPositionProvider(private val gapPx: Int) : PopupPositionProvider {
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

@OptIn(ExperimentalLayoutApi::class)
@Composable
fun ProfileBadges(
    badges: List<String>,
    modifier: Modifier = Modifier,
    pillContainer: Boolean = true,
) {
    val resolved = Badge.resolve(badges)
    if (resolved.isEmpty()) return
    val c = OrangTheme.colors
    var selectedBadge by remember(resolved) { mutableStateOf<Badge?>(null) }
    val gapPx = with(LocalDensity.current) { 6.dp.roundToPx() }
    val popupPosition = remember(gapPx) { BadgePopupPositionProvider(gapPx) }
    val pillShape = RoundedCornerShape(8.dp)

    val containerMod = if (pillContainer) {
        modifier
            .clip(pillShape)
            .background(c.surface1, pillShape)
            .border(1.dp, c.borderStrong, pillShape)
            .padding(horizontal = 8.dp, vertical = 5.dp)
    } else {
        modifier
    }

    FlowRow(
        modifier = containerMod,
        horizontalArrangement = Arrangement.spacedBy(5.dp),
        verticalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        resolved.forEach { badge ->
            Box {
                Image(
                    painter = painterResource(badge.drawableRes),
                    contentDescription = "${badge.label}: ${badge.description}",
                    modifier = Modifier
                        .size(20.dp)
                        .clickable(role = Role.Button) {
                            selectedBadge = badge.takeUnless { selectedBadge == badge }
                        },
                )

                if (selectedBadge == badge) {
                    Popup(
                        popupPositionProvider = popupPosition,
                        onDismissRequest = { selectedBadge = null },
                        properties = PopupProperties(
                            focusable = true,
                            dismissOnBackPress = true,
                            dismissOnClickOutside = true,
                        ),
                    ) {
                        val shape = RoundedCornerShape(6.dp)
                        Row(
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                            modifier = Modifier
                                .widthIn(max = 240.dp)
                                .background(c.surface3, shape)
                                .border(1.dp, c.borderStrong, shape)
                                .padding(horizontal = 10.dp, vertical = 7.dp),
                        ) {
                            Image(
                                painter = painterResource(badge.drawableRes),
                                contentDescription = null,
                                modifier = Modifier.size(22.dp),
                            )
                            Column(verticalArrangement = Arrangement.spacedBy(1.dp)) {
                                Text(
                                    text = badge.label,
                                    color = c.ink,
                                    fontSize = 12.sp,
                                    fontWeight = FontWeight.SemiBold,
                                )
                                Text(
                                    text = badge.description,
                                    color = c.inkMuted,
                                    fontSize = 11.sp,
                                )
                            }
                        }
                    }
                }
            }
        }
    }
}