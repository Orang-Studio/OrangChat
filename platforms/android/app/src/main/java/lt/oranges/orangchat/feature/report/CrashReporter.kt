package lt.oranges.orangchat.feature.report

import android.content.Context
import org.json.JSONObject
import java.io.File
import java.io.PrintWriter
import java.io.StringWriter

object CrashReporter {
    private const val FILE_NAME = "pending-crash.json"
    private const val MAX_STACK_CHARS = 20_000

    fun install(context: Context) {
        val appContext = context.applicationContext
        val previous = Thread.getDefaultUncaughtExceptionHandler()
        Thread.setDefaultUncaughtExceptionHandler { thread, error ->
            runCatching { write(appContext, error) }
            previous?.uncaughtException(thread, error)
        }
    }

    fun consume(context: Context): PendingReport? {
        val file = File(context.applicationContext.filesDir, FILE_NAME)
        if (!file.exists()) return null
        val report = runCatching {
            val json = JSONObject(file.readText())
            PendingReport(
                kind = ReportKind.CRASH,
                message = json.optString("message").ifBlank { "Unknown crash" },
                stackTrace = json.optString("stackTrace").takeIf { it.isNotBlank() },
            )
        }.getOrNull()
        file.delete()
        return report
    }

    private fun write(context: Context, error: Throwable) {
        val stack = StringWriter().also { error.printStackTrace(PrintWriter(it)) }.toString()
        val json = JSONObject()
            .put("message", "${error.javaClass.name}: ${error.message ?: "(no message)"}")
            .put("stackTrace", stack.take(MAX_STACK_CHARS))
            .put("at", System.currentTimeMillis())
        File(context.filesDir, FILE_NAME).writeText(json.toString())
    }
}