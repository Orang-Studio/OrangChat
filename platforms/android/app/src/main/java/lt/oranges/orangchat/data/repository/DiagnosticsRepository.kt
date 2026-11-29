package lt.oranges.orangchat.data.repository

import android.os.Build
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import lt.oranges.orangchat.BuildConfig
import lt.oranges.orangchat.data.remote.ApiService
import lt.oranges.orangchat.feature.report.ReportKind
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.MultipartBody
import okhttp3.RequestBody
import okhttp3.RequestBody.Companion.toRequestBody
import javax.inject.Inject
import javax.inject.Singleton

@Singleton
class DiagnosticsRepository @Inject constructor(
    private val api: ApiService,
) {
    suspend fun submit(
        kind: ReportKind,
        message: String,
        stackTrace: String? = null,
        details: String? = null,
        screenshot: ByteArray? = null,
    ): Result<Unit> = withContext(Dispatchers.IO) {
        runCatching {
            val response = api.submitDiagnosticReport(
                kind = kind.wire.text(),
                message = message.ifBlank { "(no message)" }.text(),
                appVersion = "${BuildConfig.VERSION_NAME} (${BuildConfig.VERSION_CODE})".text(),
                osVersion = "Android ${Build.VERSION.RELEASE} (API ${Build.VERSION.SDK_INT})".text(),
                deviceModel = "${Build.MANUFACTURER} ${Build.MODEL}".text(),
                stackTrace = stackTrace?.takeIf { it.isNotBlank() }?.text(),
                details = details?.takeIf { it.isNotBlank() }?.text(),
                screenshot = screenshot?.takeIf { it.isNotEmpty() }?.let {
                    MultipartBody.Part.createFormData(
                        "screenshot",
                        "screenshot.jpg",
                        it.toRequestBody("image/jpeg".toMediaType()),
                    )
                },
            )
            if (!response.isSuccessful) error("Report rejected (${response.code()})")
        }
    }

    private fun String.text(): RequestBody = toRequestBody("text/plain".toMediaType())
}