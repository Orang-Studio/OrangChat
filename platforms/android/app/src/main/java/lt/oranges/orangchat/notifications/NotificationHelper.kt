package lt.oranges.orangchat.notifications

import android.annotation.SuppressLint
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.BitmapShader
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.Shader
import android.graphics.Typeface
import android.graphics.drawable.BitmapDrawable
import android.graphics.drawable.Drawable
import android.net.Uri
import android.util.LruCache
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.app.Person
import androidx.core.app.RemoteInput
import androidx.core.content.ContextCompat
import androidx.core.content.FileProvider
import androidx.core.content.LocusIdCompat
import androidx.core.content.pm.ShortcutInfoCompat
import androidx.core.content.pm.ShortcutManagerCompat
import androidx.core.graphics.drawable.IconCompat
import coil.imageLoader
import coil.request.ImageRequest
import coil.request.SuccessResult
import coil.size.Scale
import dagger.hilt.android.qualifiers.ApplicationContext
import java.io.File
import java.security.MessageDigest
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeoutOrNull
import org.json.JSONArray
import org.json.JSONObject
import lt.oranges.orangchat.MainActivity
import lt.oranges.orangchat.feature.chat.BubbleActivity
import lt.oranges.orangchat.R
import lt.oranges.orangchat.data.model.DmCall
import lt.oranges.orangchat.data.local.TokenStore
import lt.oranges.orangchat.util.absoluteUrl
import javax.inject.Inject
import javax.inject.Singleton

@Singleton
class NotificationHelper @Inject constructor(
    @ApplicationContext private val context: Context,
    private val tokenStore: TokenStore,
) {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val history = context.getSharedPreferences("notification_messages", Context.MODE_PRIVATE)
    private val historyLock = Any()
    private val notificationGenerations = mutableMapOf<String, Long>()
    private val avatarCache = LruCache<String, Bitmap>(32)
    private val initialsCache = LruCache<String, Bitmap>(32)

    init {
        if (history.getInt("schema", 0) < HISTORY_SCHEMA) {
            history.edit().clear().putInt("schema", HISTORY_SCHEMA).apply()
        }
        createChannels()
    }

    private fun createChannels() {
        val manager = context.getSystemService(NotificationManager::class.java)
        val messages = NotificationChannel(
            CHANNEL_MESSAGES,
            "Messages",
            NotificationManager.IMPORTANCE_HIGH,
        ).apply { description = "New messages, mentions and direct messages" }
        manager.createNotificationChannel(messages)

        val calls = NotificationChannel(
            CHANNEL_CALLS,
            "Calls",
            NotificationManager.IMPORTANCE_HIGH,
        ).apply {
            description = "Incoming and ongoing voice and video calls"
            setSound(null, null)
            enableVibration(false)
            setShowBadge(false)
            lockscreenVisibility = android.app.Notification.VISIBILITY_PUBLIC
        }
        manager.createNotificationChannel(calls)

        val security = NotificationChannel(
            CHANNEL_SECURITY,
            "Account security",
            NotificationManager.IMPORTANCE_HIGH,
        ).apply {
            description = "Encryption and account changes that need your attention"
            lockscreenVisibility = android.app.Notification.VISIBILITY_PRIVATE
        }
        manager.createNotificationChannel(security)
    }

    @SuppressLint("MissingPermission")
    fun notifySecurity(tag: String, title: String, body: String) {
        if (!hasPermission()) return
        val intent = Intent(context, MainActivity::class.java).apply {
            flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP
        }
        val pending = PendingIntent.getActivity(
            context,
            tag.hashCode(),
            intent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
        val notification = NotificationCompat.Builder(context, CHANNEL_SECURITY)
            .setSmallIcon(R.drawable.ic_notification)
            .setContentTitle(title)
            .setContentText(body)
            .setStyle(NotificationCompat.BigTextStyle().bigText(body))
            .setCategory(NotificationCompat.CATEGORY_ERROR)
            .setPriority(NotificationCompat.PRIORITY_HIGH)
            .setAutoCancel(true)
            .setOngoing(false)
            .setContentIntent(pending)
            .build()
        if (hasPermission()) {
            NotificationManagerCompat.from(context).notify(tag.hashCode(), notification)
        }
    }

    fun hasPermission(): Boolean = hasNotificationPermission(context)

    fun notifyMessage(
        channelId: String,
        title: String,
        body: String,
        senderId: String = title,
        senderName: String = title,
        senderAvatarUrl: String? = null,
        isGroup: Boolean = false,
        messageId: String? = null,
        imageUrl: String? = null,
        awaitRefinement: Boolean = false,
    ) {
        val staged = stageMessage(
            channelId, title, preview(body, senderName, isGroup), senderId, senderName,
            senderAvatarUrl, isGroup, messageId, imageUrl?.takeIf { previewsEnabled },
        ) ?: return
        staged.post()
        val refine = staged.refine ?: return
        val job = scope.launch { refine() }
        if (awaitRefinement) runBlocking { withTimeoutOrNull(REFINE_WAIT_MS) { job.join() } }
    }

    private fun preview(body: String, senderName: String, isGroup: Boolean): String = when {
        previewsEnabled -> body
        isGroup -> "New message from $senderName"
        else -> "New message"
    }

    val previewsEnabled: Boolean get() = tokenStore.notificationPreviews

    private class Staged(val post: () -> Unit, val refine: (suspend () -> Unit)?)

    private fun stageMessage(
        channelId: String,
        title: String,
        body: String,
        senderId: String,
        senderName: String,
        senderAvatarUrl: String?,
        isGroup: Boolean,
        messageId: String?,
        imageUrl: String?,
    ): Staged? {
        if (!hasPermission()) return null
        if (isMuted(channelId)) return null
        if (messageId != null && synchronized(historyLock) {
                storedMessages(channelId).any { it.messageId == messageId }
            }
        ) {
            return null
        }

        history.edit()
            .putString("meta:$channelId", JSONObject()
                .put("title", title)
                .put("isGroup", isGroup)
                .put("avatarUrl", senderAvatarUrl.orEmpty())
                .toString())
            .commit()

        val (messages, generation) = synchronized(historyLock) {
            val messages = appendMessage(
                channelId, body, senderId, senderName, senderAvatarUrl, messageId, imageUrl,
            )
            val generation = (notificationGenerations[channelId] ?: 0L) + 1L
            notificationGenerations[channelId] = generation
            messages to generation
        }
        val post = {
            val avatar = avatarFor(senderAvatarUrl, senderName)
            postConversationMessage(
                channelId, title, body, senderId, senderName, avatar, avatar, isGroup, messages, generation,
            )
        }
        val pending = messages.any { isAvatarPending(it.avatarUrl) || isImagePending(it.imageUrl) }
        val refine: (suspend () -> Unit)? = if (pending) {
            suspend {
                refreshMedia(messages)
                val avatar = avatarFor(senderAvatarUrl, senderName)
                postConversationMessage(
                    channelId, title, body, senderId, senderName, avatar, avatar, isGroup,
                    messages, generation, alertOnce = true,
                )
            }
        } else {
            null
        }
        return Staged(post, refine)
    }

    private suspend fun refreshMedia(messages: List<StoredMessage>) = coroutineScope {
        val avatars = messages.mapNotNull { absoluteUrl(it.avatarUrl) }.distinct()
            .filter { isAvatarPending(it) }
            .map { url -> async { loadAvatar(url) } }
        val images = messages.mapNotNull { absoluteUrl(it.imageUrl) }.distinct()
            .filter { isImagePending(it) }
            .map { url -> async { loadImagePreview(url) } }
        (avatars + images).awaitAll()
    }

    private fun isAvatarPending(rawUrl: String?): Boolean {
        val url = absoluteUrl(rawUrl) ?: return false
        if (isStale(url)) return true
        return avatarCache.get(url) == null && !avatarFile(url).exists()
    }

    private fun isImagePending(rawUrl: String?): Boolean {
        val url = absoluteUrl(rawUrl) ?: return false
        return !imagePreviewFile(url).exists()
    }

    @SuppressLint("MissingPermission")
    private fun postConversationMessage(
        channelId: String,
        title: String,
        body: String,
        senderId: String,
        senderName: String,
        senderAvatar: Bitmap?,
        conversationIcon: Bitmap,
        isGroup: Boolean,
        messages: List<StoredMessage>,
        generation: Long,
        alertOnce: Boolean = false,
    ) {
        val intent = Intent(context, MainActivity::class.java).apply {
            action = Intent.ACTION_VIEW
            flags = Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP
            putExtra(EXTRA_CHANNEL_ID, channelId)
        }
        val pending = PendingIntent.getActivity(
            context,
            channelId.hashCode(),
            intent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )

        val sender = Person.Builder()
            .setName(senderName)
            .setKey(senderId)
            .apply { senderAvatar?.let { setIcon(IconCompat.createWithBitmap(it)) } }
            .build()
        val self = Person.Builder().setName("You").setKey(SELF_KEY).build()
        val shortcutId = CONVERSATION_SHORTCUT_PREFIX + channelId
        val shortcut = ShortcutInfoCompat.Builder(context, shortcutId)
            .setShortLabel(title)
            .setLongLived(true)
            .setLocusId(LocusIdCompat(shortcutId))
            .setPerson(sender)
            .setIntent(intent)
            .setIcon(IconCompat.createWithBitmap(conversationIcon))
            .setCategories(setOf(CONVERSATION_CATEGORY))
            .build()
        ShortcutManagerCompat.pushDynamicShortcut(context, shortcut)

        val style = NotificationCompat.MessagingStyle(self).setGroupConversation(isGroup)
        messages.forEach { message ->
            val person = if (message.senderId == SELF_KEY) {
                self
            } else {
                Person.Builder()
                    .setName(message.senderName)
                    .setKey(message.senderId)
                    .setIcon(IconCompat.createWithBitmap(avatarFor(message.avatarUrl, message.senderName)))
                    .build()
            }
            val item = NotificationCompat.MessagingStyle.Message(message.body, message.timestamp, person)
            imagePreviewUri(message.imageUrl)?.let { item.setData(IMAGE_PREVIEW_MIME, it) }
            style.addMessage(item)
        }
        if (isGroup) style.conversationTitle = title

        val builder = NotificationCompat.Builder(context, CHANNEL_MESSAGES)
            .setSmallIcon(R.drawable.ic_notification)
            .setContentTitle(title)
            .setContentText(body)
            .setLargeIcon(conversationIcon)
            .setStyle(style)
            .setShortcutInfo(shortcut)
            .setShortcutId(shortcutId)
            .setLocusId(LocusIdCompat(shortcutId))
            .setBubbleMetadata(bubbleMetadata(channelId, conversationIcon))
            .setAutoCancel(true)
            .setPriority(NotificationCompat.PRIORITY_HIGH)
            .setCategory(NotificationCompat.CATEGORY_MESSAGE)
            .setOnlyAlertOnce(alertOnce)
            .setContentIntent(pending)
        if (!isGroup) {
            builder.addAction(replyAction(channelId))
            builder.addAction(markReadAction(channelId))
            builder.addAction(muteAction(channelId))
        }
        val notification = builder.build()

        synchronized(historyLock) {
            if (notificationGenerations[channelId] != generation) return@synchronized
            runCatching {
                NotificationManagerCompat.from(context)
                    .notify(channelId.hashCode(), notification)
            }
        }
    }

    private fun bubbleMetadata(channelId: String, icon: Bitmap): NotificationCompat.BubbleMetadata {
        val intent = Intent(context, BubbleActivity::class.java).apply {
            action = Intent.ACTION_VIEW
            putExtra(EXTRA_CHANNEL_ID, channelId)
        }
        val pending = PendingIntent.getActivity(
            context,
            BUBBLE_REQUEST_OFFSET + channelId.hashCode(),
            intent,
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_MUTABLE,
        )
        return NotificationCompat.BubbleMetadata.Builder(pending, IconCompat.createWithBitmap(icon))
            .setDesiredHeight(BUBBLE_HEIGHT_DP)
            .setAutoExpandBubble(false)
            .setSuppressNotification(false)
            .build()
    }

    private fun avatarFor(rawUrl: String?, name: String): Bitmap {
        val url = absoluteUrl(rawUrl) ?: return initialsAvatar(name)
        return avatarCache.get(url) ?: loadAvatarFromDisk(url) ?: initialsAvatar(name)
    }

    private fun isStale(url: String): Boolean {
        if (!url.contains(ASSET_ROUTE)) return false
        val modified = avatarFile(url).lastModified()
        return modified > 0L && System.currentTimeMillis() - modified > ASSET_MAX_AGE_MS
    }

    private fun loadAvatarFromDisk(url: String): Bitmap? {
        File(context.cacheDir, "avatars/${digest(url)}.img").delete()
        val file = avatarFile(url)
        if (!file.exists()) return null
        val bitmap = runCatching { BitmapFactory.decodeFile(file.path) }.getOrNull()
        if (bitmap == null) {
            file.delete()
            return null
        }
        return bitmap.also { avatarCache.put(url, it) }
    }

    private fun digest(url: String): String =
        MessageDigest.getInstance("SHA-256")
            .digest(url.toByteArray())
            .joinToString("") { "%02x".format(it) }

    private fun avatarFile(url: String): File = File(context.cacheDir, "avatars/${digest(url)}.png")

    private suspend fun loadAvatar(url: String): Bitmap? {
        val source = loadBitmapViaCoil(url, AVATAR_PX * 2, Scale.FILL) ?: return null
        val avatar = circleCrop(source)
        avatarCache.put(url, avatar)
        writeAtomically(avatarFile(url)) { avatar.compress(Bitmap.CompressFormat.PNG, 100, it) }
        return avatar
    }

    private fun imagePreviewFile(url: String): File =
        File(context.cacheDir, "camera/notif-${digest(url)}.webp")

    private suspend fun loadImagePreview(url: String) {
        val bitmap = loadBitmapViaCoil(url, IMAGE_PREVIEW_PX) ?: return
        pruneImagePreviews()
        writeAtomically(imagePreviewFile(url)) {
            bitmap.compress(Bitmap.CompressFormat.WEBP_LOSSY, 85, it)
        }
    }

    private fun pruneImagePreviews() {
        val cutoff = System.currentTimeMillis() - IMAGE_PREVIEW_MAX_AGE_MS
        File(context.cacheDir, "camera")
            .listFiles { file -> file.name.startsWith("notif-") && file.lastModified() < cutoff }
            ?.forEach(File::delete)
    }

    private fun imagePreviewUri(rawUrl: String?): Uri? {
        val url = absoluteUrl(rawUrl) ?: return null
        val file = imagePreviewFile(url).takeIf(File::exists) ?: return null
        return runCatching {
            FileProvider.getUriForFile(context, "${context.packageName}.fileprovider", file).also {
                context.grantUriPermission(SYSTEM_UI_PACKAGE, it, Intent.FLAG_GRANT_READ_URI_PERMISSION)
            }
        }.getOrNull()
    }

    private fun writeAtomically(file: File, write: (java.io.OutputStream) -> Boolean) {
        runCatching {
            file.parentFile?.mkdirs()
            val temp = File(file.parentFile, "${file.name}.tmp")
            val written = temp.outputStream().use(write)
            if (written && temp.renameTo(file)) return
            temp.delete()
        }
    }

    private suspend fun loadBitmapViaCoil(
        url: String,
        maxSizePx: Int,
        scale: Scale = Scale.FIT,
    ): Bitmap? {
        val request = ImageRequest.Builder(context)
            .data(url)
            .size(maxSizePx)
            .scale(scale)
            .allowHardware(false)
            .build()
        val result = withTimeoutOrNull(MEDIA_TIMEOUT_MS) { context.imageLoader.execute(request) }
        val drawable = (result as? SuccessResult)?.drawable ?: return null
        return runCatching { drawable.toSoftwareBitmap(maxSizePx) }.getOrNull()
    }

    private fun Drawable.toSoftwareBitmap(fallbackPx: Int): Bitmap {
        if (this is BitmapDrawable) {
            bitmap?.takeIf { it.config != Bitmap.Config.HARDWARE }?.let { return it }
        }
        val width = intrinsicWidth.takeIf { it > 0 } ?: fallbackPx
        val height = intrinsicHeight.takeIf { it > 0 } ?: fallbackPx
        val output = Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888)
        setBounds(0, 0, width, height)
        draw(Canvas(output))
        return output
    }

    private fun circleCrop(source: Bitmap): Bitmap {
        val edge = minOf(source.width, source.height).coerceAtLeast(1)
        val output = Bitmap.createBitmap(AVATAR_PX, AVATAR_PX, Bitmap.Config.ARGB_8888)
        val scale = AVATAR_PX.toFloat() / edge
        val shader = BitmapShader(source, Shader.TileMode.CLAMP, Shader.TileMode.CLAMP).apply {
            setLocalMatrix(
                Matrix().apply {
                    setScale(scale, scale)
                    postTranslate(
                        (AVATAR_PX - source.width * scale) / 2f,
                        (AVATAR_PX - source.height * scale) / 2f,
                    )
                },
            )
        }
        val radius = AVATAR_PX / 2f
        Canvas(output).drawCircle(
            radius,
            radius,
            radius,
            Paint(Paint.ANTI_ALIAS_FLAG).apply { this.shader = shader },
        )
        return output
    }

    private fun initialsAvatar(name: String): Bitmap {
        val letter = name.trim().take(1).uppercase().ifBlank { "?" }
        initialsCache.get(letter)?.let { return it }
        val bitmap = Bitmap.createBitmap(AVATAR_PX, AVATAR_PX, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(bitmap)
        val radius = AVATAR_PX / 2f
        canvas.drawCircle(
            radius,
            radius,
            radius,
            Paint(Paint.ANTI_ALIAS_FLAG).apply { color = AVATAR_FALLBACK_COLOR },
        )
        val text = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = Color.WHITE
            textSize = AVATAR_PX * 0.44f
            textAlign = Paint.Align.CENTER
            typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
        }
        canvas.drawText(letter, radius, radius - (text.descent() + text.ascent()) / 2f, text)
        initialsCache.put(letter, bitmap)
        return bitmap
    }

    private data class StoredMessage(
        val body: String,
        val timestamp: Long,
        val senderId: String,
        val senderName: String,
        val avatarUrl: String?,
        val messageId: String?,
        val imageUrl: String? = null,
    )

    private fun appendMessage(
        channelId: String,
        body: String,
        senderId: String,
        senderName: String,
        avatarUrl: String?,
        messageId: String?,
        imageUrl: String? = null,
    ): List<StoredMessage> = synchronized(historyLock) {
        val messages = (
            storedMessages(channelId).filterNot { messageId != null && it.messageId == messageId } +
                StoredMessage(
                    body, System.currentTimeMillis(), senderId, senderName, avatarUrl, messageId, imageUrl,
                )
            ).takeLast(MAX_CONVERSATION_MESSAGES)
        history.edit().putString("conversation:$channelId", serialize(messages)).commit()
        messages
    }

    private fun storedMessages(channelId: String): List<StoredMessage> {
        val raw = history.getString("conversation:$channelId", "[]")
        val array = runCatching { JSONArray(raw) }.getOrElse { JSONArray() }
        return buildList {
            for (index in 0 until array.length()) {
                val item = array.optJSONObject(index) ?: continue
                add(StoredMessage(
                    body = item.optString("body"),
                    timestamp = item.optLong("timestamp"),
                    senderId = item.optString("senderId"),
                    senderName = item.optString("senderName"),
                    avatarUrl = item.optString("avatarUrl").ifBlank { null },
                    messageId = item.optString("messageId").ifBlank { null },
                    imageUrl = item.optString("imageUrl").ifBlank { null },
                ))
            }
        }
    }

    private fun serialize(messages: List<StoredMessage>): String {
        val array = JSONArray()
        messages.forEach { item ->
            array.put(JSONObject()
                .put("body", item.body)
                .put("timestamp", item.timestamp)
                .put("senderId", item.senderId)
                .put("senderName", item.senderName)
                .put("avatarUrl", item.avatarUrl.orEmpty())
                .put("messageId", item.messageId ?: "")
                .put("imageUrl", item.imageUrl.orEmpty()))
        }
        return array.toString()
    }

    fun clearConversationNotifications(channelId: String) {
        synchronized(historyLock) {
            notificationGenerations[channelId] =
                (notificationGenerations[channelId] ?: 0L) + 1L
            history.edit().remove("conversation:$channelId").commit()
        }
        runCatching {
            NotificationManagerCompat.from(context).cancel(channelId.hashCode())
        }
    }

    fun appendOwnReply(channelId: String, text: String) {
        if (!hasPermission()) return
        val (messages, generation, isGroup, title, avatarUrl) = synchronized(historyLock) {
            val messages = appendMessage(channelId, text, SELF_KEY, "You", null, null)
            val generation = (notificationGenerations[channelId] ?: 0L) + 1L
            notificationGenerations[channelId] = generation
            val meta = runCatching { JSONObject(history.getString("meta:$channelId", "{}").orEmpty()) }
                .getOrElse { JSONObject() }
            ReplyContext(messages, generation, meta.optBoolean("isGroup", false),
                meta.optString("title").ifBlank { "OrangChat" },
                meta.optString("avatarUrl").ifBlank { null })
        }
        scope.launch {
            refreshConversationAvatar(avatarUrl)
            postConversationMessage(
                channelId, title, text, SELF_KEY, "You", null, avatarFor(avatarUrl, title),
                isGroup, messages, generation, alertOnce = true,
            )
        }
    }

    fun markReplyUnsent(channelId: String) {
        appendOwnReply(channelId, UNSENT_MARKER)
    }

    fun clearUnsentMarkers(channelId: String) {
        if (!hasPermission()) return
        val key = "conversation:$channelId"
        val (messages, generation, isGroup, title, avatarUrl) = synchronized(historyLock) {
            val stored = storedMessages(channelId)
            val kept = stored.filterNot { it.body == UNSENT_MARKER }
            if (kept.size == stored.size) return
            history.edit().putString(key, serialize(kept)).commit()
            val generation = (notificationGenerations[channelId] ?: 0L) + 1L
            notificationGenerations[channelId] = generation
            val meta = runCatching { JSONObject(history.getString("meta:$channelId", "{}").orEmpty()) }
                .getOrElse { JSONObject() }
            ReplyContext(kept, generation, meta.optBoolean("isGroup", false),
                meta.optString("title").ifBlank { "OrangChat" },
                meta.optString("avatarUrl").ifBlank { null })
        }
        if (messages.isEmpty()) return
        scope.launch {
            refreshConversationAvatar(avatarUrl)
            postConversationMessage(
                channelId, title, messages.last().body, SELF_KEY, "You", null,
                avatarFor(avatarUrl, title), isGroup, messages, generation, alertOnce = true,
            )
        }
    }

    private suspend fun refreshConversationAvatar(rawUrl: String?) {
        val url = absoluteUrl(rawUrl) ?: return
        if (isAvatarPending(url)) loadAvatar(url)
    }

    private data class ReplyContext(
        val messages: List<StoredMessage>,
        val generation: Long,
        val isGroup: Boolean,
        val title: String,
        val avatarUrl: String?,
    )

    fun muteFor(channelId: String, millis: Long) {
        history.edit().putLong("mute:$channelId", System.currentTimeMillis() + millis).commit()
    }

    private fun isMuted(channelId: String): Boolean =
        history.getLong("mute:$channelId", 0L) > System.currentTimeMillis()

    private fun replyAction(channelId: String): NotificationCompat.Action {
        val remoteInput = RemoteInput.Builder(KEY_REPLY).setLabel("Reply").build()
        val pending = PendingIntent.getBroadcast(
            context,
            channelId.hashCode() xor REPLY_SALT,
            actionIntent(NotificationActionReceiver.ACTION_REPLY, channelId),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_MUTABLE,
        )
        return NotificationCompat.Action.Builder(R.drawable.ic_notification, "Reply", pending)
            .addRemoteInput(remoteInput)
            .setAllowGeneratedReplies(true)
            .setSemanticAction(NotificationCompat.Action.SEMANTIC_ACTION_REPLY)
            .setShowsUserInterface(false)
            .build()
    }

    private fun markReadAction(channelId: String): NotificationCompat.Action {
        val pending = PendingIntent.getBroadcast(
            context,
            channelId.hashCode() xor MARK_READ_SALT,
            actionIntent(NotificationActionReceiver.ACTION_MARK_READ, channelId),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
        return NotificationCompat.Action.Builder(R.drawable.ic_notification, "Mark as read", pending)
            .setSemanticAction(NotificationCompat.Action.SEMANTIC_ACTION_MARK_AS_READ)
            .setShowsUserInterface(false)
            .build()
    }

    private fun muteAction(channelId: String): NotificationCompat.Action {
        val pending = PendingIntent.getBroadcast(
            context,
            channelId.hashCode() xor MUTE_SALT,
            actionIntent(NotificationActionReceiver.ACTION_MUTE, channelId),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
        return NotificationCompat.Action.Builder(R.drawable.ic_notification, "Mute 1h", pending)
            .setSemanticAction(NotificationCompat.Action.SEMANTIC_ACTION_MUTE)
            .setShowsUserInterface(false)
            .build()
    }

    private fun actionIntent(action: String, channelId: String): Intent =
        Intent(context, NotificationActionReceiver::class.java).apply {
            this.action = action
            setPackage(context.packageName)
            putExtra(EXTRA_CHANNEL_ID, channelId)
        }

    @SuppressLint("MissingPermission")
    fun notifyIncomingCall(call: DmCall) {
        if (!hasPermission()) return

        val full = PendingIntent.getActivity(
            context,
            call.channelId.hashCode(),
            Intent(context, MainActivity::class.java).apply {
                flags = Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP
                putExtra(EXTRA_CHANNEL_ID, call.channelId)
                putExtra(EXTRA_INCOMING_CALL, true)
            },
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )

        val kind = if (call.video) "video call" else "voice call"
        val notification = NotificationCompat.Builder(context, CHANNEL_CALLS)
            .setSmallIcon(R.drawable.ic_notification)
            .setLargeIcon(
                avatarFor(call.caller.avatarUrl, call.caller.displayName),
            )
            .setContentTitle("Incoming $kind")
            .setContentText(
                if (call.isGroup) "${call.caller.displayName} started a $kind"
                else "${call.caller.displayName} is calling",
            )
            .setPriority(NotificationCompat.PRIORITY_MAX)
            .setCategory(NotificationCompat.CATEGORY_CALL)
            .setOngoing(true)
            .setAutoCancel(false)
            .setContentIntent(full)
            .setFullScreenIntent(full, true)
            .build()

        runCatching {
            NotificationManagerCompat.from(context).notify(callNotificationId(call.channelId), notification)
        }
    }

    @SuppressLint("MissingPermission")
    fun notifyPushCall(
        channelId: String,
        title: String,
        body: String,
        callerName: String,
        callerAvatarUrl: String?,
    ) {
        if (!hasPermission()) return
        val full = PendingIntent.getActivity(
            context,
            channelId.hashCode(),
            Intent(context, MainActivity::class.java).apply {
                flags = Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP
                putExtra(EXTRA_CHANNEL_ID, channelId)
                putExtra(EXTRA_INCOMING_CALL, true)
            },
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
        val ring = { avatar: Bitmap ->
            val notification = NotificationCompat.Builder(context, CHANNEL_CALLS)
                .setSmallIcon(R.drawable.ic_notification)
                .setLargeIcon(avatar)
                .setContentTitle(title)
                .setContentText(body)
                .setPriority(NotificationCompat.PRIORITY_MAX)
                .setCategory(NotificationCompat.CATEGORY_CALL)
                .setOngoing(true)
                .setOnlyAlertOnce(true)
                .setContentIntent(full)
                .setFullScreenIntent(full, true)
                .build()
            runCatching {
                NotificationManagerCompat.from(context)
                    .notify(callNotificationId(channelId), notification)
            }
            Unit
        }
        ring(avatarFor(callerAvatarUrl, callerName))
        val url = absoluteUrl(callerAvatarUrl) ?: return
        if (isAvatarPending(url)) {
            scope.launch {
                loadAvatar(url)
                ring(avatarFor(url, callerName))
            }
        }
    }

    fun cancelCall(channelId: String) {
        runCatching {
            NotificationManagerCompat.from(context).cancel(callNotificationId(channelId))
        }
    }

    fun buildOngoingCallNotification(): android.app.Notification {
        val pending = PendingIntent.getActivity(
            context,
            ONGOING_CALL_ID,
            Intent(context, MainActivity::class.java).apply {
                flags = Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP
            },
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE,
        )
        return NotificationCompat.Builder(context, CHANNEL_CALLS)
            .setSmallIcon(R.drawable.ic_notification)
            .setContentTitle("Call in progress")
            .setContentText("Tap to return to the call")
            .setCategory(NotificationCompat.CATEGORY_CALL)
            .setOngoing(true)
            .setContentIntent(pending)
            .build()
    }

    private fun callNotificationId(channelId: String): Int = channelId.hashCode() xor CALL_ID_SALT

    companion object {
        const val CHANNEL_MESSAGES = "messages"
        const val CHANNEL_CALLS = "calls"
        const val CHANNEL_SECURITY = "security"
        const val EXTRA_CHANNEL_ID = "channelId"
        const val EXTRA_INCOMING_CALL = "incomingCall"
        const val KEY_REPLY = "key_reply"
        private const val SELF_KEY = "orangchat:self"
        private const val UNSENT_MARKER = "⚠ Not sent yet - retrying"
        private const val REPLY_SALT = 0x5E01
        private const val MARK_READ_SALT = 0x4EAD
        private const val MUTE_SALT = 0x3B7E
        const val ONGOING_CALL_ID = 0x0CA11
        private const val CALL_ID_SALT = 0x7C_A11
        private const val CONVERSATION_CATEGORY = "lt.oranges.orangchat.CONVERSATION"
        const val CONVERSATION_SHORTCUT_PREFIX = "conversation:"
        private const val BUBBLE_REQUEST_OFFSET = 0x0B0B
        private const val BUBBLE_HEIGHT_DP = 600
        private const val MAX_CONVERSATION_MESSAGES = 10
        private const val HISTORY_SCHEMA = 3
        private const val AVATAR_PX = 128
        private const val MEDIA_TIMEOUT_MS = 8_000L
        private const val REFINE_WAIT_MS = 2_500L
        private const val IMAGE_PREVIEW_PX = 1024
        private const val IMAGE_PREVIEW_MIME = "image/webp"
        private const val IMAGE_PREVIEW_MAX_AGE_MS = 2L * 24 * 60 * 60 * 1000
        private const val SYSTEM_UI_PACKAGE = "com.android.systemui"
        private const val ASSET_ROUTE = "/api/media/asset/"
        private const val ASSET_MAX_AGE_MS = 12L * 60 * 60 * 1000
        private const val AVATAR_FALLBACK_COLOR = 0xFFFF6A1A.toInt()
    }
}