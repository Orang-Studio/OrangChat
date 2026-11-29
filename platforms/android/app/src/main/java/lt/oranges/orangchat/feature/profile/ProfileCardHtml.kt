package lt.oranges.orangchat.feature.profile

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toArgb
import lt.oranges.orangchat.data.model.NameFont
import lt.oranges.orangchat.data.model.PresenceDevice
import lt.oranges.orangchat.data.model.PresenceStatus
import lt.oranges.orangchat.data.model.ProfileWidgetBlock
import lt.oranges.orangchat.data.model.ProfileWidgetDefinition
import lt.oranges.orangchat.data.model.User
import lt.oranges.orangchat.ui.components.Badge
import lt.oranges.orangchat.ui.theme.OrangColors
import lt.oranges.orangchat.util.BACKEND_ORIGIN
import lt.oranges.orangchat.util.MdBlock
import lt.oranges.orangchat.util.MdNode
import lt.oranges.orangchat.util.PlaceholderSource
import lt.oranges.orangchat.util.absoluteUrl
import lt.oranges.orangchat.util.fallbackWidgetDefinition
import lt.oranges.orangchat.util.formatFullTime
import lt.oranges.orangchat.util.isListeningKind
import lt.oranges.orangchat.util.parseMarkdown
import lt.oranges.orangchat.util.resolveWidgetLayout
import lt.oranges.orangchat.util.sanitizeProfileCss
import lt.oranges.orangchat.util.substituteWidgetText
import lt.oranges.orangchat.util.widgetItemText
import lt.oranges.orangchat.util.widgetListFrom
import java.time.Instant
import java.util.Base64
import java.util.Locale
import java.util.UUID

private val INLINE_BADGE_SVGS: Map<String, String> = mapOf(
    "beta" to """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" fill="none"><defs><linearGradient id="beta-bg" x1="4" y1="2" x2="20" y2="22" gradientUnits="userSpaceOnUse"><stop offset="0%" stop-color="#60a5fa"/><stop offset="48%" stop-color="#2563eb"/><stop offset="100%" stop-color="#1e3a8a"/></linearGradient><linearGradient id="beta-rim" x1="12" y1="2" x2="12" y2="22" gradientUnits="userSpaceOnUse"><stop offset="0%" stop-color="#dbeafe" stop-opacity="0.9"/><stop offset="100%" stop-color="#1e3a8a" stop-opacity="0.7"/></linearGradient></defs><path d="M12 1.8l2.2 1.7 2.8-.2 1.2 2.5 2.5 1.2-.2 2.8L22.2 12l-1.7 2.2.2 2.8-2.5 1.2-1.2 2.5-2.8-.2L12 22.2l-2.2-1.7-2.8.2-1.2-2.5-2.5-1.2.2-2.8L1.8 12l1.7-2.2-.2-2.8 2.5-1.2L7 3.3l2.8.2L12 1.8z" fill="url(#beta-bg)" stroke="#0f172a" stroke-opacity="0.32" stroke-width="0.9" stroke-linejoin="round"/><path d="M12 3.1l1.9 1.45 2.4-.18 1.02 2.16 2.16 1.02-.18 2.4L20.9 12l-1.45 1.9.18 2.4-2.16 1.02-1.02 2.16-2.4-.18L12 20.9l-1.9-1.45-2.4.18-1.02-2.16-2.16-1.02.18-2.4L3.1 12l1.45-1.9-.18-2.4 2.16-1.02 1.02-2.16 2.4.18L12 3.1z" stroke="url(#beta-rim)" stroke-width="0.75" stroke-linejoin="round"/><path d="M8.8 17.5V7.9c0-1.6 1.25-2.65 3.05-2.65 1.65 0 2.8.9 2.8 2.25 0 .95-.55 1.65-1.45 1.95 1.25.25 2.05 1.15 2.05 2.4 0 1.65-1.3 2.75-3.25 2.75-.75 0-1.35-.15-1.8-.42v3.32H8.8zm1.75-8.1h1.15c.82 0 1.35-.4 1.35-1.08 0-.68-.53-1.07-1.35-1.07h-.2c-.6 0-.95.36-.95.98v1.17zm0 3.75c.32.22.75.34 1.28.34 1.02 0 1.65-.52 1.65-1.35 0-.82-.63-1.3-1.65-1.3h-1.28v2.31z" fill="#0f172a" fill-opacity="0.28" transform="translate(0 0.7)"/><path d="M8.8 17.5V7.9c0-1.6 1.25-2.65 3.05-2.65 1.65 0 2.8.9 2.8 2.25 0 .95-.55 1.65-1.45 1.95 1.25.25 2.05 1.15 2.05 2.4 0 1.65-1.3 2.75-3.25 2.75-.75 0-1.35-.15-1.8-.42v3.32H8.8zm1.75-8.1h1.15c.82 0 1.35-.4 1.35-1.08 0-.68-.53-1.07-1.35-1.07h-.2c-.6 0-.95.36-.95.98v1.17zm0 3.75c.32.22.75.34 1.28.34 1.02 0 1.65-.52 1.65-1.35 0-.82-.63-1.3-1.65-1.3h-1.28v2.31z" fill="#ffffff"/></svg>""",
    "bonfire" to """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" fill="none"><defs><linearGradient id="bonfire-bg" x1="4" y1="2" x2="20" y2="22" gradientUnits="userSpaceOnUse"><stop offset="0%" stop-color="#ff8a3d"/><stop offset="48%" stop-color="#ea580c"/><stop offset="100%" stop-color="#991b1b"/></linearGradient><linearGradient id="bonfire-rim" x1="12" y1="2" x2="12" y2="22" gradientUnits="userSpaceOnUse"><stop offset="0%" stop-color="#fed7aa" stop-opacity="0.95"/><stop offset="100%" stop-color="#7f1d1d" stop-opacity="0.72"/></linearGradient><linearGradient id="bonfire-flame" x1="12" y1="5.2" x2="12" y2="16.8" gradientUnits="userSpaceOnUse"><stop offset="0%" stop-color="#fffbeb"/><stop offset="55%" stop-color="#fde047"/><stop offset="100%" stop-color="#fb923c"/></linearGradient></defs><circle cx="12" cy="12" r="10" fill="url(#bonfire-bg)" stroke="#450a0a" stroke-opacity="0.36" stroke-width="0.9"/><circle cx="12" cy="12" r="8.85" stroke="url(#bonfire-rim)" stroke-width="0.85"/><path d="M7.6 18.2l8.8-2.7" stroke="#fde68a" stroke-opacity="0.85" stroke-width="1.5" stroke-linecap="round"/><path d="M16.4 18.2l-8.8-2.7" stroke="#fed7aa" stroke-opacity="0.85" stroke-width="1.5" stroke-linecap="round"/><path d="M12.3 5.1c.15 2.4-1.5 3.65-2.3 4.85-.85 1.25-1.4 2.4-1.2 3.85.22 1.65 1.55 2.85 3.25 2.85 2.05 0 3.55-1.55 3.55-3.6 0-1.65-.85-3.05-1.75-4.15-.15.8-.65 1.35-1.2 1.5.5-1.5.45-3.65-.35-5.3z" fill="url(#bonfire-flame)"/><path d="M12.05 11.2c-.85.85-1.4 1.75-1.25 2.75.12.82.78 1.4 1.55 1.4.85 0 1.45-.68 1.45-1.55 0-.95-.75-1.85-1.75-2.6z" fill="#ffffff"/></svg>""",
    "bot" to """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" fill="none"><defs><linearGradient id="bot-bg" x1="3" y1="2" x2="21" y2="22" gradientUnits="userSpaceOnUse"><stop offset="0%" stop-color="#94a3b8"/><stop offset="50%" stop-color="#64748b"/><stop offset="100%" stop-color="#334155"/></linearGradient><linearGradient id="bot-rim" x1="12" y1="2" x2="12" y2="22" gradientUnits="userSpaceOnUse"><stop offset="0%" stop-color="#f1f5f9" stop-opacity="0.92"/><stop offset="100%" stop-color="#1e293b" stop-opacity="0.72"/></linearGradient></defs><rect x="2.2" y="2.2" width="19.6" height="19.6" rx="5.4" fill="url(#bot-bg)" stroke="#0f172a" stroke-opacity="0.38" stroke-width="0.9"/><rect x="3.3" y="3.3" width="17.4" height="17.4" rx="4.4" stroke="url(#bot-rim)" stroke-width="0.85"/><path d="M12 8.7V6.6" stroke="#ffffff" stroke-width="1.45" stroke-linecap="round"/><circle cx="12" cy="5.8" r="1.15" fill="#38bdf8" stroke="#ffffff" stroke-width="0.55"/><rect x="5.1" y="11.3" width="1.5" height="3.2" rx="0.75" fill="#e2e8f0"/><rect x="17.4" y="11.3" width="1.5" height="3.2" rx="0.75" fill="#e2e8f0"/><rect x="6.9" y="8.8" width="10.2" height="8.2" rx="2.4" fill="#ffffff"/><rect x="8.3" y="10.5" width="7.4" height="3.6" rx="1.2" fill="#0f172a"/><circle cx="10.4" cy="12.3" r="1.05" fill="#38bdf8"/><circle cx="13.6" cy="12.3" r="1.05" fill="#38bdf8"/><rect x="10.2" y="15.2" width="3.6" height="0.9" rx="0.45" fill="#64748b"/></svg>""",
    "bughunter" to """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" fill="none"><defs><linearGradient id="bug-bg" x1="4" y1="2" x2="20" y2="22" gradientUnits="userSpaceOnUse"><stop offset="0%" stop-color="#4ade80"/><stop offset="50%" stop-color="#16a34a"/><stop offset="100%" stop-color="#14532d"/></linearGradient><linearGradient id="bug-rim" x1="12" y1="2" x2="12" y2="22" gradientUnits="userSpaceOnUse"><stop offset="0%" stop-color="#dcfce7" stop-opacity="0.95"/><stop offset="100%" stop-color="#14532d" stop-opacity="0.7"/></linearGradient></defs><path d="M12 1.9L20.3 5.1v6.2c0 5.1-3.45 9.15-8.3 10.9-4.85-1.75-8.3-5.8-8.3-10.9V5.1L12 1.9z" fill="url(#bug-bg)" stroke="#052e16" stroke-opacity="0.38" stroke-width="0.9" stroke-linejoin="round"/><path d="M12 3.2L19.15 5.95v5.35c0 4.4-2.95 7.95-7.15 9.55-4.2-1.6-7.15-5.15-7.15-9.55V5.95L12 3.2z" stroke="url(#bug-rim)" stroke-width="0.85" stroke-linejoin="round"/><g stroke="#ffffff" stroke-width="1.35" stroke-linecap="round" stroke-linejoin="round"><path d="M10.4 7.7L9.3 6.2"/><path d="M13.6 7.7L14.7 6.2"/><path d="M8.7 10.7H6.8"/><path d="M8.5 13.1H6.5"/><path d="M9.1 15.4L7.4 16.5"/><path d="M15.3 10.7h1.9"/><path d="M15.5 13.1h2"/><path d="M14.9 15.4l1.7 1.1"/></g><circle cx="12" cy="8.6" r="1.75" fill="#ffffff"/><rect x="8.85" y="9.8" width="6.3" height="7.3" rx="3.15" fill="#ffffff"/><path d="M12 10.2v6.6" stroke="#16a34a" stroke-width="1.15" stroke-linecap="round"/><path d="M9.3 11.4h5.4" stroke="#16a34a" stroke-width="0.95"/></svg>""",
    "contributor" to """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" fill="none"><defs><linearGradient id="contrib-bg" x1="3" y1="2" x2="21" y2="22" gradientUnits="userSpaceOnUse"><stop offset="0%" stop-color="#fde047"/><stop offset="48%" stop-color="#f59e0b"/><stop offset="100%" stop-color="#b45309"/></linearGradient><linearGradient id="contrib-rim" x1="12" y1="2" x2="12" y2="22" gradientUnits="userSpaceOnUse"><stop offset="0%" stop-color="#fef9c3" stop-opacity="0.95"/><stop offset="100%" stop-color="#92400e" stop-opacity="0.7"/></linearGradient></defs><path d="M8.1 2.2h7.8l5.9 5.9v7.8l-5.9 5.9H8.1l-5.9-5.9V8.1l5.9-5.9z" fill="url(#contrib-bg)" stroke="#451a03" stroke-opacity="0.34" stroke-width="0.9" stroke-linejoin="round"/><path d="M8.6 3.3h6.8l5.3 5.3v6.8l-5.3 5.3H8.6l-5.3-5.3V8.6l5.3-5.3z" stroke="url(#contrib-rim)" stroke-width="0.85" stroke-linejoin="round"/><g stroke="#78350f" stroke-opacity="0.38" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" transform="translate(0 0.7)"><path d="M8.8 9.2v5.6"/><path d="M8.8 9.4c0 2.6 1.7 3.6 4.5 3.6h1"/></g><path d="M8.8 9.2v5.6" stroke="#ffffff" stroke-width="1.85" stroke-linecap="round"/><path d="M8.8 9.4c0 2.6 1.7 3.6 4.5 3.6h.8" stroke="#ffffff" stroke-width="1.85" stroke-linecap="round"/><circle cx="8.8" cy="7.6" r="1.95" fill="#ffffff" stroke="#b45309" stroke-width="0.6"/><circle cx="8.8" cy="16.4" r="1.95" fill="#ffffff" stroke="#b45309" stroke-width="0.6"/><circle cx="15.5" cy="13" r="1.95" fill="#ffffff" stroke="#b45309" stroke-width="0.6"/></svg>""",
    "developer" to """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" fill="none"><defs><linearGradient id="dev-bg" x1="3" y1="2" x2="21" y2="22" gradientUnits="userSpaceOnUse"><stop offset="0%" stop-color="#818cf8"/><stop offset="50%" stop-color="#5865f2"/><stop offset="100%" stop-color="#3730a3"/></linearGradient><linearGradient id="dev-rim" x1="12" y1="2" x2="12" y2="22" gradientUnits="userSpaceOnUse"><stop offset="0%" stop-color="#e0e7ff" stop-opacity="0.92"/><stop offset="100%" stop-color="#312e81" stop-opacity="0.7"/></linearGradient></defs><rect x="2.2" y="2.2" width="19.6" height="19.6" rx="5.4" fill="url(#dev-bg)" stroke="#0f172a" stroke-opacity="0.34" stroke-width="0.9"/><rect x="3.3" y="3.3" width="17.4" height="17.4" rx="4.4" stroke="url(#dev-rim)" stroke-width="0.85"/><g stroke="#1e1b4b" stroke-opacity="0.4" stroke-width="1.95" stroke-linecap="round" stroke-linejoin="round" transform="translate(0 0.7)"><path d="M9.1 8.6L5.9 12l3.2 3.4"/><path d="M14.9 8.6L18.1 12l-3.2 3.4"/><path d="M13.1 7.6L10.9 16.4"/></g><path d="M9.1 8.6L5.9 12l3.2 3.4" stroke="#ffffff" stroke-width="1.95" stroke-linecap="round" stroke-linejoin="round"/><path d="M14.9 8.6L18.1 12l-3.2 3.4" stroke="#ffffff" stroke-width="1.95" stroke-linecap="round" stroke-linejoin="round"/><path d="M13.1 7.6L10.9 16.4" stroke="#67e8f9" stroke-width="1.95" stroke-linecap="round"/></svg>""",
    "founder" to """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" fill="none"><defs><linearGradient id="founder-bg" x1="4" y1="2" x2="20" y2="22" gradientUnits="userSpaceOnUse"><stop offset="0%" stop-color="#38bdf8"/><stop offset="52%" stop-color="#0284c7"/><stop offset="100%" stop-color="#0c4a6e"/></linearGradient><linearGradient id="founder-rim" x1="12" y1="2" x2="12" y2="22" gradientUnits="userSpaceOnUse"><stop offset="0%" stop-color="#fde68a"/><stop offset="55%" stop-color="#f59e0b"/><stop offset="100%" stop-color="#b45309"/></linearGradient><linearGradient id="founder-crown" x1="12" y1="7" x2="12" y2="16.5" gradientUnits="userSpaceOnUse"><stop offset="0%" stop-color="#ffffff"/><stop offset="100%" stop-color="#fef08a"/></linearGradient></defs><path d="M12 1.8L20.6 6.8v10.4L12 22.2 3.4 17.2V6.8L12 1.8z" fill="url(#founder-bg)" stroke="#0f172a" stroke-opacity="0.34" stroke-width="1" stroke-linejoin="round"/><path d="M12 3.15L19.45 7.48v9.04L12 20.85 4.55 16.52V7.48L12 3.15z" stroke="url(#founder-rim)" stroke-width="1.15" stroke-linejoin="round"/><path d="M6.7 15.8L5.9 9.5l3.3 2.3L12 7.6l2.8 4.2 3.3-2.3-.8 6.3H6.7z" fill="#0c4a6e" fill-opacity="0.45" transform="translate(0 0.7)"/><path d="M6.7 15.8L5.9 9.5l3.3 2.3L12 7.6l2.8 4.2 3.3-2.3-.8 6.3H6.7z" fill="url(#founder-crown)" stroke="#ffffff" stroke-width="0.35" stroke-linejoin="round"/><rect x="7" y="16.5" width="10" height="1.35" rx="0.65" fill="#fde68a"/><circle cx="12" cy="13.2" r="1.05" fill="#0284c7"/></svg>""",
)

private val INLINE_BADGE_DATA_URIS: Map<String, String> = INLINE_BADGE_SVGS.mapValues { (_, svg) ->
    "data:image/svg+xml;base64," + Base64.getEncoder().encodeToString(svg.toByteArray(Charsets.UTF_8))
}

private val BADGE_INTERACTION_SCRIPT = """
(() => {
  const closeBadges = () => {
    document.querySelectorAll('.oc-pf-badge[aria-expanded="true"]').forEach((badge) => {
      badge.setAttribute('aria-expanded', 'false');
    });
    document.querySelectorAll('.oc-pf-badge-label').forEach((label) => {
      label.hidden = true;
    });
  };

  document.addEventListener('click', (event) => {
    const badge = event.target.closest('.oc-pf-badge');
    const wasOpen = badge?.getAttribute('aria-expanded') === 'true';
    closeBadges();
    if (!badge || wasOpen) return;

    const row = badge.closest('.oc-pf-badges');
    const label = row?.querySelector('.oc-pf-badge-label');
    if (!row || !label) return;

    label.textContent = badge.dataset.badgeLabel;
    label.hidden = false;
    const badgeBounds = badge.getBoundingClientRect();
    const rowBounds = row.getBoundingClientRect();
    const center = badgeBounds.left - rowBounds.left + badgeBounds.width / 2;
    const halfLabel = label.offsetWidth / 2;
    label.style.left = Math.max(halfLabel, Math.min(row.clientWidth - halfLabel, center)) + 'px';
    badge.setAttribute('aria-expanded', 'true');
  });

  document.addEventListener('keydown', (event) => {
    const badge = event.target.closest('.oc-pf-badge');
    if (badge && (event.key === 'Enter' || event.key === ' ')) {
      event.preventDefault();
      badge.click();
    } else if (event.key === 'Escape') {
      closeBadges();
    }
  });
})();

(() => {
  const pad = (n) => String(n).padStart(2, '0');
  const clock = (ms) => {
    const total = Math.max(0, Math.floor(ms / 1000));
    const s = total % 60;
    const m = Math.floor(total / 60) % 60;
    const h = Math.floor(total / 3600);
    return h > 0 ? h + ':' + pad(m) + ':' + pad(s) : m + ':' + pad(s);
  };
  const elapsed = document.querySelector('.oc-pf-activity-elapsed[data-started-at]');
  const progress = document.querySelector('.oc-pf-activity-progress[data-start]');
  const started = Date.parse((elapsed || progress || {}).dataset?.startedAt || (progress && progress.dataset.start));
  if (Number.isNaN(started)) return;
  const ends = progress ? Date.parse(progress.dataset.end) : NaN;
  const tick = () => {
    const now = Date.now();
    if (progress && !Number.isNaN(ends)) {
      const length = ends - started;
      const done = Math.min(Math.max(now - started, 0), length);
      progress.querySelector('.oc-pf-activity-current').textContent = clock(done);
      progress.querySelector('.oc-pf-activity-length').textContent = clock(length);
      progress.querySelector('.oc-pf-activity-fill').style.width = (done / length * 100) + '%';
    } else if (elapsed) {
      elapsed.textContent = 'for ' + clock(now - started);
    }
  };
  tick();
  setInterval(tick, 1000);
})();
"""

data class ProfileCardHtml(val html: String, val requestAllowlist: Set<String>)

fun buildProfileCardHtml(
    user: User,
    colors: OrangColors,
    aboutMeLabel: String,
    memberSinceLabel: String,
    presence: PresenceStatus? = null,
    definitions: Map<String, ProfileWidgetDefinition> = emptyMap(),
    nameFont: NameFont? = null,
    nameFontFaces: NameFontFaces? = null,
): ProfileCardHtml {
    val badgeScriptNonce = UUID.randomUUID().toString()
    val avatar = absoluteUrl(user.avatarUrl)
    val banner = absoluteUrl(user.bannerUrl)
    val accent = user.accentColor?.let { String.format(Locale.US, "#%06X", it and 0xFFFFFF) }
        ?: colors.surface4.css()
    val themeCss = sanitizeProfileCss(user.profileCss)
    val status = presence ?: user.status
    val displayName = user.displayName
    val username = user.username
    val devices = if (status == PresenceStatus.OFFLINE || user.devices.isEmpty()) "" else {
        val icons = user.devices.joinToString("") { device ->
            val label = when (device) {
                PresenceDevice.MOBILE -> "Mobile"
                PresenceDevice.DESKTOP -> "Desktop app"
                PresenceDevice.BROWSER -> "Browser"
            }
            """<span class="oc-pf-device" data-device="${device.name.lowercase()}" title="$label">${deviceIconSvg(device)}</span>"""
        }
        """<span class="oc-pf-devices">$icons</span>"""
    }
    val activity = user.activities.firstOrNull { isListeningKind(it.kind) } ?: user.activities.firstOrNull()
    val activityArtwork = activity?.imageUrl?.takeIf { it.isNotBlank() }?.let(::absoluteUrl)
    val activityCard = activity?.let {
        val listening = isListeningKind(it.kind)
        val label = ((if (listening) "Listening to " else "Playing ") + (it.source ?: "")).trim()
        val icon = if (listening) "&#127925;" else "&#127918;"
        val artwork = if (activityArtwork != null) {
            """<img class="oc-pf-activity-artwork" src="${activityArtwork.escapeAttr()}" alt="">"""
        } else {
            """<span class="oc-pf-activity-artwork oc-pf-activity-artwork-fallback">$icon</span>"""
        }
        val detail = it.details?.takeIf { text -> text.isNotBlank() }
            ?.let { text -> """<span class="oc-pf-activity-details">${text.escapeHtml()}</span>""" } ?: ""
        val album = it.album?.takeIf { text -> text.isNotBlank() }
            ?.let { text -> """<span class="oc-pf-activity-album">${text.escapeHtml()}</span>""" } ?: ""
        val start = it.startedAt?.takeIf { value -> value.isNotBlank() }
        val end = it.endsAt?.takeIf { value -> value.isNotBlank() }
        val timing = when {
            start != null && end != null ->
                """<span class="oc-pf-activity-progress" data-start="${start.escapeAttr()}" data-end="${end.escapeAttr()}"><span class="oc-pf-activity-current"></span><span class="oc-pf-activity-bar"><span class="oc-pf-activity-fill"></span></span><span class="oc-pf-activity-length"></span></span>"""
            start != null -> """<span class="oc-pf-activity-elapsed" data-started-at="${start.escapeAttr()}"></span>"""
            else -> ""
        }
        """<div class="oc-pf-activity" data-kind="${it.kind.escapeAttr()}"><span class="oc-pf-activity-label">${label.escapeHtml()}</span><div class="oc-pf-activity-row">$artwork<span class="oc-pf-activity-text oc-pf-activity-meta"><span class="oc-pf-activity-name">${it.name.escapeHtml()}</span>$detail$album$timing</span></div></div>"""
    } ?: ""

    val bannerInner = banner?.let { """<img class="oc-pf-banner-img" src="${it.escapeAttr()}" alt="">""" } ?: ""
    val avatarInner = if (avatar != null) {
        """<img class="oc-pf-avatar-img" src="${avatar.escapeAttr()}" alt="">"""
    } else {
        """<span class="oc-pf-avatar-fallback">${displayName.take(1).uppercase().escapeHtml()}</span>"""
    }
    val statusBadge = """<span class="oc-pf-status" data-status="${status.name.lowercase()}" title="${statusHtmlLabel(status)}">${statusIconSvg(status, statusDotColor(status, colors))}</span>"""
    val pronouns = user.pronouns?.takeIf { it.isNotBlank() }
        ?.let { """<span class="oc-pf-pronouns">${it.escapeHtml()}</span>""" } ?: ""
    val resolvedBadges = Badge.resolve(user.badges)
    val badges = resolvedBadges.takeIf { it.isNotEmpty() }?.let { list ->
        val imgs = list.mapNotNull { badge ->
            val src = INLINE_BADGE_DATA_URIS[badge.slug] ?: return@mapNotNull null
            val alt = "${badge.label}: ${badge.description}".escapeAttr()
            """<img class="oc-pf-badge oc-pf-badge-${badge.slug.replace('_', '-')}" data-badge="${badge.slug.escapeAttr()}" data-badge-label="${badge.label.escapeAttr()}" src="$src" alt="$alt" title="$alt" role="button" tabindex="0" aria-expanded="false">"""
        }.joinToString("")
        if (imgs.isEmpty()) "" else """<div class="oc-pf-badges">$imgs<span class="oc-pf-badge-label" role="tooltip" hidden></span></div>"""
    } ?: ""
    val bio = user.bio?.takeIf { it.isNotBlank() }
        ?.let { """<div class="oc-pf-bio">${renderBioMarkdown(it)}</div>""" } ?: ""
    val member = user.createdAt.takeIf { it.isNotBlank() }
        ?.let { """<p class="oc-pf-member-text">${formatFullTime(it).escapeHtml()}</p>""" } ?: ""

    val renderer = WidgetHtmlRenderer(
        user = user,
        headingFallbacks = mapOf("bio" to aboutMeLabel, "member-since" to memberSinceLabel),
        natives = mapOf(
            "bio" to bio,
            "pronouns" to pronouns,
            "badges" to badges,
            "activity" to activityCard,
            "member-since" to member,
        ),
    )
    val widgets = renderer.render(definitions)

    val imageAllowlist =
        setOfNotNull(avatar, banner, activityArtwork) + renderer.imageUrls
    val imgSrc = (listOf(BACKEND_ORIGIN) + imageAllowlist.mapNotNull(::originOf))
        .distinct()
        .joinToString(" ")
    val faces = if (nameFont == null) null else nameFontFaces
    val fontFaceCss = faces?.let { """<style>${it.css}</style>""" } ?: ""
    val fontAllowlist = faces?.urls.orEmpty()
    val fontSrc = fontAllowlist.mapNotNull(::originOf).distinct().joinToString(" ").ifBlank { "'none'" }

    val html = """
<!DOCTYPE html>
<html>
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src $imgSrc data:; font-src $fontSrc; style-src 'unsafe-inline'; script-src 'nonce-$badgeScriptNonce'; form-action 'none'; base-uri 'none'">
$fontFaceCss
<style>${baseCss(colors, accent, status)}</style>
<style>$themeCss</style>
</head>
<body>
<div class="oc-profile-card" data-status="${(status ?: PresenceStatus.OFFLINE).name.lowercase()}" data-has-banner="${banner != null}" data-has-avatar="${avatar != null}">
  <div class="oc-pf-banner">$bannerInner</div>
  <div class="oc-pf-inner">
    <div class="oc-pf-avatar"><span class="oc-pf-avatar-frame">$avatarInner$statusBadge</span></div>
    <div class="oc-pf-body">
      <div class="oc-pf-head"><h2 class="oc-pf-name"${nameStyleAttr(user, nameFont)}>${displayName.ifBlank { "-" }.escapeHtml()}</h2></div>
      <div class="oc-pf-identity"><p class="oc-pf-username">@${username.ifBlank { "username" }.escapeHtml()}</p>$devices</div>
      $widgets
    </div>
  </div>
</div>
<script nonce="$badgeScriptNonce">$BADGE_INTERACTION_SCRIPT</script>
</body>
</html>
""".trimIndent()

    return ProfileCardHtml(html, imageAllowlist + fontAllowlist)
}

private fun nameStyleAttr(user: User, font: NameFont?): String {
    val color = user.nameColor
    val end = user.nameColorEnd
    if (color == null && font == null) return ""
    val declarations = mutableListOf<String>()
    if (color != null) {
        val startHex = String.format(Locale.US, "#%06X", color and 0xFFFFFF)
        if (end != null) {
            val endHex = String.format(Locale.US, "#%06X", end and 0xFFFFFF)
            declarations += listOf(
                "background-image:linear-gradient(90deg, $startHex, $endHex)",
                "-webkit-background-clip:text",
                "background-clip:text",
                "color:transparent",
                "-webkit-text-fill-color:transparent",
                "width:fit-content",
                "max-width:100%",
            )
        } else {
            declarations += "color:$startHex"
        }
    }
    if (font != null && font.cssFamily.isNotBlank()) {
        declarations += """font-family:"${font.cssFamily}", -apple-system, Roboto, "Helvetica Neue", sans-serif"""
        if (!font.bold) declarations += "font-weight:normal"
    }
    return """ style="${declarations.joinToString(";").escapeAttr()}""""
}

private class WidgetHtmlRenderer(
    private val user: User,
    private val headingFallbacks: Map<String, String>,
    private val natives: Map<String, String>,
) {
    val imageUrls = mutableSetOf<String>()

    fun render(definitions: Map<String, ProfileWidgetDefinition>): String {
        val parts = resolveWidgetLayout(user.profileWidgets).mapNotNull { widget ->
            if (widget.hidden) return@mapNotNull null
            val definition = definitions[widget.type]
                ?: fallbackWidgetDefinition(widget.type)
                ?: return@mapNotNull null
            val render = definition.render ?: return@mapNotNull null
            val source = PlaceholderSource(
                username = user.username,
                displayName = user.displayName,
                pronouns = user.pronouns,
                createdAt = user.createdAt.takeIf { it.isNotBlank() },
                fields = user.profileFields,
                config = widget.config,
            )
            val body = block(render, source, widget.type).takeIf { it.isNotBlank() }
                ?: return@mapNotNull null
            """<div class="oc-pf-widget" data-widget="${widget.type.escapeAttr()}">$body</div>"""
        }
        return if (parts.isEmpty()) "" else """<div class="oc-pf-widgets">${parts.joinToString("")}</div>"""
    }

    private fun block(node: ProfileWidgetBlock, source: PlaceholderSource, type: String): String =
        when (node.block) {
            "native" -> natives[node.component].orEmpty()

            "section" -> {
                val body = node.body?.let { block(it, source, type) }.orEmpty()
                if (body.isBlank()) "" else {
                    val title = heading(node.heading, source, type)
                    val head = title?.let { """<h3 class="oc-pf-heading">${it.escapeHtml()}</h3>""" }.orEmpty()
                    """<div class="oc-pf-section">$head$body</div>"""
                }
            }

            "text" -> {
                val value = node.value?.let { substituteWidgetText(it, source) }.orEmpty()
                if (value.isBlank()) "" else {
                    val inner =
                        if (node.markdown) renderBioMarkdown(value)
                        else """<p class="oc-pf-bio-text">${value.escapeHtml()}</p>"""
                    """<div class="oc-pf-text">$inner</div>"""
                }
            }

            "rows" -> {
                val items = node.from?.let { widgetListFrom(source, it) }.orEmpty()
                if (items.isEmpty()) "" else {
                    val rows = items.joinToString("") { item ->
                        val label = substituteWidgetText(widgetItemText(item, "label"), source)
                        val value = substituteWidgetText(widgetItemText(item, "value"), source)
                        """<div class="oc-pf-row"><span class="oc-pf-row-label">${label.escapeHtml()}</span><span class="oc-pf-row-value">${value.escapeHtml()}</span></div>"""
                    }
                    """<div class="oc-pf-rows">$rows</div>"""
                }
            }

            "links" -> {
                val items = node.from?.let { widgetListFrom(source, it) }.orEmpty()
                    .map { item ->
                        substituteWidgetText(widgetItemText(item, "url"), source) to
                            substituteWidgetText(widgetItemText(item, "label"), source)
                    }
                    .filter { (url, _) -> isExternalUrl(url) }
                if (items.isEmpty()) "" else {
                    val links = items.joinToString("") { (url, label) ->
                        val text = label.ifBlank { url }
                        """<li class="oc-pf-link-item"><a class="oc-pf-link" href="${url.escapeAttr()}" target="_blank" rel="noopener noreferrer nofollow">${text.escapeHtml()}</a></li>"""
                    }
                    """<ul class="oc-pf-links">$links</ul>"""
                }
            }

            "image" -> {
                val src = node.src?.let { substituteWidgetText(it, source) }.orEmpty()
                if (!isExternalUrl(src)) "" else {
                    imageUrls += src
                    val alt = node.alt?.let { substituteWidgetText(it, source) }.orEmpty()
                    """<img class="oc-pf-image" src="${src.escapeAttr()}" alt="${alt.escapeAttr()}">"""
                }
            }

            "spacer" -> {
                val size = node.size?.let { substituteWidgetText(it, source) } ?: "md"
                val height = SPACER_HEIGHTS[size] ?: SPACER_HEIGHTS.getValue("md")
                """<div class="oc-pf-spacer" style="height:$height"></div>"""
            }

            "divider" -> """<hr class="oc-pf-divider">"""

            else -> ""
        }

    private fun heading(raw: String?, source: PlaceholderSource, type: String): String? {
        if (raw != null) {
            val filled = substituteWidgetText(raw, source)
            if (!filled.contains('{')) return filled.takeIf { it.isNotBlank() }
        }
        return headingFallbacks[type]
    }

    private fun isExternalUrl(url: String): Boolean =
        (url.startsWith("https://") || url.startsWith("http://")) && !url.contains('{')
}

private val SPACER_HEIGHTS = mapOf("none" to "0", "sm" to "8px", "md" to "16px", "lg" to "32px")

internal fun originOf(url: String): String? = try {
    val uri = java.net.URI(url)
    val scheme = uri.scheme ?: return null
    val host = uri.host ?: return null
    if (uri.port > 0) "$scheme://$host:${uri.port}" else "$scheme://$host"
} catch (_: java.net.URISyntaxException) {
    null
}

private fun baseCss(c: OrangColors, accent: String, status: PresenceStatus?): String = """
* { margin: 0; padding: 0; box-sizing: border-box; }
html, body { background: transparent; }
body {
  font-family: -apple-system, Roboto, "Helvetica Neue", sans-serif;
  color: ${c.ink.css()};
  -webkit-text-size-adjust: 100%;
}
.oc-profile-card {
  --oc-pf-accent: $accent;
  position: relative;
  isolation: isolate;
  overflow: hidden;
  contain: layout paint style;
  border: 1px solid ${c.border.css()};
  border-radius: 7px;
  background: ${c.surface2.css()};
}
.oc-pf-banner { height: 112px; width: 100%; background: var(--oc-pf-accent); }
.oc-pf-banner-img { height: 100%; width: 100%; object-fit: cover; display: block; }
.oc-pf-inner { padding: 0 16px 16px; }
.oc-pf-avatar { margin-top: -50px; margin-bottom: 11px; }
.oc-pf-avatar-frame {
  position: relative;
  display: inline-block;
  padding: 8px;
  border-radius: 50%;
  background: ${c.surface2.css()};
  line-height: 0;
}
.oc-pf-avatar-img { width: 78px; height: 78px; border-radius: 50%; object-fit: cover; display: block; }
.oc-pf-avatar-fallback {
  width: 78px; height: 78px; border-radius: 50%;
  display: flex; align-items: center; justify-content: center;
  background: ${c.primarySoft.css()};
  color: ${c.primary.css()};
  font-size: 34px; font-weight: 600; line-height: 1;
}
.oc-pf-status {
  position: absolute; right: 6px; bottom: 6px;
  width: 28px; height: 28px; border-radius: 50%;
  background: ${c.surface2.css()};
  display: flex; align-items: center; justify-content: center;
  line-height: 0;
}
.oc-pf-status-icon { width: 21px; height: 21px; display: block; }
.oc-pf-identity { display: flex; align-items: center; gap: 5px; min-width: 0; }
.oc-pf-devices { display: inline-flex; align-items: center; gap: 4px; flex-shrink: 0; }
.oc-pf-device { color: ${statusDotColor(status ?: PresenceStatus.OFFLINE, c).css()}; display: inline-flex; line-height: 0; }
.oc-pf-device-icon { width: 14px; height: 14px; display: block; }
.oc-pf-activity {
  margin-top: 8px;
  display: flex; flex-direction: column; gap: 8px;
  padding: 10px 12px;
  border-radius: 8px;
  background: ${c.surface3.css()};
}
.oc-pf-activity-row { display: flex; align-items: center; gap: 10px; min-width: 0; }
.oc-pf-activity-artwork {
  width: 64px; height: 64px; flex-shrink: 0;
  border-radius: 4px; object-fit: cover; display: block;
}
.oc-pf-activity-artwork-fallback {
  display: flex; align-items: center; justify-content: center;
  background: ${c.surface2.css()};
  font-size: 24px; line-height: 1;
}
.oc-pf-activity-text { display: flex; flex-direction: column; gap: 1px; min-width: 0; flex: 1; }
.oc-pf-activity-label { font-size: 12px; font-weight: 500; color: ${c.inkMuted.css()}; }
.oc-pf-activity-name {
  font-size: 14px; font-weight: 700; color: ${c.ink.css()};
  overflow: hidden; text-overflow: ellipsis; white-space: nowrap;
}
.oc-pf-activity-details {
  font-size: 12px; color: ${c.inkMuted.css()};
  overflow: hidden; text-overflow: ellipsis; white-space: nowrap;
}
.oc-pf-activity-elapsed { font-size: 12px; color: ${c.inkMuted.css()}; white-space: nowrap; }
.oc-pf-activity-album {
  font-size: 12px; color: ${c.inkMuted.css()};
  overflow: hidden; text-overflow: ellipsis; white-space: nowrap;
}
.oc-pf-activity-progress {
  display: flex; align-items: center; gap: 8px; margin-top: 4px;
  font-size: 11px; color: ${c.inkMuted.css()}; font-variant-numeric: tabular-nums;
}
.oc-pf-activity-bar { flex: 1; height: 4px; border-radius: 2px; background: ${c.surface1.css()}; overflow: hidden; }
.oc-pf-activity-fill { display: block; height: 100%; width: 0; background: ${c.inkSecondary.css()}; }
.oc-pf-badges { position: relative; display: inline-flex; flex-wrap: wrap; align-items: center; gap: 5px; margin-top: 8px; padding: 5px 8px; border-radius: 8px; border: 1px solid ${c.borderStrong.css()}; background: ${c.surface2.css()}; }
.oc-pf-badge { width: 20px; height: 20px; display: block; object-fit: contain; cursor: pointer; }
.oc-pf-badge:focus-visible { outline: 2px solid ${c.primary.css()}; outline-offset: 2px; border-radius: 4px; }
.oc-pf-badge-label {
  position: absolute; bottom: calc(100% + 6px); transform: translateX(-50%); z-index: 2;
  padding: 6px 10px; border: 1px solid ${c.border.css()}; border-radius: 8px;
  background: ${c.surface4.css()}; color: ${c.ink.css()};
  font-size: 12px; font-weight: 500; line-height: 1; white-space: nowrap;
  box-shadow: 0 4px 12px rgba(0, 0, 0, 0.3); pointer-events: none;
}
.oc-pf-badge-label[hidden] { display: none; }
.oc-pf-body { border-radius: 7px; background: ${c.surface1.css()}; padding: 12px; }
.oc-pf-head { display: flex; align-items: baseline; gap: 8px; }
.oc-pf-name {
  font-size: 16px; font-weight: 700; line-height: 1.4;
  overflow: hidden; text-overflow: ellipsis; white-space: nowrap;
}
.oc-pf-pronouns { font-size: 12px; color: ${c.inkMuted.css()}; white-space: nowrap; }
.oc-pf-username {
  font-size: 14px; color: ${c.inkSecondary.css()};
  overflow: hidden; text-overflow: ellipsis; white-space: nowrap;
}
.oc-pf-widgets { display: flex; flex-direction: column; gap: 10px; margin-top: 8px; }
.oc-pf-widget { min-width: 0; }
.oc-pf-text { font-size: 14px; }
.oc-pf-rows { display: grid; grid-template-columns: auto 1fr; gap: 2px 12px; font-size: 14px; }
.oc-pf-row { display: contents; }
.oc-pf-row-label { color: ${c.inkMuted.css()}; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.oc-pf-row-value { min-width: 0; overflow-wrap: break-word; }
.oc-pf-links { list-style: none; display: flex; flex-direction: column; gap: 2px; font-size: 14px; }
.oc-pf-link { color: ${c.primary.css()}; }
.oc-pf-image { width: 100%; max-height: 192px; border-radius: 6px; object-fit: cover; display: block; }
.oc-pf-divider { border: 0; border-top: 1px solid ${c.border.css()}; }
.oc-pf-heading {
  margin-bottom: 4px;
  font-size: 11px; font-weight: 600;
  text-transform: uppercase; letter-spacing: 0.4px;
  color: ${c.inkMuted.css()};
}
.oc-pf-bio-text { font-size: 14px; white-space: pre-wrap; overflow-wrap: break-word; }
.oc-pf-bio-text + .oc-pf-bio-text, .oc-pf-bio-quote + .oc-pf-bio-text { margin-top: 6px; }
.oc-pf-bio-text a, .oc-pf-mention { color: ${c.primary.css()}; }
.oc-pf-bio-quote {
  margin-top: 6px; padding-left: 8px;
  border-left: 2px solid ${c.border.css()};
  font-size: 14px; color: ${c.inkSecondary.css()};
}
.oc-pf-bio-code {
  margin-top: 6px; padding: 8px; border-radius: 6px;
  background: ${c.surface3.css()};
  font-size: 12px; overflow-x: auto; white-space: pre;
}
.oc-pf-mention { padding: 0 2px; border-radius: 3px; background: ${c.primarySoft.css()}; font-weight: 500; }
.oc-pf-emoji { width: 20px; height: 20px; vertical-align: text-bottom; object-fit: contain; }
.oc-pf-member-text { font-size: 14px; }
""".trimIndent()

private fun statusDotColor(status: PresenceStatus, c: OrangColors): Color = when (status) {
    PresenceStatus.ONLINE -> c.success
    PresenceStatus.IDLE -> c.warning
    PresenceStatus.DND -> c.danger
    PresenceStatus.OFFLINE -> c.inkMuted
}

private fun statusHtmlLabel(status: PresenceStatus): String = when (status) {
    PresenceStatus.ONLINE -> "Online"
    PresenceStatus.IDLE -> "Idle"
    PresenceStatus.DND -> "Do not disturb"
    PresenceStatus.OFFLINE -> "Offline"
}

private fun deviceIconSvg(device: PresenceDevice): String {
    val body = when (device) {
        PresenceDevice.MOBILE ->
            """<rect x="4.25" y="1.25" width="7.5" height="13.5" rx="1.5"/><path d="M7 12.25h2"/>"""
        PresenceDevice.DESKTOP ->
            """<rect x="1.25" y="2.25" width="13.5" height="9" rx="1.25"/><path d="M5.25 14h5.5M8 11.25V14"/>"""
        PresenceDevice.BROWSER ->
            """<circle cx="8" cy="8" r="6.5"/><path d="M1.75 8h12.5M8 1.5c2 1.8 3 4 3 6.5s-1 4.7-3 6.5c-2-1.8-3-4-3-6.5s1-4.7 3-6.5z"/>"""
    }
    return """<svg class="oc-pf-device-icon" viewBox="0 0 16 16" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">$body</svg>"""
}

private fun statusIconSvg(status: PresenceStatus, color: Color): String {
    val cut = when (status) {
        PresenceStatus.ONLINE -> ""
        PresenceStatus.IDLE -> """<circle cx="4.6" cy="4.6" r="4.4" fill="black"/>"""
        PresenceStatus.DND -> """<rect x="1.4" y="4.9" width="9.2" height="2.2" rx="1.1" fill="black"/>"""
        PresenceStatus.OFFLINE -> """<circle cx="6" cy="6" r="2.8" fill="black"/>"""
    }
    return """<svg class="oc-pf-status-icon" viewBox="0 0 12 12" aria-hidden="true"><mask id="ocStatusMask"><circle cx="6" cy="6" r="6" fill="white"/>$cut</mask><rect width="12" height="12" fill="${color.css()}" mask="url(#ocStatusMask)"/></svg>"""
}

private fun formatElapsed(startedAt: String, now: Long): String = runCatching {
    val total = ((now - Instant.parse(startedAt).toEpochMilli()) / 1_000).coerceAtLeast(0)
    val seconds = total % 60
    val minutes = (total / 60) % 60
    val hours = total / 3_600
    if (hours > 0) "%d:%02d:%02d".format(hours, minutes, seconds)
    else "%d:%02d".format(minutes, seconds)
}.getOrDefault("0:00")

private fun Color.css(): String {
    val argb = toArgb()
    val r = (argb shr 16) and 0xFF
    val g = (argb shr 8) and 0xFF
    val b = argb and 0xFF
    return if (alpha >= 1f) String.format(Locale.US, "#%02X%02X%02X", r, g, b)
    else "rgba($r, $g, $b, ${String.format(Locale.US, "%.3f", alpha)})"
}

private fun renderBioMarkdown(source: String): String = parseMarkdown(source).joinToString("") { block ->
    when (block) {
        is MdBlock.Paragraph -> """<p class="oc-pf-bio-text">${renderBioInline(block.children)}</p>"""
        is MdBlock.Quote -> """<blockquote class="oc-pf-bio-quote">${renderBioInline(block.children)}</blockquote>"""
        is MdBlock.CodeBlock -> """<pre class="oc-pf-bio-code"><code>${block.body.escapeHtml()}</code></pre>"""
    }
}

private fun renderBioInline(nodes: List<MdNode>): String = nodes.joinToString("") { node ->
    when (node) {
        is MdNode.Text -> node.text.escapeHtml()
        is MdNode.Bold -> "<strong>${renderBioInline(node.children)}</strong>"
        is MdNode.Italic -> "<em>${renderBioInline(node.children)}</em>"
        is MdNode.Underline -> "<u>${renderBioInline(node.children)}</u>"
        is MdNode.Strike -> "<s>${renderBioInline(node.children)}</s>"
        is MdNode.Code -> "<code>${node.text.escapeHtml()}</code>"
        is MdNode.Link -> """<a href="${node.url.escapeAttr()}" target="_blank" rel="noopener noreferrer nofollow">${renderBioInline(node.label)}</a>"""
        is MdNode.Mention -> """<span class="oc-pf-mention">@${node.name.escapeHtml()}</span>"""
        is MdNode.Everyone -> """<span class="oc-pf-mention">@${node.keyword.escapeHtml()}</span>"""
        is MdNode.CustomEmoji -> """<img class="oc-pf-emoji" src="${node.url.escapeAttr()}" alt=":${node.name.escapeAttr()}:">"""
    }
}

private fun String.escapeHtml(): String = buildString(length) {
    for (ch in this@escapeHtml) when (ch) {
        '&' -> append("&amp;")
        '<' -> append("&lt;")
        '>' -> append("&gt;")
        '"' -> append("&quot;")
        '\'' -> append("&#39;")
        else -> append(ch)
    }
}

private fun String.escapeAttr(): String = escapeHtml()