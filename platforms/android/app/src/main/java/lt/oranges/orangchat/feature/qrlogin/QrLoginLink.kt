package lt.oranges.orangchat.feature.qrlogin

import java.net.URI
import java.net.URLDecoder

object QrLoginLink {
    private val TOKEN = Regex("^[A-Za-z0-9-]{1,64}$")
    private val PAIR_SECRET = Regex("^[A-Za-z0-9_+\\-/=]{16,128}$")

    fun parse(url: String): PendingQrLogin? {
        val uri = runCatching { URI(url) }.getOrNull() ?: return null
        if (uri.scheme?.lowercase() != "orangchat") return null
        if (uri.host?.lowercase() != "login") return null
        val query = uri.rawQuery ?: return null
        val params = query
            .split('&')
            .mapNotNull { part ->
                val idx = part.indexOf('=')
                if (idx <= 0) null
                else {
                    val key = part.substring(0, idx)
                    val value = runCatching {
                        URLDecoder.decode(part.substring(idx + 1), "UTF-8")
                    }.getOrElse { part.substring(idx + 1) }
                    key to value
                }
            }
            .toMap()
        val token = params["token"]?.takeIf { TOKEN.matches(it) } ?: return null
        val pairSecret = params["p"]?.takeIf { PAIR_SECRET.matches(it) }
        return PendingQrLogin(token = token, pairSecret = pairSecret)
    }

    fun tokenFrom(url: String): String? = parse(url)?.token
}