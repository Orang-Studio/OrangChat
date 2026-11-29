package lt.oranges.orangchat.feature.profile

import androidx.compose.runtime.LaunchedEffect
import android.annotation.SuppressLint
import android.content.Intent
import android.graphics.Color as AndroidColor
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import lt.oranges.orangchat.R
import lt.oranges.orangchat.data.model.PresenceStatus
import lt.oranges.orangchat.data.model.ProfileWidgetDefinition
import lt.oranges.orangchat.data.model.User
import lt.oranges.orangchat.ui.theme.OrangTheme
import lt.oranges.orangchat.util.AppStrings
import java.io.ByteArrayInputStream
import java.util.concurrent.ConcurrentHashMap

private const val ESTIMATED_CARD_HEIGHT_DP = 240
private const val HEIGHT_POLL_ATTEMPTS = 50
private const val HEIGHT_POLL_INTERVAL_MS = 40L

private object ProfileCardHeightCache {
    private val heights = ConcurrentHashMap<String, Int>()

    fun get(key: String): Int = heights[key] ?: 0
    fun put(key: String, heightDp: Int) { heights[key] = heightDp }
}

@SuppressLint("SetJavaScriptEnabled")
@Composable
fun ProfileCardWebView(
    user: User,
    modifier: Modifier = Modifier,
    presence: PresenceStatus? = null,
    definitions: Map<String, ProfileWidgetDefinition> = emptyMap(),
) {
    val context = LocalContext.current
    val colors = OrangTheme.colors
    val aboutMeLabel = AppStrings.get(context, R.string.catalog_about_me_e3ba4ef3)
    val memberSinceLabel = AppStrings.get(context, R.string.catalog_member_since_f425b08f)
    val nameFont = LocalNameFonts.current[user.nameFont]
    val faces = remember(nameFont) {
        nameFont?.cssFamily?.takeIf { it.isNotBlank() }?.let { nameFontFaces(context, it) }
    }
    val card = remember(user, presence, colors, aboutMeLabel, memberSinceLabel, definitions, nameFont, faces) {
        buildProfileCardHtml(user, colors, aboutMeLabel, memberSinceLabel, presence, definitions, nameFont, faces)
    }
    val widthDp = context.resources.configuration.screenWidthDp
    val contentVersion = remember(
        user,
        presence,
        colors,
        aboutMeLabel,
        memberSinceLabel,
        definitions,
        nameFont,
        faces,
    ) {
        listOf(
            user,
            presence,
            colors,
            aboutMeLabel,
            memberSinceLabel,
            definitions,
            nameFont,
            faces,
        ).hashCode()
    }
    val heightKey = "${user.id}:$widthDp:$contentVersion"
    val loadKey = "$widthDp:${card.html.hashCode()}"
    var heightDp by remember { mutableIntStateOf(ProfileCardHeightCache.get(heightKey)) }
    LaunchedEffect(heightKey) {
        ProfileCardHeightCache.get(heightKey).takeIf { it > 0 }?.let { heightDp = it }
    }

    AndroidView(
        modifier = modifier
            .fillMaxWidth()
            .height(if (heightDp > 0) heightDp.dp else ESTIMATED_CARD_HEIGHT_DP.dp)
            .alpha(if (heightDp > 0) 1f else 0f),
        factory = { context ->
            WebView(context).apply {
                setBackgroundColor(AndroidColor.TRANSPARENT)
                isVerticalScrollBarEnabled = false
                isHorizontalScrollBarEnabled = false
                isFocusable = false
                overScrollMode = WebView.OVER_SCROLL_NEVER
                settings.apply {
                    javaScriptEnabled = true
                    domStorageEnabled = false
                    allowFileAccess = false
                    allowContentAccess = false
                    cacheMode = WebSettings.LOAD_DEFAULT
                    mediaPlaybackRequiresUserGesture = true
                    mixedContentMode = WebSettings.MIXED_CONTENT_NEVER_ALLOW
                }
            }
        },
        update = { view ->
            val client = ProfileCardWebViewClient(
                allowlist = card.requestAllowlist,
                onHeight = { measured ->
                    if (measured > 0) {
                        ProfileCardHeightCache.put(heightKey, measured)
                        if (measured != heightDp) heightDp = measured
                    }
                },
            )
            view.webViewClient = client
            if (view.tag != loadKey) {
                view.tag = loadKey
                view.loadDataWithBaseURL(null, card.html, "text/html", "utf-8", null)
            }
        },
        onRelease = { it.destroy() },
    )
}

private class ProfileCardWebViewClient(
    private val allowlist: Set<String>,
    private val onHeight: (Int) -> Unit,
) : WebViewClient() {
    override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean {
        val url = request.url
        if (url.scheme == "http" || url.scheme == "https") {
            runCatching {
                view.context.startActivity(
                    Intent(Intent.ACTION_VIEW, url).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
                )
            }
        }
        return true
    }

    override fun shouldInterceptRequest(view: WebView, request: WebResourceRequest): WebResourceResponse? {
        val url = request.url.toString()
        if (url in allowlist) return null
        return WebResourceResponse("text/plain", "utf-8", ByteArrayInputStream(ByteArray(0)))
    }

    override fun onPageFinished(view: WebView, url: String?) {
        fun poll(attempt: Int) {
            view.evaluateJavascript(
                """(function(){var ready=!document.fonts||document.fonts.status==='loaded';return ready?Math.ceil(document.documentElement.scrollHeight):0;})()""",
            ) { raw ->
                val measured = raw.trim().trim('"').toIntOrNull() ?: 0
                if (measured > 0) {
                    onHeight(measured)
                } else if (attempt < HEIGHT_POLL_ATTEMPTS) {
                    view.postDelayed({ poll(attempt + 1) }, HEIGHT_POLL_INTERVAL_MS)
                } else {
                    onHeight(view.contentHeight)
                }
            }
        }
        poll(0)
    }
}