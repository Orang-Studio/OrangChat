package lt.oranges.orangchat.feature.chat

import android.Manifest
import android.app.Activity
import android.content.ContentResolver
import android.content.ContentUris
import android.content.Context
import android.content.ContextWrapper
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.SystemClock
import android.provider.MediaStore
import android.provider.Settings
import android.widget.Toast
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.animate
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.scaleOut
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.combinedClickable
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.draggable
import androidx.compose.foundation.gestures.rememberDraggableState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.AttachFile
import androidx.compose.material.icons.filled.ChevronRight
import androidx.compose.material.icons.filled.Edit
import androidx.compose.material.icons.filled.PhotoCamera
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material.icons.outlined.PhotoLibrary
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.scale
import androidx.compose.ui.draw.shadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.input.nestedscroll.NestedScrollConnection
import androidx.compose.ui.input.nestedscroll.NestedScrollSource
import androidx.compose.ui.input.nestedscroll.nestedScroll
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.Velocity
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.content.ContextCompat
import androidx.lifecycle.compose.LifecycleResumeEffect
import coil.compose.AsyncImage
import coil.request.ImageRequest
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import lt.oranges.orangchat.R
import lt.oranges.orangchat.feature.updates.GALLERY_ACCESS
import lt.oranges.orangchat.ui.components.Text
import lt.oranges.orangchat.ui.theme.OrangTheme
import lt.oranges.orangchat.util.AppStrings

private const val MEDIA_LIMIT = 400
private const val GRID_COLUMNS = 4
private const val THUMBNAIL_PX = 320
private const val FLING_DP_PER_SEC = 1000f
private const val DISMISS_FRACTION = 0.6f
private const val SILENT_DENIAL_MS = 500L
private const val PICKER_PREFS = "media_picker"
private const val PREF_PROMPTED = "permission_prompted"

private val TILE_SHAPE = RoundedCornerShape(10.dp)
private val BAR_SHAPE = RoundedCornerShape(28.dp)

data class DeviceMediaItem(
    val id: Long,
    val uri: Uri,
    val displayName: String,
    val mimeType: String,
    val isVideo: Boolean,
    val durationMs: Long,
)

private enum class MediaAccess { FULL, PARTIAL, DENIED }

private fun mediaPermissions(): Array<String> = when {
    Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE -> arrayOf(
        Manifest.permission.READ_MEDIA_IMAGES,
        Manifest.permission.READ_MEDIA_VIDEO,
        Manifest.permission.READ_MEDIA_VISUAL_USER_SELECTED,
    )
    Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU -> arrayOf(
        Manifest.permission.READ_MEDIA_IMAGES,
        Manifest.permission.READ_MEDIA_VIDEO,
    )
    else -> arrayOf(Manifest.permission.READ_EXTERNAL_STORAGE)
}

private fun mediaAccess(context: Context): MediaAccess {
    fun granted(permission: String) =
        ContextCompat.checkSelfPermission(context, permission) == PackageManager.PERMISSION_GRANTED
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) {
        return if (granted(Manifest.permission.READ_EXTERNAL_STORAGE)) MediaAccess.FULL else MediaAccess.DENIED
    }
    return when {
        granted(Manifest.permission.READ_MEDIA_IMAGES) || granted(Manifest.permission.READ_MEDIA_VIDEO) ->
            MediaAccess.FULL
        Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE &&
            granted(Manifest.permission.READ_MEDIA_VISUAL_USER_SELECTED) -> MediaAccess.PARTIAL
        else -> MediaAccess.DENIED
    }
}

private tailrec fun Context.hostActivity(): Activity? = when (this) {
    is Activity -> this
    is ContextWrapper -> baseContext.hostActivity()
    else -> null
}

private fun Context.canExplainMediaAccess(): Boolean {
    val activity = hostActivity() ?: return false
    return mediaPermissions().any(activity::shouldShowRequestPermissionRationale)
}

private suspend fun loadDeviceMedia(context: Context): List<DeviceMediaItem> = withContext(Dispatchers.IO) {
    val mediaType = MediaStore.Files.FileColumns.MEDIA_TYPE
    val image = MediaStore.Files.FileColumns.MEDIA_TYPE_IMAGE
    val video = MediaStore.Files.FileColumns.MEDIA_TYPE_VIDEO
    val query = Bundle().apply {
        putString(ContentResolver.QUERY_ARG_SQL_SELECTION, "$mediaType IN ($image, $video)")
        putString(
            ContentResolver.QUERY_ARG_SQL_SORT_ORDER,
            "${MediaStore.MediaColumns.DATE_ADDED} DESC, ${MediaStore.MediaColumns._ID} DESC",
        )
        putInt(ContentResolver.QUERY_ARG_LIMIT, MEDIA_LIMIT)
    }
    val projection = arrayOf(
        MediaStore.MediaColumns._ID,
        MediaStore.MediaColumns.DISPLAY_NAME,
        MediaStore.MediaColumns.MIME_TYPE,
        MediaStore.Files.FileColumns.MEDIA_TYPE,
        MediaStore.MediaColumns.DURATION,
    )
    runCatching {
        context.contentResolver.query(MediaStore.Files.getContentUri("external"), projection, query, null)
            ?.use { cursor ->
                val idColumn = cursor.getColumnIndexOrThrow(MediaStore.MediaColumns._ID)
                val nameColumn = cursor.getColumnIndexOrThrow(MediaStore.MediaColumns.DISPLAY_NAME)
                val mimeColumn = cursor.getColumnIndexOrThrow(MediaStore.MediaColumns.MIME_TYPE)
                val typeColumn = cursor.getColumnIndexOrThrow(MediaStore.Files.FileColumns.MEDIA_TYPE)
                val durationColumn = cursor.getColumnIndexOrThrow(MediaStore.MediaColumns.DURATION)
                buildList {
                    while (size < MEDIA_LIMIT && cursor.moveToNext()) {
                        val id = cursor.getLong(idColumn)
                        val isVideo = cursor.getInt(typeColumn) == video
                        val collection =
                            if (isVideo) MediaStore.Video.Media.EXTERNAL_CONTENT_URI
                            else MediaStore.Images.Media.EXTERNAL_CONTENT_URI
                        add(
                            DeviceMediaItem(
                                id = id,
                                uri = ContentUris.withAppendedId(collection, id),
                                displayName = cursor.getString(nameColumn).orEmpty(),
                                mimeType = cursor.getString(mimeColumn) ?: if (isVideo) "video/*" else "image/*",
                                isVideo = isVideo,
                                durationMs = if (isVideo) cursor.getLong(durationColumn) else 0,
                            ),
                        )
                    }
                }
            }
    }.getOrNull().orEmpty()
}

// Heights are in dp. The grid hands over scrolling it cannot use, so one drag resizes and then scrolls.
private class DrawerHeight(
    private val collapsed: Float,
    private val max: Float,
    private val density: Float,
    initial: Float,
    private val scope: CoroutineScope,
    private val onExpanded: (Boolean) -> Unit,
    private val onDismiss: () -> Unit,
) {
    var value by mutableFloatStateOf(initial)
        private set
    private var settling: Job? = null

    private val atRest get() = value == collapsed || value == max

    fun dragBy(pixels: Float): Float {
        settling?.cancel()
        val before = value
        value = (value - pixels / density).coerceIn(0f, max)
        return (before - value) * density
    }

    fun settle(target: Float) {
        settling?.cancel()
        if (target > 0f) onExpanded(target == max && max > collapsed)
        settling = scope.launch {
            animate(value, target) { next, _ -> value = next }
            if (target == 0f) onDismiss()
        }
    }

    fun release(velocity: Float) {
        val speed = velocity / density
        when {
            value < collapsed * DISMISS_FRACTION || (speed > FLING_DP_PER_SEC && value <= collapsed) -> settle(0f)
            speed < -FLING_DP_PER_SEC -> settle(max)
            speed > FLING_DP_PER_SEC -> settle(collapsed)
            else -> settle(if (value > (collapsed + max) / 2) max else collapsed)
        }
    }

    fun collapse() = settle(collapsed)

    val nestedScroll = object : NestedScrollConnection {
        override fun onPreScroll(available: Offset, source: NestedScrollSource): Offset {
            if (source != NestedScrollSource.UserInput) return Offset.Zero
            val expanding = available.y < 0 && value < max
            return if (expanding) Offset(0f, dragBy(available.y)) else Offset.Zero
        }

        override fun onPostScroll(consumed: Offset, available: Offset, source: NestedScrollSource): Offset {
            if (source != NestedScrollSource.UserInput || available.y <= 0) return Offset.Zero
            return Offset(0f, dragBy(available.y))
        }

        override suspend fun onPreFling(available: Velocity): Velocity {
            if (atRest) {
                onExpanded(value == max && max > collapsed)
                return Velocity.Zero
            }
            release(available.y)
            return available
        }
    }
}

@Composable
fun MediaPickerDrawer(
    collapsedHeight: Dp,
    maxHeight: Dp,
    selectedCount: Int,
    maxSelections: Int = 10,
    onAttachUris: (uris: List<Uri>, temporaryUris: Set<Uri>) -> Unit,
    onOpenCamera: () -> Unit,
    onOpenNativeFiles: () -> Unit,
    onDismiss: () -> Unit,
    modifier: Modifier = Modifier,
) {
    if (!GALLERY_ACCESS) {
        AttachMenu(collapsedHeight, maxSelections, selectedCount, onAttachUris, onOpenCamera, onOpenNativeFiles, onDismiss, modifier)
        return
    }
    val c = OrangTheme.colors
    val context = LocalContext.current
    val density = LocalDensity.current.density
    val scope = rememberCoroutineScope()
    val focusManager = LocalFocusManager.current
    val grid = rememberLazyGridState()

    val collapsed = collapsedHeight.value
    val max = maxHeight.value.coerceAtLeast(collapsed)
    var expanded by remember { mutableStateOf(false) }
    val dismiss by rememberUpdatedState(onDismiss)
    val drawer = remember(collapsed, max, density) {
        DrawerHeight(
            collapsed = collapsed,
            max = max,
            density = density,
            initial = if (expanded) max else collapsed,
            scope = scope,
            onExpanded = { expanded = it },
            onDismiss = { dismiss() },
        )
    }

    var access by remember { mutableStateOf(mediaAccess(context)) }
    var refresh by remember { mutableIntStateOf(0) }
    var media by remember { mutableStateOf<List<DeviceMediaItem>?>(null) }
    val selection = remember { mutableStateListOf<Uri>() }
    var preview by remember { mutableStateOf<DeviceMediaItem?>(null) }
    val room = (maxSelections - selectedCount).coerceAtLeast(0)

    val permissions = rememberMediaPermissionRequest {
        access = mediaAccess(context)
        refresh++
    }

    LaunchedEffect(Unit) {
        focusManager.clearFocus()
        val prefs = context.getSharedPreferences(PICKER_PREFS, Context.MODE_PRIVATE)
        if (access == MediaAccess.DENIED && !prefs.getBoolean(PREF_PROMPTED, false)) {
            prefs.edit().putBoolean(PREF_PROMPTED, true).apply()
            permissions(false)
        }
    }
    // Covers returning from app settings and photos taken while the app was in the background.
    LifecycleResumeEffect(Unit) {
        access = mediaAccess(context)
        refresh++
        onPauseOrDispose {}
    }
    LaunchedEffect(access, refresh) {
        if (access == MediaAccess.DENIED) {
            media = null
            selection.clear()
        } else {
            val loaded = loadDeviceMedia(context)
            media = loaded
            val present = loaded.mapTo(HashSet()) { it.uri }
            selection.retainAll { it in present }
        }
    }

    val warnFull: () -> Unit = {
        Toast.makeText(context, "You can attach up to $maxSelections files", Toast.LENGTH_SHORT).show()
    }
    val attach: (List<Uri>, Set<Uri>) -> Unit = { uris, temporary ->
        onAttachUris(uris, temporary)
        preview = null
        onDismiss()
    }
    val toggle: (DeviceMediaItem) -> Unit = { item ->
        when {
            selection.remove(item.uri) -> Unit
            selection.size >= room -> warnFull()
            else -> selection.add(item.uri)
        }
    }
    // Tiles already ticked in the grid go along with the previewed one instead of being dropped.
    val attachPreviewed: (DeviceMediaItem, Uri) -> Unit = { item, result ->
        val others = selection.filter { it != item.uri }
        if (others.size >= room) warnFull()
        else attach(others + result, if (result == item.uri) emptySet() else setOf(result))
    }

    var editing by remember { mutableStateOf<DeviceMediaItem?>(null) }
    val editor = rememberLauncherForActivityResult(EditImageContract()) { edited ->
        val item = editing
        editing = null
        if (edited != null && item != null) attachPreviewed(item, edited)
    }

    BackHandler { if (expanded) drawer.collapse() else onDismiss() }

    Box(
        modifier = modifier
            .fillMaxWidth()
            .height(drawer.value.dp)
            .clip(RoundedCornerShape(topStart = 18.dp, topEnd = 18.dp))
            .background(c.surface2),
    ) {
        Column(Modifier.fillMaxSize()) {
            Box(
                contentAlignment = Alignment.Center,
                modifier = Modifier
                    .fillMaxWidth()
                    .draggable(
                        rememberDraggableState { drawer.dragBy(it) },
                        Orientation.Vertical,
                        onDragStopped = { velocity -> drawer.release(velocity) },
                    )
                    .height(24.dp),
            ) {
                Box(
                    Modifier
                        .size(width = 36.dp, height = 4.dp)
                        .background(c.inkMuted.copy(alpha = 0.4f), CircleShape),
                )
            }
            if (access == MediaAccess.PARTIAL) PartialAccessStrip(onManage = { permissions(true) })
            LazyVerticalGrid(
                columns = GridCells.Fixed(GRID_COLUMNS),
                state = grid,
                horizontalArrangement = Arrangement.spacedBy(4.dp),
                verticalArrangement = Arrangement.spacedBy(4.dp),
                contentPadding = PaddingValues(start = 8.dp, end = 8.dp, bottom = 96.dp),
                modifier = Modifier.fillMaxSize().nestedScroll(drawer.nestedScroll),
            ) {
                item(key = "camera", contentType = "camera") { CameraTile(onOpenCamera) }
                val items = media
                when {
                    access == MediaAccess.DENIED -> item(key = "access", span = { GridItemSpan(maxLineSpan) }) {
                        PermissionCard(onAllow = { permissions(true) })
                    }
                    items == null -> items(GRID_COLUMNS * 4 - 1, contentType = { "placeholder" }) {
                        Box(Modifier.aspectRatio(1f).background(c.surface3, TILE_SHAPE))
                    }
                    items.isEmpty() -> item(key = "empty", span = { GridItemSpan(maxLineSpan) }) {
                        Text(
                            "Take a photo to see it here",
                            color = c.inkSecondary,
                            fontSize = 15.sp,
                            textAlign = TextAlign.Center,
                            modifier = Modifier.fillMaxWidth().padding(vertical = 32.dp),
                        )
                    }
                    else -> items(items, key = { it.id }, contentType = { "media" }) { item ->
                        MediaTile(
                            item = item,
                            order = selection.indexOf(item.uri) + 1,
                            onClick = { toggle(item) },
                            onLongClick = { preview = item },
                        )
                    }
                }
            }
        }

        Row(
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            modifier = Modifier
                .align(Alignment.BottomCenter)
                .navigationBarsPadding()
                .padding(bottom = 14.dp),
        ) {
            Row(
                modifier = Modifier
                    .shadow(10.dp, BAR_SHAPE)
                    .background(c.surface4, BAR_SHAPE)
                    .border(1.dp, c.border, BAR_SHAPE)
                    .padding(4.dp),
            ) {
                BarButton(Icons.Outlined.PhotoLibrary, "Photos", active = true) {
                    scope.launch { grid.animateScrollToItem(0) }
                }
                BarButton(Icons.Default.AttachFile, "Files", active = false, onClick = onOpenNativeFiles)
            }
            AnimatedVisibility(
                visible = selection.isNotEmpty(),
                enter = fadeIn(tween(160)) + scaleIn(tween(160), initialScale = 0.95f),
                exit = fadeOut(tween(110)) + scaleOut(tween(110), targetScale = 0.95f),
            ) {
                Box(
                    contentAlignment = Alignment.Center,
                    modifier = Modifier
                        .shadow(10.dp, BAR_SHAPE)
                        .height(56.dp)
                        .background(c.primary, BAR_SHAPE)
                        .clickable(role = Role.Button) {
                            if (selection.isNotEmpty()) attach(selection.toList(), emptySet())
                        }
                        .padding(horizontal = 20.dp),
                ) {
                    val add = AppStrings.get(context, R.string.catalog_add_61cc55aa)
                    Text(
                        "$add (${selection.size.coerceAtLeast(1)})",
                        color = c.inkOnPrimary,
                        fontSize = 15.sp,
                        fontWeight = FontWeight.SemiBold,
                        maxLines = 1,
                    )
                }
            }
        }
    }

    preview?.let { item ->
        MediaHoldPreview(
            item = item,
            onEdit = {
                if (selection.count { it != item.uri } >= room) {
                    warnFull()
                } else {
                    editing = item
                    editor.launch(item.uri)
                }
            },
            onAdd = { attachPreviewed(item, item.uri) },
            onDismiss = { preview = null },
        )
    }
}

// play only allows the system photo picker for a chat app
@Composable
private fun AttachMenu(
    height: Dp,
    maxSelections: Int,
    selectedCount: Int,
    onAttachUris: (uris: List<Uri>, temporaryUris: Set<Uri>) -> Unit,
    onOpenCamera: () -> Unit,
    onOpenNativeFiles: () -> Unit,
    onDismiss: () -> Unit,
    modifier: Modifier,
) {
    val c = OrangTheme.colors
    val context = LocalContext.current
    val focusManager = LocalFocusManager.current
    val room = (maxSelections - selectedCount).coerceAtLeast(0)
    val photos = rememberLauncherForActivityResult(
        ActivityResultContracts.PickMultipleVisualMedia(maxSelections),
    ) { uris ->
        if (uris.size > room) {
            Toast.makeText(context, "You can attach up to $maxSelections files", Toast.LENGTH_SHORT).show()
        }
        if (uris.isNotEmpty()) onAttachUris(uris.take(room), emptySet())
    }
    LaunchedEffect(Unit) { focusManager.clearFocus() }
    BackHandler(onBack = onDismiss)
    Column(
        modifier = modifier
            .fillMaxWidth()
            .heightIn(min = height)
            .clip(RoundedCornerShape(topStart = 18.dp, topEnd = 18.dp))
            .background(c.surface2)
            .navigationBarsPadding()
            .padding(vertical = 12.dp),
    ) {
        AttachRow(Icons.Outlined.PhotoLibrary, "Photos and videos") {
            photos.launch(PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageAndVideo))
        }
        AttachRow(Icons.Default.PhotoCamera, "Camera", onOpenCamera)
        AttachRow(Icons.Default.AttachFile, "Files", onOpenNativeFiles)
    }
}

@Composable
private fun AttachRow(icon: ImageVector, label: String, onClick: () -> Unit) {
    val c = OrangTheme.colors
    Row(
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(16.dp),
        modifier = Modifier
            .fillMaxWidth()
            .clickable(role = Role.Button, onClick = onClick)
            .height(56.dp)
            .padding(horizontal = 20.dp),
    ) {
        Icon(icon, contentDescription = null, tint = c.inkSecondary, modifier = Modifier.size(24.dp))
        Text(label, color = c.ink, fontSize = 16.sp, fontWeight = FontWeight.Medium)
    }
}

// Returns a launcher. Pass true for a user tap, which opens app settings once Android stops asking.
@Composable
private fun rememberMediaPermissionRequest(onResult: () -> Unit): (Boolean) -> Unit {
    val context = LocalContext.current
    val request = remember {
        object {
            var fromTap = false
            var explainable = false
            var startedAt = 0L
        }
    }
    val launcher = rememberLauncherForActivityResult(ActivityResultContracts.RequestMultiplePermissions()) {
        val access = mediaAccess(context)
        // Android answers at once, without a dialog, when the permission is permanently denied.
        val silent = SystemClock.elapsedRealtime() - request.startedAt < SILENT_DENIAL_MS
        val blocked = access == MediaAccess.DENIED && !request.explainable && !context.canExplainMediaAccess()
        if (request.fromTap && blocked && silent) {
            val settings = Intent(
                Settings.ACTION_APPLICATION_DETAILS_SETTINGS,
                Uri.fromParts("package", context.packageName, null),
            )
            runCatching { context.startActivity(settings) }
        }
        onResult()
    }
    return { fromTap ->
        request.fromTap = fromTap
        request.explainable = context.canExplainMediaAccess()
        request.startedAt = SystemClock.elapsedRealtime()
        launcher.launch(mediaPermissions())
    }
}

@Composable
private fun PartialAccessStrip(onManage: () -> Unit) {
    val c = OrangTheme.colors
    Row(
        verticalAlignment = Alignment.CenterVertically,
        modifier = Modifier.fillMaxWidth().padding(start = 14.dp, end = 4.dp),
    ) {
        Text(
            "Showing selected photos",
            color = c.inkSecondary,
            fontSize = 14.sp,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            modifier = Modifier.weight(1f),
        )
        Box(
            contentAlignment = Alignment.Center,
            modifier = Modifier
                .height(44.dp)
                .clip(RoundedCornerShape(10.dp))
                .clickable(role = Role.Button, onClick = onManage)
                .padding(horizontal = 12.dp),
        ) {
            Text("Manage", color = c.ink, fontSize = 14.sp, fontWeight = FontWeight.SemiBold)
        }
    }
}

@Composable
private fun PermissionCard(onAllow: () -> Unit) {
    val c = OrangTheme.colors
    Column(
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(14.dp),
        modifier = Modifier
            .fillMaxWidth()
            .padding(top = 4.dp)
            .background(c.surface3, RoundedCornerShape(14.dp))
            .padding(horizontal = 20.dp, vertical = 20.dp),
    ) {
        Text(
            "See your camera roll here",
            color = c.ink,
            fontSize = 16.sp,
            fontWeight = FontWeight.SemiBold,
            textAlign = TextAlign.Center,
        )
        Box(
            contentAlignment = Alignment.Center,
            modifier = Modifier
                .height(44.dp)
                .clip(RoundedCornerShape(12.dp))
                .background(c.primary)
                .clickable(role = Role.Button, onClick = onAllow)
                .padding(horizontal = 18.dp),
        ) {
            Text("Allow photo access", color = c.inkOnPrimary, fontSize = 15.sp, fontWeight = FontWeight.SemiBold)
        }
    }
}

@Composable
private fun CameraTile(onClick: () -> Unit) {
    val c = OrangTheme.colors
    Box(
        contentAlignment = Alignment.Center,
        modifier = Modifier
            .aspectRatio(1f)
            .clip(TILE_SHAPE)
            .background(c.surface3)
            .clickable(role = Role.Button, onClick = onClick),
    ) {
        Icon(
            Icons.Default.PhotoCamera,
            contentDescription = "Camera",
            tint = c.ink,
            modifier = Modifier.size(28.dp),
        )
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun MediaTile(item: DeviceMediaItem, order: Int, onClick: () -> Unit, onLongClick: () -> Unit) {
    val c = OrangTheme.colors
    val context = LocalContext.current
    val chosen = order > 0
    val scale by animateFloatAsState(if (chosen) 0.92f else 1f, tween(150), label = "tile")
    val request = remember(item.uri) {
        ImageRequest.Builder(context).data(item.uri).size(THUMBNAIL_PX).crossfade(false).build()
    }
    Box(
        modifier = Modifier
            .aspectRatio(1f)
            .scale(scale)
            .clip(TILE_SHAPE)
            .background(c.surface3)
            .combinedClickable(
                onLongClickLabel = "Preview",
                onLongClick = onLongClick,
                onClick = onClick,
            )
            .semantics { selected = chosen },
    ) {
        AsyncImage(
            model = request,
            contentDescription = item.displayName,
            contentScale = ContentScale.Crop,
            modifier = Modifier.fillMaxSize(),
        )
        if (item.isVideo) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                modifier = Modifier
                    .align(Alignment.BottomStart)
                    .padding(5.dp)
                    .background(Color.Black.copy(alpha = 0.66f), RoundedCornerShape(6.dp))
                    .padding(start = 2.dp, end = 5.dp, top = 1.dp, bottom = 1.dp),
            ) {
                Icon(
                    Icons.Default.PlayArrow,
                    contentDescription = "Video",
                    tint = Color.White,
                    modifier = Modifier.size(14.dp),
                )
                Text(
                    formatDuration(item.durationMs),
                    color = Color.White,
                    fontSize = 12.sp,
                    fontWeight = FontWeight.Medium,
                    maxLines = 1,
                )
            }
        }
        if (chosen) {
            Box(Modifier.fillMaxSize().border(2.5.dp, c.primary, TILE_SHAPE))
            Box(
                contentAlignment = Alignment.Center,
                modifier = Modifier
                    .align(Alignment.TopEnd)
                    .padding(6.dp)
                    .size(24.dp)
                    .background(c.primary, CircleShape),
            ) {
                Text("$order", color = c.inkOnPrimary, fontSize = 13.sp, fontWeight = FontWeight.Bold)
            }
        }
    }
}

@Composable
private fun BarButton(icon: ImageVector, label: String, active: Boolean, onClick: () -> Unit) {
    val c = OrangTheme.colors
    val tint = if (active) c.ink else c.inkSecondary
    Row(
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
        modifier = Modifier
            .height(46.dp)
            .clip(RoundedCornerShape(24.dp))
            .background(if (active) c.primarySoft else Color.Transparent)
            .clickable(role = Role.Button, onClick = onClick)
            .padding(horizontal = 16.dp),
    ) {
        Icon(icon, contentDescription = null, tint = tint, modifier = Modifier.size(20.dp))
        Text(label, color = tint, fontSize = 14.sp, fontWeight = FontWeight.SemiBold, maxLines = 1)
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun MediaHoldPreview(
    item: DeviceMediaItem,
    onEdit: () -> Unit,
    onAdd: () -> Unit,
    onDismiss: () -> Unit,
) {
    val c = OrangTheme.colors
    val shape = RoundedCornerShape(14.dp)
    ModalBottomSheet(
        modifier = Modifier.statusBarsPadding(),
        onDismissRequest = onDismiss,
        sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true),
        shape = RoundedCornerShape(topStart = 20.dp, topEnd = 20.dp),
        containerColor = c.surface2,
        contentColor = c.ink,
        scrimColor = Color.Black.copy(alpha = 0.6f),
        dragHandle = {
            Box(
                Modifier
                    .padding(vertical = 12.dp)
                    .size(36.dp, 4.dp)
                    .background(c.inkMuted.copy(alpha = 0.4f), CircleShape),
            )
        },
    ) {
        Column(
            verticalArrangement = Arrangement.spacedBy(12.dp),
            modifier = Modifier
                .fillMaxWidth()
                .navigationBarsPadding()
                .padding(start = 16.dp, end = 16.dp, bottom = 16.dp),
        ) {
            Text(
                item.displayName,
                color = c.ink,
                fontSize = 17.sp,
                fontWeight = FontWeight.SemiBold,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            Box(
                contentAlignment = Alignment.Center,
                modifier = Modifier
                    .fillMaxWidth()
                    .heightIn(min = 180.dp, max = 340.dp)
                    .clip(shape)
                    .background(c.surface0),
            ) {
                AsyncImage(
                    model = item.uri,
                    contentDescription = item.displayName,
                    contentScale = ContentScale.Fit,
                    modifier = Modifier.fillMaxWidth(),
                )
                if (item.isVideo) {
                    Box(
                        contentAlignment = Alignment.Center,
                        modifier = Modifier
                            .size(56.dp)
                            .background(Color.Black.copy(alpha = 0.6f), CircleShape),
                    ) {
                        Icon(
                            Icons.Default.PlayArrow,
                            contentDescription = "Video",
                            tint = Color.White,
                            modifier = Modifier.size(32.dp),
                        )
                    }
                }
            }
            if (!item.isVideo) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(54.dp)
                        .clip(shape)
                        .background(c.surface3)
                        .clickable(role = Role.Button, onClick = onEdit)
                        .padding(horizontal = 16.dp),
                ) {
                    Icon(
                        Icons.Default.Edit,
                        contentDescription = null,
                        tint = c.ink,
                        modifier = Modifier.size(22.dp),
                    )
                    Text(
                        "Edit image",
                        color = c.ink,
                        fontSize = 15.sp,
                        fontWeight = FontWeight.Medium,
                        modifier = Modifier.weight(1f),
                    )
                    Icon(
                        Icons.Default.ChevronRight,
                        contentDescription = null,
                        tint = c.inkMuted,
                        modifier = Modifier.size(22.dp),
                    )
                }
            }
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.CenterHorizontally),
                modifier = Modifier
                    .fillMaxWidth()
                    .height(50.dp)
                    .clip(shape)
                    .background(c.primary)
                    .clickable(role = Role.Button, onClick = onAdd),
            ) {
                Icon(
                    Icons.Default.Add,
                    contentDescription = null,
                    tint = c.inkOnPrimary,
                    modifier = Modifier.size(20.dp),
                )
                Text("Add file", color = c.inkOnPrimary, fontSize = 15.sp, fontWeight = FontWeight.SemiBold)
            }
        }
    }
}
