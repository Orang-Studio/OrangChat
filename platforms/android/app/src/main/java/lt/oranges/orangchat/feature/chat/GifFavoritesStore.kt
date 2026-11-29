package lt.oranges.orangchat.feature.chat

import android.content.Context
import android.net.Uri
import dagger.hilt.android.qualifiers.ApplicationContext
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.serialization.Serializable
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.decodeFromJsonElement
import kotlinx.serialization.json.encodeToJsonElement
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.longOrNull
import kotlinx.serialization.json.put
import lt.oranges.orangchat.crypto.E2ee
import lt.oranges.orangchat.data.remote.ApiService
import lt.oranges.orangchat.data.remote.AttachmentUploader
import lt.oranges.orangchat.data.repository.StorageKeyRepository
import lt.oranges.orangchat.util.absoluteUrl
import okhttp3.OkHttpClient
import okhttp3.Request
import java.io.File
import java.io.IOException
import javax.inject.Inject
import javax.inject.Named
import javax.inject.Singleton

@Serializable
data class FavoriteGifFile(
    val id: String,
    val url: String,
    val fileId: String,
    val key: String,
    val nonce: String,
)

@Singleton
class GifFavoritesStore @Inject constructor(
    @ApplicationContext context: Context,
    private val storageKeys: StorageKeyRepository,
    private val api: ApiService,
    private val uploader: AttachmentUploader,
    @Named("download") private val downloadClient: OkHttpClient,
) {
    val localDir = File(context.filesDir, "favorite_gifs")

    private val prefs = context.getSharedPreferences("klipy", Context.MODE_PRIVATE)
    private val json = Json { ignoreUnknownKeys = true }

    private val mutableFavorites = MutableStateFlow(read())
    val favorites: StateFlow<List<KlipyGif>> = mutableFavorites.asStateFlow()

    private val jobs = Channel<suspend () -> Unit>(Channel.UNLIMITED)

    init {
        CoroutineScope(SupervisorJob() + Dispatchers.IO).launch {
            for (job in jobs) runCatching { job() }
        }
    }

    fun isFavorite(slug: String): Boolean = mutableFavorites.value.any { it.slug == slug }

    fun toggle(gif: KlipyGif) {
        val gone = mutableFavorites.value.find { it.slug == gif.slug }
        if (gone == null) {
            commit { listOf(gif.copy(savedAt = System.currentTimeMillis(), pending = true)) + it }
            sync()
            return
        }
        commit { list -> list.filterNot { it.slug == gif.slug } }
        if (gone.pending) return
        val url = wireUrl(gone)
        jobs.trySend {
            storageKeys.updateVault(VAULT) { current ->
                wire(remoteList(current).orEmpty().filterNot { it.str("url") == url })
            }
            gone.file?.let { api.releaseVaultFile(it.id) }
        }
    }

    fun sync() {
        jobs.trySend(::pull)
    }

    private suspend fun pull() {
        val stored = storageKeys.readVault(VAULT) ?: return
        val remote = remoteList(stored.value)
        val first = remote == null || !prefs.getBoolean(KEY_SYNCED, false)
        fun unsynced() = mutableFavorites.value.filter { first || it.pending }

        var merged = remote
        if (unsynced().isNotEmpty()) {
            for (gif in unsynced()) {
                if (localFile(gif.url) == null || gif.file != null) continue
                val file = runCatching { uploadLocal(gif) }.getOrNull() ?: continue
                commit { list -> list.map { if (it.url == gif.url) it.copy(file = file) else it } }
            }
            val ready = unsynced().filter { localFile(it.url) == null || it.file != null }.map(::toWire)
            val written = storageKeys.updateVault(VAULT) { current ->
                val list = remoteList(current).orEmpty()
                val urls = list.map { it.str("url") }.toSet()
                wire(ready.filterNot { it.str("url") in urls } + list)
            } ?: return
            merged = remoteList(written)
        }
        val gifs = merged?.mapNotNull(::fromWire) ?: return
        for (gif in gifs) runCatching { fetchLocal(gif) }
        prefs.edit().putBoolean(KEY_SYNCED, true).apply()
        val synced = gifs.map { it.url }.toSet()
        commit { list ->
            list.filter { (first || it.pending) && it.url !in synced }.map { it.copy(pending = true) } + gifs
        }
    }

    private suspend fun uploadLocal(gif: KlipyGif): FavoriteGifFile? {
        val source = localFile(gif.url)
            ?.takeIf { it.isFile && it.length() <= AttachmentUploader.MAX_LOCAL_ATTACHMENT }
            ?: return null
        val (attachment, sealed) = uploader.uploadSealedBytes(source.readBytes())
        if (!api.keepVaultFile(attachment.id).isSuccessful) throw IOException("Could not keep the GIF")
        return FavoriteGifFile(
            attachment.id,
            attachment.url,
            sealed.fileId,
            E2ee.toBase64(sealed.key),
            E2ee.toBase64(sealed.nonce),
        )
    }

    private fun fetchLocal(gif: KlipyGif) {
        val target = localFile(gif.url)?.takeUnless { it.isFile } ?: return
        val file = gif.file ?: return
        val url = absoluteUrl(file.url) ?: return
        val sealed = downloadClient.newCall(Request.Builder().url(url).build()).execute().use { response ->
            if (!response.isSuccessful) return
            response.body?.bytes() ?: return
        }
        val plain = E2ee.openFile(E2ee.fromBase64(file.key), E2ee.fromBase64(file.nonce), file.fileId, sealed)
        localDir.mkdirs()
        val part = File(localDir, "${target.name}.part")
        part.writeBytes(plain)
        part.renameTo(target)
    }

    @Synchronized
    private fun commit(change: (List<KlipyGif>) -> List<KlipyGif>) {
        val current = mutableFavorites.value
        val next = change(current).take(MAX_SAVED)
        val kept = next.map { it.url }.toSet()
        current.filter { it.url !in kept }.forEach { localFile(it.url)?.delete() }
        mutableFavorites.value = next
        prefs.edit().putString(KEY_FAVORITES, json.encodeToString(next)).apply()
    }

    fun localFile(url: String): File? =
        Uri.parse(url).takeIf { it.scheme == "file" }?.path?.let(::File)?.takeIf { it.parentFile == localDir }

    private fun wireUrl(gif: KlipyGif): String =
        localFile(gif.url)?.let { LOCAL + it.nameWithoutExtension } ?: gif.url

    private fun toWire(gif: KlipyGif): JsonObject = buildJsonObject {
        val local = localFile(gif.url) != null
        put("url", wireUrl(gif))
        put("label", gif.title)
        put("savedAt", gif.savedAt)
        put("slug", gif.slug)
        if (gif.slug.startsWith(FROM)) put("source", gif.slug.removePrefix(FROM))
        if (!local && gif.previewUrl != gif.url) put("preview", gif.previewUrl)
        if (gif.width > 0) put("width", gif.width)
        if (gif.height > 0) put("height", gif.height)
        gif.file?.let { put("file", json.encodeToJsonElement(it)) }
    }

    private fun fromWire(entry: JsonObject): KlipyGif? {
        val wireUrl = entry.str("url") ?: return null
        val local = wireUrl.startsWith(LOCAL)
        val url = if (local) {
            val id = wireUrl.removePrefix(LOCAL).takeIf { LOCAL_ID.matches(it) } ?: return null
            Uri.fromFile(File(localDir, "$id.gif")).toString()
        } else {
            wireUrl
        }
        return KlipyGif(
            slug = entry.str("slug") ?: entry.str("source")?.let { FROM + it } ?: wireUrl,
            title = entry.str("label").orEmpty(),
            previewUrl = if (local) url else entry.str("preview") ?: url,
            url = url,
            width = (entry["width"] as? JsonPrimitive)?.intOrNull ?: 0,
            height = (entry["height"] as? JsonPrimitive)?.intOrNull ?: 0,
            savedAt = (entry["savedAt"] as? JsonPrimitive)?.longOrNull ?: 0,
            file = entry["file"]?.let { runCatching { json.decodeFromJsonElement<FavoriteGifFile>(it) }.getOrNull() },
        )
    }

    private fun remoteList(value: JsonElement?): List<JsonObject>? =
        ((value as? JsonObject)?.get("gifs") as? JsonArray)?.filterIsInstance<JsonObject>()
            ?.filter { it.str("url") != null }
            ?: (value as? JsonObject)?.let { emptyList() }

    private fun wire(gifs: List<JsonObject>): JsonObject = buildJsonObject {
        put("v", 1)
        put("gifs", JsonArray(gifs.take(MAX_SAVED)))
    }

    private fun JsonObject.str(key: String): String? =
        (this[key] as? JsonPrimitive)?.takeIf { it.isString }?.content

    private fun read(): List<KlipyGif> = runCatching {
        prefs.getString(KEY_FAVORITES, null)?.let { json.decodeFromString<List<KlipyGif>>(it) }
    }.getOrNull().orEmpty()

    private companion object {
        const val KEY_FAVORITES = "favorite_gifs"
        const val KEY_SYNCED = "favorite_gifs_synced"
        const val VAULT = "favorite-gifs"
        const val MAX_SAVED = 100
        const val LOCAL = "local-gif:"
        const val FROM = "gif-from:"
        val LOCAL_ID = Regex("[0-9A-Za-z-]{1,64}")
    }
}