package lt.oranges.orangchat.store

import java.security.MessageDigest
import java.time.LocalDate
import java.time.ZoneId
import lt.oranges.orangchat.crypto.E2ee
import lt.oranges.orangchat.crypto.E2eeQr
import lt.oranges.orangchat.data.model.*

/** made up people and places for the store pictures */
object Demo {
    private fun user(id: String, photo: String, color: Int? = null, device: PresenceDevice = PresenceDevice.MOBILE) = User(
        id = id,
        username = id,
        displayName = id.replaceFirstChar(Char::uppercase),
        avatarUrl = "/demo/$photo",
        status = PresenceStatus.ONLINE,
        devices = listOf(device),
        nameColor = color,
    )

    val milu = user("milu", "collie")
    val wrenna = user("wrenna", "corgi", 0xFF9E5E)
    val orlo = user("orlo", "cat", 0x7CC4FF, PresenceDevice.DESKTOP)
    val kesto = user("kesto", "fox", 0xF2C14E)
    val pimmo = user("pimmo", "yorkie", 0x8FD694, PresenceDevice.BROWSER)
    val zavi = user("zavi", "leaves", 0xF28BA8)
    val tamsu = user("tamsu", "goat")
    private val everyone = listOf(milu, wrenna, orlo, kesto, pimmo, zavi, tamsu)

    val self = SelfUser(
        id = milu.id,
        username = milu.username,
        displayName = milu.displayName,
        avatarUrl = milu.avatarUrl,
        status = PresenceStatus.ONLINE,
        devices = milu.devices,
        twoFactorEnabled = true,
    )

    val presence = everyone.associate { it.id to PresenceStatus.ONLINE } +
        mapOf("kesto" to PresenceStatus.IDLE, "tamsu" to PresenceStatus.OFFLINE)
    val devices = everyone.associate { it.id to it.devices.toSet() }
    val members = everyone.map { ServerMember(it.id, "trail", it.id, user = it) }

    val servers = listOf(
        Server("trail", "Weekend Trails", "/demo/lake", ownerId = "milu"),
        Server("camp", "Camp Kitchen", "/demo/tent", ownerId = "zavi"),
        Server("dogs", "Good Dogs", "/demo/yorkie", ownerId = "pimmo"),
        Server("photo", "Slow Photos", "/demo/sunrise", ownerId = "orlo"),
        Server("board", "Board Game Night", ownerId = "kesto"),
    )

    private var place = 0
    private fun channel(id: String, parent: String? = null, type: ChannelType = ChannelType.TEXT) =
        Channel(id, "trail", id, type, position = place++, parentCategoryId = parent)

    val detail = ServerDetail(
        server = servers[0],
        members = members,
        channels = listOf(
            channel("welcome"),
            channel("next-hike"),
            channel("Chat", type = ChannelType.CATEGORY),
            channel("general", "Chat"),
            channel("trail-photos", "Chat"),
            channel("gear-talk", "Chat"),
            channel("snack-recipes", "Chat"),
            channel("Voice", type = ChannelType.CATEGORY),
            channel("Campfire", "Voice", ChannelType.VOICE),
            channel("Route planning", "Voice", ChannelType.VOICE),
        ),
    )

    val unreads = listOf(
        UnreadState("next-hike", "trail", unread = true, unreadCount = 2, mentionCount = 2),
        UnreadState("trail-photos", "trail", unread = true, unreadCount = 5),
        UnreadState("stove", "camp", unread = true, unreadCount = 3),
        UnreadState("walks", "dogs", unread = true, unreadCount = 1, mentionCount = 1),
    ).associateBy { it.channelId }

    val voice = mapOf(
        "Campfire" to listOf(wrenna, zavi, orlo).associate {
            it.id to VoiceState("Campfire", it.id, joined = true, muted = it == orlo)
        },
    )

    private fun at(time: String): String =
        LocalDate.now().atTime(time.substringBefore(':').toInt(), time.substringAfter(':').toInt())
            .atZone(ZoneId.systemDefault()).toInstant().toString()

    private var next = 0
    private fun say(
        who: User,
        time: String,
        text: String,
        photo: Attachment? = null,
        replyTo: String? = null,
        vararg reactions: Reaction,
    ) = Message(
        id = "m${next++}",
        channelId = "c",
        author = who,
        content = text,
        createdAt = at(time),
        replyToId = replyTo,
        attachments = listOfNotNull(photo),
        reactions = reactions.toList(),
    )

    private fun photo(name: String, w: Int, h: Int) =
        Attachment(name, "/demo/$name", "$name.jpg", "image/jpeg", 2_400_000, w, h)

    val channelChat = buildList {
        add(say(orlo, "16:52", "Anyone up early on Saturday?"))
        val lake = say(
            wrenna, "17:04", "Big Lake at 6 this morning", photo("sunrise", 1024, 681), null,
            Reaction("\uD83D\uDE0D", 4, me = true), Reaction("\uD83D\uDD25", 2),
        )
        add(lake)
        add(say(kesto, "17:09", "That fog! How long is the walk?"))
        add(say(wrenna, "17:11", "About 40 minutes, flat most of the way", replyTo = last().id))
        add(say(zavi, "17:16", "I'll bring cinnamon buns", null, null, Reaction("\uD83D\uDE4C", 3, me = true)))
    }

    val privateChat = buildList {
        add(say(wrenna, "17:20", "Did you get the cabin?"))
        add(say(milu, "17:21", "Yes! Two nights, Friday to Sunday"))
        add(say(wrenna, "17:22", "Perfect. This is the path up to it", photo("trail", 1023, 683)))
        add(say(milu, "17:24", "Looks easy enough. Door code is 4471, please don't lose it this time", null, null, Reaction("\uD83D\uDE02", 1)))
        add(say(wrenna, "17:25", "It was ONE time"))
        add(say(wrenna, "17:25", "Packing the stove and two mugs"))
        add(say(milu, "17:27", "I'll bring the coffee"))
    }

    val calling = listOf(milu, wrenna, orlo, zavi, kesto, pimmo)

    private fun fakeKey(name: String) = MessageDigest.getInstance("SHA-256").digest(name.toByteArray())
    val safetyNumber = E2ee.safetyNumber(fakeKey("demo one"), fakeKey("demo two"))
    val contactCode = E2eeQr.encodeContactVerify(
        E2eeQr.ContactVerify("demo", fakeKey("demo sign"), fakeKey("demo dh"), fakeKey("demo one")),
    )
}
