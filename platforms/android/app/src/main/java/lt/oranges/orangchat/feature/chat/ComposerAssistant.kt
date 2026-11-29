package lt.oranges.orangchat.feature.chat

import android.content.Context
import android.content.Intent
import android.net.Uri
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Calculate
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.CloudUpload
import androidx.compose.material.icons.filled.Extension
import androidx.compose.material.icons.filled.Movie
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import dagger.hilt.android.lifecycle.HiltViewModel
import dagger.hilt.android.qualifiers.ApplicationContext
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import lt.oranges.orangchat.data.model.Attachment
import lt.oranges.orangchat.data.remote.ApiService
import lt.oranges.orangchat.data.remote.InstaDownloadRequest
import lt.oranges.orangchat.ui.components.Text
import lt.oranges.orangchat.ui.theme.OrangRadius
import lt.oranges.orangchat.ui.theme.OrangTheme
import lt.oranges.orangchat.util.OrangCalcResult
import okhttp3.OkHttpClient
import okhttp3.Request
import java.io.File
import java.util.UUID
import javax.inject.Inject
import javax.inject.Named

const val ORANGCALC_LEARN_URL = "https://github.com/Orang-Studio/OrangCalc/tree/linux"
const val ORANGMOVE_URL = "https://move.oranges.lt/"
const val ORANGMATE_URL = "https://mate.oranges.lt/"
const val ORANGTASK_URL = "https://task.oranges.lt/"

private val INSTAGRAM_URL_RE = Regex(
    "https?://(?:(?:www\\.|m\\.)?instagram\\.com|instagr\\.am)/(?:reel|reels|p|tv|share/reel|share/p)/[^\\s]+",
    RegexOption.IGNORE_CASE,
)

private val CHESS_URL_RE = Regex(
    "https?://(?:www\\.)?(?:chess\\.com|lichess\\.org)/[^\\s]+",
    RegexOption.IGNORE_CASE,
)

private val CHESS_FEN_RE = Regex(
    "\\b(?:[pnbrqkPNBRQK1-8]{1,8}/){7}[pnbrqkPNBRQK1-8]{1,8}\\s+[wb]\\s+(?:-|[KQkq]{1,4})\\s+(?:-|[a-h][36])(?:\\s+\\d+\\s+\\d+)?\\b",
)

private val CHESS_PGN_HEADER_RE = Regex("\\[(?:Event|Site|White|Black|FEN)\\s+\"[^\"]+\"]")

private val CHESS_PGN_MOVES_RE = Regex(
    "\\b1\\.\\s*(?:[KQRBN]?[a-h]?[1-8]?x?[a-h][1-8](?:=[QRBN])?[+#]?|O-O(?:-O)?)\\s+(?:[KQRBN]?[a-h]?[1-8]?x?[a-h][1-8](?:=[QRBN])?[+#]?|O-O(?:-O)?)\\s+2\\.\\s*",
)

fun detectInstagramUrl(text: String): String? =
    INSTAGRAM_URL_RE.find(text)?.value?.trimEnd('.', ',', ')', ']', '>', '!', '?')

fun detectChessContent(text: String): Boolean {
    if (text.isBlank()) return false
    return CHESS_URL_RE.containsMatchIn(text) ||
        CHESS_FEN_RE.containsMatchIn(text) ||
        CHESS_PGN_HEADER_RE.containsMatchIn(text) ||
        CHESS_PGN_MOVES_RE.containsMatchIn(text)
}

fun openExternalUrl(context: Context, url: String) {
    runCatching {
        context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url)))
    }
}

sealed interface InstaDownloadOutcome {
    data class Attached(val attachment: Attachment) : InstaDownloadOutcome
    data class DownloadedFile(val uri: Uri) : InstaDownloadOutcome
    data class CleanedUrl(val cleanUrl: String) : InstaDownloadOutcome
}

@HiltViewModel
class ComposerAssistantViewModel @Inject constructor(
    @ApplicationContext private val context: Context,
    private val api: ApiService,
    @Named("download") private val downloadClient: OkHttpClient,
) : ViewModel() {
    private val _instaBusy = MutableStateFlow(false)
    val instaBusy: StateFlow<Boolean> = _instaBusy.asStateFlow()

    private val _instaError = MutableStateFlow<String?>(null)
    val instaError: StateFlow<String?> = _instaError.asStateFlow()

    fun clearInstaError() { _instaError.value = null }

    fun convertInstagram(url: String, onResult: (InstaDownloadOutcome) -> Unit) {
        if (_instaBusy.value) return
        _instaBusy.value = true
        _instaError.value = null
        viewModelScope.launch {
            runCatching {
                val res = api.instaDownload(InstaDownloadRequest(url))
                when {
                    res.attachment != null -> InstaDownloadOutcome.Attached(res.attachment)
                    !res.videoUrl.isNullOrBlank() || !res.mediaUrl.isNullOrBlank() -> {
                        val targetUrl = res.videoUrl ?: res.mediaUrl!!
                        val uri = downloadVideoToCache(targetUrl)
                        if (uri != null) {
                            InstaDownloadOutcome.DownloadedFile(uri)
                        } else if (!res.cleanUrl.isNullOrBlank()) {
                            InstaDownloadOutcome.CleanedUrl(res.cleanUrl)
                        } else {
                            InstaDownloadOutcome.CleanedUrl(targetUrl)
                        }
                    }
                    !res.cleanUrl.isNullOrBlank() -> InstaDownloadOutcome.CleanedUrl(res.cleanUrl)
                    !res.error.isNullOrBlank() -> throw IllegalStateException(res.error)
                    else -> throw IllegalStateException("Could not convert Instagram video.")
                }
            }.onSuccess { outcome ->
                _instaBusy.value = false
                onResult(outcome)
            }.onFailure { err ->
                _instaBusy.value = false
                _instaError.value = err.message ?: "Instagram conversion failed."
            }
        }
    }

    private suspend fun downloadVideoToCache(url: String): Uri? = withContext(Dispatchers.IO) {
        runCatching {
            val req = Request.Builder().url(url).get().build()
            downloadClient.newCall(req).execute().use { response ->
                if (!response.isSuccessful) return@use null
                val body = response.body ?: return@use null
                val dir = File(context.cacheDir, "instadownload").apply { mkdirs() }
                val file = File(dir, "ig-${UUID.randomUUID()}.mp4")
                body.byteStream().use { input ->
                    file.outputStream().use { output -> input.copyTo(output) }
                }
                if (file.length() <= 0L) {
                    file.delete()
                    null
                } else {
                    Uri.fromFile(file)
                }
            }
        }.getOrNull()
    }
}

@Composable
fun ComposerAssistantBar(
    calcResult: OrangCalcResult?,
    instagramUrl: String?,
    hasLargeTransfer: Boolean,
    hasChess: Boolean,
    instaBusy: Boolean,
    instaError: String?,
    onInsertCalc: (OrangCalcResult) -> Unit,
    onDismissCalc: () -> Unit,
    onConvertInstagram: (String) -> Unit,
    onDismissInstagram: () -> Unit,
    onDismissOrangMove: () -> Unit,
    onDismissOrangMate: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val context = LocalContext.current
    Column(
        modifier = modifier
            .fillMaxWidth()
            .padding(horizontal = 12.dp, vertical = 4.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        if (calcResult != null) {
            AssistantPopupCard(
                icon = Icons.Default.Calculate,
                text = "OrangCalc calculated: ${calcResult.expression} = ${calcResult.formatted}",
                onDismiss = onDismissCalc,
                actions = listOf(
                    AssistantAction("Insert", primary = true) { onInsertCalc(calcResult) },
                    AssistantAction("Learn more") { openExternalUrl(context, ORANGCALC_LEARN_URL) },
                ),
            )
        }
        if (instagramUrl != null) {
            AssistantPopupCard(
                icon = Icons.Default.Movie,
                text = "Do you want to convert this Instagram video to a normal video without tracking and end credits?",
                error = instaError,
                busy = instaBusy,
                onDismiss = onDismissInstagram,
                actions = listOf(
                    AssistantAction("Yes", primary = true) { onConvertInstagram(instagramUrl) },
                ),
            )
        }
        if (hasLargeTransfer) {
            AssistantPopupCard(
                icon = Icons.Default.CloudUpload,
                text = "Large transfer — This was made into reality by OrangMove service!",
                onDismiss = onDismissOrangMove,
                actions = listOf(
                    AssistantAction("Learn more") { openExternalUrl(context, ORANGMOVE_URL) },
                ),
            )
        }
        if (hasChess) {
            AssistantPopupCard(
                icon = Icons.Default.Extension,
                text = "Chess game detected — Analyze in OrangMate",
                onDismiss = onDismissOrangMate,
                actions = listOf(
                    AssistantAction("Open", primary = true) { openExternalUrl(context, ORANGMATE_URL) },
                ),
            )
        }
    }
}

private data class AssistantAction(
    val label: String,
    val primary: Boolean = false,
    val onClick: () -> Unit,
)

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun AssistantPopupCard(
    icon: ImageVector,
    text: String,
    actions: List<AssistantAction>,
    onDismiss: () -> Unit,
    busy: Boolean = false,
    error: String? = null,
) {
    val c = OrangTheme.colors
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .background(c.surface1, RectangleShape)
            .border(1.dp, c.borderStrong, RectangleShape)
            .padding(horizontal = 10.dp, vertical = 8.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.Top,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Icon(
                imageVector = icon,
                contentDescription = null,
                tint = c.inkSecondary,
                modifier = Modifier.padding(top = 1.dp).size(15.dp),
            )
            Text(
                text = text,
                color = c.ink,
                fontSize = 12.sp,
                modifier = Modifier.weight(1f),
            )
            Icon(
                imageVector = Icons.Default.Close,
                contentDescription = "Dismiss",
                tint = c.inkMuted,
                modifier = Modifier
                    .size(18.dp)
                    .clickable(enabled = !busy, onClick = onDismiss)
                    .padding(1.dp),
            )
        }
        if (!error.isNullOrBlank()) {
            Text(text = error, color = c.danger, fontSize = 11.sp)
        }
        FlowRow(
            horizontalArrangement = Arrangement.spacedBy(6.dp),
            verticalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            actions.forEach { action ->
                val bg = if (action.primary) c.primary else c.surface3
                val fg = if (action.primary) c.inkOnPrimary else c.inkSecondary
                Row(
                    modifier = Modifier
                        .background(bg, RectangleShape)
                        .border(1.dp, if (action.primary) c.primary else c.border, RectangleShape)
                        .clickable(enabled = !busy, onClick = action.onClick)
                        .padding(horizontal = 10.dp, vertical = 5.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(5.dp),
                ) {
                    if (busy && action.primary) {
                        CircularProgressIndicator(
                            modifier = Modifier.size(11.dp),
                            color = fg,
                            strokeWidth = 1.5.dp,
                        )
                    }
                    Text(
                        text = action.label,
                        color = fg,
                        fontSize = 11.sp,
                        fontWeight = FontWeight.SemiBold,
                    )
                }
            }
        }
    }
}

@Composable
fun OrangMateInlineChip(modifier: Modifier = Modifier) {
    val context = LocalContext.current
    val c = OrangTheme.colors
    val shape = RoundedCornerShape(OrangRadius.xl)
    Row(
        modifier = modifier
            .padding(top = 4.dp)
            .clip(shape)
            .background(c.surface3)
            .border(1.dp, c.borderStrong, shape)
            .clickable { openExternalUrl(context, ORANGMATE_URL) }
            .padding(horizontal = 10.dp, vertical = 5.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(
            imageVector = Icons.Default.Extension,
            contentDescription = null,
            tint = c.inkSecondary,
            modifier = Modifier.size(13.dp),
        )
        Spacer(Modifier.width(5.dp))
        Text(
            text = "Analyze in OrangMate",
            color = c.ink,
            fontSize = 11.sp,
            fontWeight = FontWeight.Medium,
        )
    }
}