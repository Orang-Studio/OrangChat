package lt.oranges.orangchat.feature.chat

import android.content.Context
import android.graphics.BitmapFactory
import android.net.Uri
import android.widget.Toast
import androidx.activity.compose.BackHandler
import androidx.compose.animation.core.animate
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.draggable
import androidx.compose.foundation.gestures.rememberDraggableState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraintsScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.staggeredgrid.LazyVerticalStaggeredGrid
import androidx.compose.foundation.lazy.staggeredgrid.StaggeredGridCells
import androidx.compose.foundation.lazy.staggeredgrid.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.Backspace
import androidx.compose.material.icons.filled.Bookmark
import androidx.compose.material.icons.filled.BookmarkBorder
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.History
import androidx.compose.material.icons.filled.Search
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.LocalTextStyle
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.input.nestedscroll.NestedScrollConnection
import androidx.compose.ui.input.nestedscroll.NestedScrollSource
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.Velocity
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.hilt.navigation.compose.hiltViewModel
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import coil.compose.AsyncImage
import dagger.hilt.android.lifecycle.HiltViewModel
import dagger.hilt.android.qualifiers.ApplicationContext
import java.io.File
import java.io.IOException
import java.util.UUID
import javax.inject.Inject
import javax.inject.Named
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.serialization.Serializable
import lt.oranges.orangchat.BuildConfig
import lt.oranges.orangchat.R
import lt.oranges.orangchat.ui.components.Text
import lt.oranges.orangchat.ui.theme.OrangRadius
import lt.oranges.orangchat.ui.theme.OrangTheme
import lt.oranges.orangchat.util.AppStrings
import lt.oranges.orangchat.util.EmojiRef
import lt.oranges.orangchat.util.EmojiSearch
import lt.oranges.orangchat.util.EmojiTokens
import lt.oranges.orangchat.util.absoluteUrl
import okhttp3.HttpUrl.Companion.toHttpUrl
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import org.json.JSONObject

@Serializable
data class KlipyGif(
    val slug: String,
    val title: String,
    val previewUrl: String,
    val url: String,
    val width: Int,
    val height: Int,
    val savedAt: Long = 0,
    val pending: Boolean = false,
    val file: FavoriteGifFile? = null,
)

data class KlipyGifState(
    val loading: Boolean = false,
    val gifs: List<KlipyGif> = emptyList(),
    val error: String? = null,
)

@HiltViewModel
class KlipyGifViewModel @Inject constructor(
    @ApplicationContext private val context: Context,
    @Named("klipy") private val client: OkHttpClient,
    private val favoritesStore: GifFavoritesStore,
    private val recentEmojiStore: RecentEmojiStore,
    private val apiClient: OkHttpClient,
) : ViewModel() {
    private val mutableState = MutableStateFlow(KlipyGifState())
    val state = mutableState.asStateFlow()
    val favorites = favoritesStore.favorites
    val recentEmojis = recentEmojiStore.recent
    private var requestJob: Job? = null

    init {
        favoritesStore.sync()
    }

    fun toggleFavorite(gif: KlipyGif) = favoritesStore.toggle(gif)

    private val mutableConverting = MutableStateFlow<Set<String>>(emptySet())
    val converting = mutableConverting.asStateFlow()

    fun saveImageAsGif(key: String, sourceUrl: String, title: String) {
        if (key in mutableConverting.value) return
        mutableConverting.update { it + key }
        viewModelScope.launch {
            try {
                val gif = withContext(kotlinx.coroutines.Dispatchers.IO) {
                    val file = File(favoritesStore.localDir.apply { mkdirs() }, "${UUID.randomUUID()}.gif")
                    file.writeBytes(GifEncoder.toStillGif(readSource(sourceUrl)))
                    val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
                    BitmapFactory.decodeFile(file.path, bounds)
                    val url = Uri.fromFile(file).toString()
                    KlipyGif(key, title, url, url, bounds.outWidth, bounds.outHeight)
                }
                favoritesStore.toggle(gif)
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (_: Exception) {
                Toast.makeText(
                    context,
                    AppStrings.get(context, R.string.catalog_couldn_t_save_as_gif_a0528b15),
                    Toast.LENGTH_SHORT,
                ).show()
            } finally {
                mutableConverting.update { it - key }
            }
        }
    }

    private fun readSource(url: String): ByteArray {
        if (!url.startsWith("http")) {
            return context.contentResolver.openInputStream(Uri.parse(url))?.use { it.readBytes() }
                ?: throw IOException("Unreadable image")
        }
        apiClient.newCall(Request.Builder().url(url).get().build()).execute().use { response ->
            if (!response.isSuccessful) throw IOException("Image returned ${response.code}")
            return response.body?.bytes() ?: throw IOException("Empty image")
        }
    }

    fun recordEmoji(insert: String) = recentEmojiStore.record(insert)
    private val customerId: String by lazy {
        val preferences = context.getSharedPreferences("klipy", Context.MODE_PRIVATE)
        preferences.getString("customer_id", null) ?: UUID.randomUUID().toString().also {
            preferences.edit().putString("customer_id", it).apply()
        }
    }

    fun search(query: String) {
        requestJob?.cancel()
        requestJob = viewModelScope.launch {
            if (query.isNotBlank()) delay(300)
            mutableState.value = mutableState.value.copy(loading = true, error = null)
            try {
                mutableState.value = KlipyGifState(gifs = load(query.trim()))
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (_: Exception) {
                mutableState.value = KlipyGifState(
                    error = if (BuildConfig.KLIPY_API_KEY.isBlank()) "GIF search is not configured"
                    else AppStrings.get(context, R.string.catalog_couldn_t_load_gifs_e47c284a),
                )
            }
        }
    }

    fun recordShare(gif: KlipyGif) {
        if (BuildConfig.KLIPY_API_KEY.isBlank()) return
        viewModelScope.launch {
            withContext(kotlinx.coroutines.Dispatchers.IO) {
                val body = JSONObject().put("customer_id", customerId).toString()
                    .toRequestBody("application/json".toMediaType())
                val request = Request.Builder()
                    .url(apiUrl("share/${gif.slug}"))
                    .post(body)
                    .build()
                runCatching { client.newCall(request).execute().close() }
            }
        }
    }

    private suspend fun load(query: String): List<KlipyGif> =
        withContext(kotlinx.coroutines.Dispatchers.IO) {
            if (BuildConfig.KLIPY_API_KEY.isBlank()) throw IOException("Missing KLIPY key")
            val endpoint = if (query.isBlank()) "trending" else "search"
            val url = apiUrl(endpoint).toHttpUrl().newBuilder()
                .addQueryParameter("page", "1")
                .addQueryParameter("per_page", "30")
                .apply { if (query.isNotBlank()) addQueryParameter("q", query) }
                .build()
            val request = Request.Builder().url(url).get().build()
            client.newCall(request).execute().use { response ->
                if (!response.isSuccessful) throw IOException("KLIPY returned ${response.code}")
                parse(response.body?.string().orEmpty())
            }
        }

    private fun apiUrl(endpoint: String) =
        "https://api.klipy.com/api/v1/${BuildConfig.KLIPY_API_KEY}/gifs/$endpoint"

    private fun parse(body: String): List<KlipyGif> {
        val items = JSONObject(body).optJSONObject("data")?.optJSONArray("data")
            ?: return emptyList()
        return buildList {
            for (index in 0 until items.length()) {
                val item = items.optJSONObject(index) ?: continue
                if (item.optString("type") != "gif") continue
                val slug = item.optString("slug").takeIf(String::isNotBlank) ?: continue
                val file = item.optJSONObject("file") ?: continue
                val preview = gifFile(file, listOf("sm", "xs", "md", "hd")) ?: continue
                val full = gifFile(file, listOf("md", "hd", "sm", "xs")) ?: continue
                add(
                    KlipyGif(
                        slug = slug,
                        title = item.optString("title").ifBlank { "GIF" },
                        previewUrl = preview.url,
                        url = full.url,
                        width = full.width.coerceAtLeast(1),
                        height = full.height.coerceAtLeast(1),
                    ),
                )
            }
        }
    }

    private data class GifFile(val url: String, val width: Int, val height: Int)

    private fun gifFile(file: JSONObject, sizes: List<String>): GifFile? {
        for (size in sizes) {
            val gif = file.optJSONObject(size)?.optJSONObject("gif") ?: continue
            val url = gif.optString("url")
            if (url.isNotBlank()) return GifFile(url, gif.optInt("width", 1), gif.optInt("height", 1))
        }
        return null
    }
}

typealias ChatOverlay = @Composable BoxWithConstraintsScope.() -> Unit

data class CustomEmojiGroup(
    val serverId: String,
    val name: String,
    val iconUrl: String?,
    val emojis: List<EmojiRef>,
)

@Composable
fun ExpressionPickerPanel(
    collapsedHeight: Dp,
    maxHeight: Dp,
    onDismiss: () -> Unit,
    gifsEnabled: Boolean,
    onEmoji: (String) -> Unit,
    onGif: (String) -> Unit,
    onBackspace: () -> Unit,
    customGroups: List<CustomEmojiGroup> = emptyList(),
    modifier: Modifier = Modifier,
    viewModel: KlipyGifViewModel = hiltViewModel(),
) {
    val context = LocalContext.current
    val c = OrangTheme.colors
    var tab by remember { mutableStateOf(PickerTabId.EMOJI) }
    var query by remember { mutableStateOf("") }
    var favQuery by remember { mutableStateOf("") }
    val gifState by viewModel.state.collectAsState()
    val favorites by viewModel.favorites.collectAsState()
    val recentEmojis by viewModel.recentEmojis.collectAsState()
    val density = LocalDensity.current
    val focusManager = LocalFocusManager.current
    val scope = rememberCoroutineScope()
    val max = with(density) { maxHeight.toPx().coerceAtLeast(0f) }
    val collapsed = with(density) { collapsedHeight.toPx().coerceIn(0f, max) }
    val bounds by rememberUpdatedState(PickerBounds(collapsed, max))
    val dismiss by rememberUpdatedState(onDismiss)
    val drawer = remember(scope, density, focusManager) {
        PickerDrawer(
            scope = scope,
            bounds = { bounds },
            flingThreshold = FLING_DP_PER_SEC * density.density,
            clearFocus = { focusManager.clearFocus() },
            dismiss = { dismiss() },
        )
    }
    val drag = rememberDraggableState { delta -> drawer.dragBy(delta) }

    LaunchedEffect(Unit) { focusManager.clearFocus() }
    BackHandler(onBack = onDismiss)

    LaunchedEffect(tab, query, gifsEnabled) {
        if (tab == PickerTabId.GIFS && gifsEnabled) viewModel.search(query)
    }

    val sendGif: (KlipyGif) -> Unit = { gif ->
        viewModel.recordShare(gif)
        onGif(gif.url)
        onDismiss()
    }

    Column(
        modifier = modifier
            .fillMaxWidth()
            .height(with(density) { drawer.height.toDp() })
            .nestedScroll(drawer)
            .background(c.surface2, RoundedCornerShape(topStart = 20.dp, topEnd = 20.dp))
            .clipToBounds()
            .padding(horizontal = 10.dp),
    ) {
        Column(
            Modifier.draggable(
                drag,
                Orientation.Vertical,
                onDragStopped = { velocity -> drawer.release(velocity) },
            ),
        ) {
            Box(
                Modifier
                    .padding(vertical = 8.dp)
                    .size(width = 36.dp, height = 4.dp)
                    .background(c.inkMuted.copy(alpha = 0.4f), CircleShape)
                    .align(Alignment.CenterHorizontally),
            )
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(c.surface1, RoundedCornerShape(OrangRadius.xl3))
                    .padding(4.dp),
            ) {
                PickerTab(
                    AppStrings.get(context, R.string.catalog_emoji_5090a9e7),
                    tab == PickerTabId.EMOJI,
                    Modifier.weight(1f),
                ) {
                    tab = PickerTabId.EMOJI
                }
                if (gifsEnabled) {
                    PickerTab(
                        AppStrings.get(context, R.string.catalog_gifs_e98d00db),
                        tab == PickerTabId.GIFS,
                        Modifier.weight(1f),
                    ) {
                        tab = PickerTabId.GIFS
                    }
                    PickerTab(
                        AppStrings.get(context, R.string.catalog_favorite_gifs_109d1438),
                        tab == PickerTabId.FAVORITES,
                        Modifier.weight(1f),
                    ) {
                        tab = PickerTabId.FAVORITES
                    }
                }
            }
        }

        when {
            tab == PickerTabId.EMOJI || !gifsEnabled -> {
                EmojiPickerPanel(
                    groups = customGroups,
                    recent = recentEmojis,
                    onPick = { insert, _ ->
                        viewModel.recordEmoji(insert)
                        onEmoji(insert)
                    },
                    onBackspace = onBackspace,
                    onSearchFocus = drawer::expand,
                )
            }

            tab == PickerTabId.FAVORITES -> {
                if (favorites.isNotEmpty()) {
                    PickerSearchField(
                        favQuery,
                        AppStrings.get(context, R.string.catalog_search_bce06414) + " " +
                            AppStrings.get(context, R.string.catalog_gifs_e98d00db),
                        drawer::expand,
                    ) { favQuery = it }
                }
                val shownFavorites = remember(favorites, favQuery) {
                    favorites.filter { it.title.contains(favQuery.trim(), ignoreCase = true) }
                }
                Box(Modifier.weight(1f).fillMaxWidth()) {
                    if (favorites.isEmpty()) {
                        Text(
                            AppStrings.get(context, R.string.catalog_no_saved_gifs_yet_tap_the_bookmark_75705898),
                            color = c.inkMuted,
                            fontSize = 12.sp,
                            modifier = Modifier.align(Alignment.Center).padding(24.dp),
                        )
                    } else if (shownFavorites.isEmpty()) {
                        Text(
                            AppStrings.get(context, R.string.catalog_no_gifs_found_0d358df4),
                            color = c.inkMuted,
                            fontSize = 12.sp,
                            modifier = Modifier.align(Alignment.Center),
                        )
                    } else {
                        GifGrid(
                            gifs = shownFavorites,
                            favoriteSlugs = favorites.map { it.slug }.toSet(),
                            onPick = sendGif,
                            onToggleFavorite = viewModel::toggleFavorite,
                        )
                    }
                }
                KlipyCredit()
            }

            else -> {
                PickerSearchField(
                    query,
                    AppStrings.get(context, R.string.catalog_search_klipy_9e867d1a),
                    drawer::expand,
                ) { query = it }
                Box(Modifier.weight(1f).fillMaxWidth()) {
                    when {
                        gifState.loading && gifState.gifs.isEmpty() -> CircularProgressIndicator(
                            color = c.primary,
                            modifier = Modifier.size(28.dp).align(Alignment.Center),
                        )
                        gifState.error != null -> Text(
                            gifState.error.orEmpty(),
                            color = c.danger,
                            fontSize = 12.sp,
                            modifier = Modifier.align(Alignment.Center),
                        )
                        gifState.gifs.isEmpty() -> Text(
                            AppStrings.get(context, R.string.catalog_no_gifs_found_0d358df4),
                            color = c.inkMuted,
                            fontSize = 12.sp,
                            modifier = Modifier.align(Alignment.Center),
                        )
                        else -> GifGrid(
                            gifs = gifState.gifs,
                            favoriteSlugs = favorites.map { it.slug }.toSet(),
                            onPick = sendGif,
                            onToggleFavorite = viewModel::toggleFavorite,
                        )
                    }
                }
                KlipyCredit()
            }
        }
    }
}

private const val FLING_DP_PER_SEC = 1000f

private data class PickerBounds(val collapsed: Float, val max: Float)

private class PickerDrawer(
    private val scope: CoroutineScope,
    private val bounds: () -> PickerBounds,
    private val flingThreshold: Float,
    private val clearFocus: () -> Unit,
    private val dismiss: () -> Unit,
) : NestedScrollConnection {
    // Animate between anchors instead of animating their pixel values. The IME
    // can move either anchor every frame without interrupting an active settle.
    private var position by mutableFloatStateOf(0f) // hidden -1, collapsed 0, expanded 1
    private var animation: Job? = null
    private var dragged = false

    val height: Float
        get() {
            val (collapsed, max) = bounds()
            return if (position < 0f) collapsed * (1f + position)
            else collapsed + (max - collapsed) * position
        }

    fun dragBy(delta: Float): Float {
        val (collapsed, max) = bounds()
        val before = height
        val after = (before - delta).coerceIn(0f, max)
        if (after == before) return 0f
        animation?.cancel()
        dragged = true
        position = when {
            after == max -> 1f
            after < collapsed -> (after - collapsed) / collapsed
            else -> (after - collapsed) / (max - collapsed)
        }
        return before - after
    }

    fun expand() = settle(1f)

    fun release(velocity: Float) {
        val (collapsed, max) = bounds()
        val target = when {
            height < collapsed / 2 || (velocity > flingThreshold && height <= collapsed) -> -1f
            velocity < -flingThreshold -> 1f
            velocity > flingThreshold -> 0f
            height > (collapsed + max) / 2 -> 1f
            else -> 0f
        }
        settle(target)
    }

    private fun settle(target: Float) {
        dragged = false
        animation?.cancel()
        if (target <= 0f) clearFocus()
        animation = scope.launch {
            animate(position, target, animationSpec = tween(220)) { value, _ -> position = value }
            if (target == -1f) dismiss()
        }
    }

    override fun onPreScroll(available: Offset, source: NestedScrollSource): Offset {
        if (available.y >= 0f || height >= bounds().max - 1f) return Offset.Zero
        return Offset(0f, dragBy(available.y))
    }

    override fun onPostScroll(consumed: Offset, available: Offset, source: NestedScrollSource): Offset {
        // Only a direct pull past the top can drag the drawer toward dismissal.
        if (source != NestedScrollSource.UserInput || available.y <= 0f) return Offset.Zero
        return Offset(0f, dragBy(available.y))
    }

    override suspend fun onPreFling(available: Velocity): Velocity {
        if (!dragged) return Velocity.Zero
        if (height >= bounds().max - 1f) {
            position = 1f
            dragged = false
            return Velocity.Zero
        }
        release(available.y)
        return Velocity(0f, available.y)
    }

    override suspend fun onPostFling(consumed: Velocity, available: Velocity): Velocity {
        if (dragged) {
            // A fling can resize the drawer after onPreFling if its bounds change.
            release(available.y)
        } else if (available.y > flingThreshold && height > bounds().collapsed) {
            settle(0f)
        } else {
            return Velocity.Zero
        }
        return Velocity(0f, available.y)
    }
}

@Composable
private fun PickerSearchField(
    value: String,
    placeholder: String,
    onFocus: () -> Unit,
    onChange: (String) -> Unit,
) {
    val c = OrangTheme.colors
    val shape = RoundedCornerShape(18.dp)
    BasicTextField(
        value = value,
        onValueChange = onChange,
        singleLine = true,
        textStyle = LocalTextStyle.current.copy(color = c.ink, fontSize = 14.sp),
        cursorBrush = SolidColor(c.primary),
        modifier = Modifier
            .fillMaxWidth()
            .padding(vertical = 6.dp)
            .height(38.dp)
            .background(c.surface2, shape)
            .border(1.dp, c.border, shape)
            .onFocusChanged { if (it.isFocused) onFocus() },
        decorationBox = { input ->
            Row(
                modifier = Modifier.fillMaxSize().padding(horizontal = 12.dp),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Icon(
                    Icons.Default.Search,
                    contentDescription = null,
                    tint = c.inkMuted,
                    modifier = Modifier.size(16.dp),
                )
                Box(Modifier.weight(1f), contentAlignment = Alignment.CenterStart) {
                    if (value.isEmpty()) {
                        Text(
                            placeholder,
                            color = c.inkMuted,
                            fontSize = 14.sp,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                    }
                    input()
                }
                if (value.isNotEmpty()) {
                    Icon(
                        Icons.Default.Close,
                        contentDescription = AppStrings.get(LocalContext.current, R.string.name_style_clear),
                        tint = c.inkSecondary,
                        modifier = Modifier.size(22.dp)
                            .clip(CircleShape)
                            .background(c.surface4)
                            .clickable { onChange("") }
                            .padding(3.dp),
                    )
                }
            }
        },
    )
}

private enum class PickerTabId { EMOJI, GIFS, FAVORITES }

private sealed interface EmojiSection {
    val title: String
    val count: Int

    data class Custom(
        override val title: String,
        val iconUrl: String?,
        val emojis: List<EmojiRef>,
    ) : EmojiSection {
        override val count get() = emojis.size
    }

    data class Standard(
        override val title: String,
        val emojis: List<String>,
    ) : EmojiSection {
        override val count get() = emojis.size
    }

    data class Recent(
        override val title: String,
        val entries: List<RecentEntry>,
    ) : EmojiSection {
        override val count get() = entries.size
    }
}

private data class RecentEntry(val insert: String, val custom: EmojiRef?)

private val SHORTCODE = Regex("^:([^:\\s]+):$")

private fun recentEntries(
    recent: List<String>,
    groups: List<CustomEmojiGroup>,
): List<RecentEntry> = recent.mapNotNull { insert ->
    val name = SHORTCODE.find(insert)?.groupValues?.get(1)
        ?: return@mapNotNull RecentEntry(insert, null)
    groups.asSequence()
        .flatMap { it.emojis }
        .firstOrNull { it.name.equals(name, ignoreCase = true) }
        ?.let { RecentEntry(insert, it) }
}

data class ReactionPick(val insert: String, val custom: EmojiRef?)

const val QUICK_PICK_COUNT = 6

fun reactionQuickPicks(
    recent: List<String>,
    groups: List<CustomEmojiGroup>,
    limit: Int = QUICK_PICK_COUNT,
): List<ReactionPick> {
    val picks = recentEntries(recent, groups)
        .map { ReactionPick(it.insert, it.custom) }
        .take(limit)
        .toMutableList()
    val seen = picks.mapTo(mutableSetOf()) { it.insert }
    for (emoji in QUICK_EMOJIS) {
        if (picks.size >= limit) break
        if (!seen.add(emoji)) continue
        picks.add(ReactionPick(emoji, null))
    }
    return picks
}

fun reactionValue(pick: ReactionPick): String = pick.custom
    ?.let { EmojiTokens.token(EmojiTokens.Ref(it.animated, it.name, it.id)) }
    ?: pick.insert

private fun emojiSections(
    groups: List<CustomEmojiGroup>,
    recent: List<String>,
    query: String,
): List<EmojiSection> {
    val q = query.trim().lowercase()
    if (q.isEmpty()) {
        val entries = recentEntries(recent, groups)
        return listOfNotNull(
            if (entries.isEmpty()) null else EmojiSection.Recent(RECENT_SECTION, entries),
        ) +
            groups.map { EmojiSection.Custom(it.name, it.iconUrl, it.emojis) } +
            EMOJI_CATEGORIES.map { EmojiSection.Standard(it.name, it.emojis) }
    }
    val custom = groups.mapNotNull { group ->
        val hits = group.emojis.filter { it.name.lowercase().contains(q) }
        if (hits.isEmpty()) null else EmojiSection.Custom(group.name, group.iconUrl, hits)
    }
    val hits = EmojiSearch.search(q, EMOJI_SEARCH_LIMIT).map { it.char }
    return custom + listOfNotNull(
        if (hits.isEmpty()) null else EmojiSection.Standard(SEARCH_SECTION, hits),
    )
}

private const val EMOJI_SEARCH_LIMIT = 64
private const val SEARCH_SECTION = "search"
private const val RECENT_SECTION = "recent"

@Composable
fun ColumnScope.EmojiPickerPanel(
    groups: List<CustomEmojiGroup>,
    recent: List<String>,
    onPick: (String, EmojiRef?) -> Unit,
    onBackspace: (() -> Unit)? = null,
    onSearchFocus: () -> Unit = {},
) {
    val c = OrangTheme.colors
    val context = LocalContext.current
    var query by remember { mutableStateOf("") }
    val openingRecent = remember(groups) { recent }
    val sections = remember(groups, openingRecent, query) {
        emojiSections(groups, openingRecent, query)
    }
    val grid = rememberLazyGridState()
    val scope = rememberCoroutineScope()
    val starts = remember(sections) {
        var index = 0
        sections.map { section -> index.also { index += section.count + 1 } }
    }

    PickerSearchField(
        query,
        AppStrings.get(context, R.string.catalog_search_bce06414) + " " +
            AppStrings.get(context, R.string.catalog_emoji_5090a9e7).lowercase(),
        onSearchFocus,
    ) { query = it }

    LazyVerticalGrid(
        columns = GridCells.Fixed(8),
        state = grid,
        modifier = Modifier.weight(1f).fillMaxWidth(),
    ) {
        sections.forEachIndexed { index, section ->
            item(key = "header-$index", span = { GridItemSpan(maxLineSpan) }) {
                Text(
                    sectionTitle(context, section).uppercase(),
                    color = c.inkMuted,
                    fontSize = 10.sp,
                    fontWeight = FontWeight.SemiBold,
                    modifier = Modifier
                        .fillMaxWidth()
                        .background(c.surface2)
                        .padding(horizontal = 4.dp, vertical = 6.dp),
                )
            }
            when (section) {
                is EmojiSection.Custom -> items(
                    section.emojis,
                    key = { "custom-$index-${it.id}" },
                ) { emoji ->
                    Box(
                        modifier = Modifier
                            .aspectRatio(1f)
                            .clickable { onPick(":${emoji.name}:", emoji) },
                        contentAlignment = Alignment.Center,
                    ) {
                        AsyncImage(
                            model = absoluteUrl(emoji.url),
                            contentDescription = ":${emoji.name}:",
                            modifier = Modifier.size(26.dp),
                        )
                    }
                }

                is EmojiSection.Standard -> items(
                    section.emojis,
                    key = { "standard-$index-$it" },
                ) { emoji ->
                    Box(
                        modifier = Modifier
                            .aspectRatio(1f)
                            .clickable { onPick(emoji, null) },
                        contentAlignment = Alignment.Center,
                    ) { Text(emoji, fontSize = 22.sp) }
                }

                is EmojiSection.Recent -> items(
                    section.entries,
                    key = { "recent-$index-${it.insert}" },
                ) { entry ->
                    Box(
                        modifier = Modifier
                            .aspectRatio(1f)
                            .clickable { onPick(entry.insert, entry.custom) },
                        contentAlignment = Alignment.Center,
                    ) {
                        if (entry.custom != null) {
                            AsyncImage(
                                model = absoluteUrl(entry.custom.url),
                                contentDescription = entry.insert,
                                modifier = Modifier.size(26.dp),
                            )
                        } else {
                            Text(entry.insert, fontSize = 22.sp)
                        }
                    }
                }
            }
        }
    }

    Row(
        verticalAlignment = Alignment.CenterVertically,
        modifier = Modifier
            .fillMaxWidth()
            .background(c.surface1, RoundedCornerShape(OrangRadius.lg))
            .padding(horizontal = 4.dp),
    ) {
        LazyRow(modifier = Modifier.weight(1f)) {
            itemsIndexed(sections, key = { index, _ -> "tab-$index" }) { index, section ->
                Box(
                    modifier = Modifier
                        .size(38.dp)
                        .clip(RoundedCornerShape(OrangRadius.md))
                        .clickable { scope.launch { grid.scrollToItem(starts[index]) } },
                    contentAlignment = Alignment.Center,
                ) {
                    when (section) {
                        is EmojiSection.Custom -> if (section.iconUrl != null) {
                            AsyncImage(
                                model = absoluteUrl(section.iconUrl),
                                contentDescription = section.title,
                                contentScale = ContentScale.Crop,
                                modifier = Modifier.size(22.dp).clip(CircleShape),
                            )
                        } else {
                            Text(
                                section.title.take(1).uppercase(),
                                color = c.inkSecondary,
                                fontSize = 13.sp,
                                fontWeight = FontWeight.SemiBold,
                            )
                        }

                        is EmojiSection.Standard -> Text(
                            section.emojis.firstOrNull().orEmpty(),
                            fontSize = 18.sp,
                        )

                        is EmojiSection.Recent -> Icon(
                            Icons.Default.History,
                            contentDescription = sectionTitle(context, section),
                            tint = c.inkSecondary,
                            modifier = Modifier.size(20.dp),
                        )
                    }
                }
            }
        }
        if (onBackspace != null) {
            Icon(
                Icons.AutoMirrored.Filled.Backspace,
                contentDescription = AppStrings.get(context, R.string.catalog_backspace_88d130a6),
                tint = c.inkMuted,
                modifier = Modifier
                    .size(38.dp)
                    .clip(RoundedCornerShape(OrangRadius.md))
                    .clickable(onClick = onBackspace)
                    .padding(9.dp),
            )
        }
    }
}

@Composable
private fun sectionTitle(context: Context, section: EmojiSection): String = when (section.title) {
    SEARCH_SECTION -> AppStrings.get(context, R.string.catalog_search_results_0144dae8)
    RECENT_SECTION -> AppStrings.get(context, R.string.catalog_recently_used_2f8a19c4)
    else -> section.title
}

@Composable
private fun GifGrid(
    gifs: List<KlipyGif>,
    favoriteSlugs: Set<String>,
    onPick: (KlipyGif) -> Unit,
    onToggleFavorite: (KlipyGif) -> Unit,
) {
    val c = OrangTheme.colors
    LazyVerticalStaggeredGrid(
        columns = StaggeredGridCells.Fixed(2),
        horizontalArrangement = Arrangement.spacedBy(6.dp),
        verticalItemSpacing = 6.dp,
        modifier = Modifier.fillMaxSize(),
    ) {
        items(gifs, key = { it.slug }) { gif ->
            val saved = gif.slug in favoriteSlugs
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .aspectRatio(if (gif.width > 0 && gif.height > 0) (gif.width.toFloat() / gif.height).coerceIn(0.65f, 1.8f) else 1f),
            ) {
                AsyncImage(
                    model = gif.previewUrl,
                    contentDescription = gif.title,
                    contentScale = ContentScale.Crop,
                    modifier = Modifier
                        .fillMaxSize()
                        .clip(RoundedCornerShape(OrangRadius.md))
                        .background(c.surface1)
                        .clickable { onPick(gif) },
                )
                Box(
                    modifier = Modifier
                        .align(Alignment.TopEnd)
                        .size(48.dp)
                        .clickable { onToggleFavorite(gif) },
                    contentAlignment = Alignment.TopEnd,
                ) {
                    Box(
                        modifier = Modifier
                            .padding(4.dp)
                            .size(26.dp)
                            .clip(CircleShape)
                            .background(Color.Black.copy(alpha = 0.5f)),
                        contentAlignment = Alignment.Center,
                    ) {
                        Icon(
                            if (saved) Icons.Default.Bookmark else Icons.Default.BookmarkBorder,
                            contentDescription = if (saved) "Remove ${gif.title} from favorites"
                            else "Save ${gif.title} to favorites",
                            tint = if (saved) c.primary else Color.White,
                            modifier = Modifier.size(16.dp),
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun ColumnScope.KlipyCredit() {
    Text(
        "Powered by KLIPY",
        color = OrangTheme.colors.inkMuted,
        fontSize = 10.sp,
        fontWeight = FontWeight.Medium,
        maxLines = 1,
        overflow = TextOverflow.Ellipsis,
        modifier = Modifier.align(Alignment.End).padding(top = 4.dp),
    )
}

@Composable
private fun PickerTab(label: String, selected: Boolean, modifier: Modifier, onClick: () -> Unit) {
    val c = OrangTheme.colors
    Box(
        modifier = modifier
            .background(
                if (selected) c.surface3 else androidx.compose.ui.graphics.Color.Transparent,
                RoundedCornerShape(OrangRadius.md),
            )
            .clickable(onClick = onClick)
            .padding(vertical = 8.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            label,
            color = if (selected) c.ink else c.inkMuted,
            fontSize = 12.sp,
            fontWeight = FontWeight.SemiBold,
        )
    }
}