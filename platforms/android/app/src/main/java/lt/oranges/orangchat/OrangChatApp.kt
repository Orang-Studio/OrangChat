package lt.oranges.orangchat

import android.app.Application
import coil.ImageLoader
import coil.ImageLoaderFactory
import coil.decode.GifDecoder
import coil.decode.SvgDecoder
import coil.decode.ImageDecoderDecoder
import coil.decode.VideoFrameDecoder
import coil.disk.DiskCache
import coil.memory.MemoryCache
import android.os.Build
import androidx.compose.ui.text.font.createFontFamilyResolver
import dagger.hilt.android.HiltAndroidApp
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch
import kotlinx.coroutines.supervisorScope
import javax.inject.Inject
import okhttp3.OkHttpClient
import lt.oranges.orangchat.data.repository.NameFontCatalogRepository
import lt.oranges.orangchat.feature.report.CrashReporter
import lt.oranges.orangchat.feature.report.PendingReportStore
import lt.oranges.orangchat.ui.theme.nameFontFamily
import lt.oranges.orangchat.util.AppForegroundState
import lt.oranges.orangchat.util.RemoteI18n

@HiltAndroidApp
class OrangChatApp : Application(), ImageLoaderFactory {
    @Inject lateinit var pendingReportStore: PendingReportStore
    @Inject lateinit var nameFontCatalogRepository: NameFontCatalogRepository
    @Inject lateinit var okHttpClient: dagger.Lazy<OkHttpClient>

    private val startupScope = CoroutineScope(SupervisorJob() + Dispatchers.IO)

    override fun onCreate() {
        super.onCreate()
        CrashReporter.install(this)
        CrashReporter.consume(this)?.let(pendingReportStore::offer)
        RemoteI18n.init(applicationContext)
        RemoteI18n.start()
        AppForegroundState.register()
        preloadNameFonts()
    }

    private fun preloadNameFonts() {
        val resolver = createFontFamilyResolver(this)
        val families = nameFontCatalogRepository.catalog.value.fonts
            .mapNotNull(::nameFontFamily)
            .distinct()
        startupScope.launch {
            supervisorScope {
                families.forEach { family ->
                    launch { runCatching { resolver.preload(family) } }
                }
            }
        }
    }

    override fun newImageLoader(): ImageLoader =
        ImageLoader.Builder(this)
            .okHttpClient { okHttpClient.get() }
            .components {
                if (Build.VERSION.SDK_INT >= 28) add(ImageDecoderDecoder.Factory())
                else add(GifDecoder.Factory())
                add(VideoFrameDecoder.Factory())
                add(SvgDecoder.Factory())
            }
            .memoryCache {
                MemoryCache.Builder(this)
                    .maxSizePercent(0.25)
                    .build()
            }
            .diskCache {
                DiskCache.Builder()
                    .directory(cacheDir.resolve("image_cache"))
                    .maxSizeBytes(256L * 1024 * 1024)
                    .build()
            }
            .crossfade(true)
            .build()
}