package lt.oranges.orangchat.feature.report

enum class ReportKind(val wire: String) {
    CRASH("crash"),

    SHAKE("shake"),

    MANUAL("manual"),
}

data class PendingReport(
    val kind: ReportKind,
    val message: String,
    val stackTrace: String? = null,
    val screenshot: ByteArray? = null,
) {
    override fun equals(other: Any?): Boolean {
        if (this === other) return true
        if (other !is PendingReport) return false
        return kind == other.kind &&
            message == other.message &&
            stackTrace == other.stackTrace &&
            screenshot.contentEquals(other.screenshot)
    }

    override fun hashCode(): Int {
        var result = kind.hashCode()
        result = 31 * result + message.hashCode()
        result = 31 * result + (stackTrace?.hashCode() ?: 0)
        result = 31 * result + (screenshot?.contentHashCode() ?: 0)
        return result
    }
}