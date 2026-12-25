package lt.oranges.orangchat.store

import android.graphics.BitmapFactory
import android.graphics.drawable.BitmapDrawable
import androidx.activity.compose.setContent
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Surface
import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasScrollAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.unit.dp
import androidx.test.core.app.ApplicationProvider
import coil.Coil
import coil.ImageLoader
import coil.decode.DataSource
import coil.intercept.Interceptor
import coil.request.ImageResult
import coil.request.SuccessResult
import com.github.takahirom.roborazzi.ExperimentalRoborazziApi
import com.github.takahirom.roborazzi.RoborazziOptions
import com.github.takahirom.roborazzi.RoborazziTaskType
import com.github.takahirom.roborazzi.captureScreenRoboImage
import java.io.File
import java.time.Instant
import java.time.ZoneOffset
import java.util.TimeZone
import lt.oranges.orangchat.data.model.DmCall
import lt.oranges.orangchat.data.model.VoiceState
import lt.oranges.orangchat.feature.chat.BubbleActivity
import lt.oranges.orangchat.feature.chat.ChatPane
import lt.oranges.orangchat.feature.home.AppViewModel
import lt.oranges.orangchat.feature.home.ChannelListPane
import lt.oranges.orangchat.feature.home.ServerRail
import lt.oranges.orangchat.feature.settings.SettingsScreen
import lt.oranges.orangchat.feature.voice.ActiveCall
import lt.oranges.orangchat.feature.voice.CallAudioOutput
import lt.oranges.orangchat.feature.voice.CallPhase
import lt.oranges.orangchat.feature.voice.DmCallScreen
import lt.oranges.orangchat.ui.components.UserFooter
import lt.oranges.orangchat.ui.theme.OrangChatTheme
import lt.oranges.orangchat.ui.theme.OrangTheme
import lt.oranges.orangchat.ui.theme.ThemePreference
import lt.oranges.orangchat.ui.theme.ThemePreset
import org.junit.BeforeClass
import org.junit.Rule
import org.junit.Test
import org.junit.rules.ExternalResource
import org.junit.rules.RuleChain
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [35], qualifiers = "en-rUS-w360dp-h640dp-notround-port-640dpi")
@OptIn(ExperimentalRoborazziApi::class)
class StoreShots {
    companion object {
        // the app opens its token store before any rule runs
        @BeforeClass @JvmStatic fun keys() = FakeKeyStore.install()
    }

    private val compose = createAndroidComposeRule<BubbleActivity>()

    private val setup = object : ExternalResource() {
        override fun before() {
            // keep the clock at 6 in the evening
            val hour = Instant.now().atZone(ZoneOffset.UTC).hour
            val shift = (18 - hour).let { if (it > 14) it - 24 else it }
            TimeZone.setDefault(TimeZone.getTimeZone(ZoneOffset.ofHours(shift)))
            val app = ApplicationProvider.getApplicationContext<android.app.Application>()
            Coil.setImageLoader(
                ImageLoader.Builder(app).components {
                    add(object : Interceptor {
                        override suspend fun intercept(chain: Interceptor.Chain): ImageResult {
                            val name = chain.request.data.toString().substringAfterLast('/')
                            val file = File(System.getProperty("storeShots.photos"), "$name.jpg")
                            val picture = BitmapDrawable(app.resources, BitmapFactory.decodeFile(file.path))
                            return SuccessResult(picture, chain.request, DataSource.MEMORY)
                        }
                    })
                }.build(),
            )
        }
    }

    @get:Rule val rules: RuleChain = RuleChain.outerRule(setup).around(compose)

    private fun show(preset: ThemePreset = ThemePreset.OBSIDIAN, screen: @Composable () -> Unit) {
        compose.runOnUiThread {
            compose.activity.setContent {
                OrangChatTheme(if (preset.isDark) ThemePreference.DARK else ThemePreference.LIGHT, preset) {
                    Surface(Modifier.fillMaxSize(), color = OrangTheme.colors.surface1) {
                        // room the system bars take on a phone
                        Box(Modifier.fillMaxSize().padding(top = 28.dp, bottom = 16.dp)) { screen() }
                    }
                }
            }
        }
        compose.waitForIdle()
    }

    private fun save(name: String) {
        compose.waitForIdle()
        captureScreenRoboImage(
            File(System.getProperty("storeShots.out"), "$name.png").path,
            RoborazziOptions(taskType = RoborazziTaskType.Record),
        )
    }

    @Composable
    private fun Chat(dm: Boolean, skip: Int = 0) = ChatPane(
        title = if (dm) "Wrenna" else "trail-photos",
        topic = null,
        channelId = if (dm) "dm" else "trail-photos",
        messages = (if (dm) Demo.privateChat else Demo.channelChat).drop(skip),
        selfId = Demo.milu.id,
        members = if (dm) Demo.members.filter { it.userId in setOf("milu", "wrenna") } else Demo.members,
        presence = Demo.presence,
        presenceDevices = Demo.devices,
        typingUserIds = emptySet(),
        onBack = {},
        onSend = { _, _, _, _, _, _ -> },
        onEdit = { _, _, _ -> },
        onDelete = {},
        onReport = { _, _, _ -> },
        onReact = { _, _ -> },
        onTyping = {},
        onSearch = {},
        onOpenDetails = {},
        onlineCount = if (dm) 2 else Demo.presence.count { it.value.name != "OFFLINE" },
        hasOlder = false,
        reducedMotion = true,
        onStartCall = if (dm) ({ _ -> }) else null,
        headerUser = if (dm) Demo.wrenna else null,
        encryptionInfo = if (dm) {
            AppViewModel.ConversationEncryptionInfo(Demo.safetyNumber, verified = true, myCode = Demo.contactCode)
        } else {
            null
        },
        onSetStrict = if (dm) ({ _ -> }) else null,
        onVerifyContact = if (dm) ({ _, _, _ -> }) else null,
    )

    // saves a few cuts of the same chat, the one with nothing cut off is picked by hand
    private fun cuts(name: String, dm: Boolean, preset: ThemePreset = ThemePreset.OBSIDIAN) {
        for (skip in 0..5) {
            show(preset) { key(skip) { Chat(dm, skip) } }
            save("$name-$skip")
        }
    }

    @Test fun chat() = cuts("chat", dm = false)

    @Test fun lightChat() = cuts("chat-light", dm = false, ThemePreset.LIGHT)

    @Test fun servers() {
        show {
            Column {
                Row(Modifier.weight(1f)) {
                    ServerRail(
                        servers = Demo.servers,
                        selectedServerId = "trail",
                        homeSelected = false,
                        onHome = {},
                        onSelectServer = {},
                        onAddServer = {},
                        selfId = Demo.milu.id,
                        unreads = Demo.unreads,
                    )
                    ChannelListPane(
                        detail = Demo.detail,
                        currentChannelId = "general",
                        onSelectChannel = {},
                        onAddChannel = {},
                        onSearch = {},
                        onServerSettings = {},
                        unreads = Demo.unreads,
                        voiceParticipants = Demo.voice,
                        memberNames = Demo.members.associate { it.userId to it.user.displayName },
                    )
                }
                UserFooter(Demo.self, onOpen = {})
            }
        }
        save("servers")
    }

    @Test fun privateChat() {
        cuts("private", dm = true)
        compose.onNodeWithContentDescription("Encrypted and verified").performClick()
        save("encryption")
    }

    @Test fun call() {
        val people = Demo.calling.take(4)
        val ids = people.map { it.id }
        show {
            DmCallScreen(
                state = ActiveCall(
                    channelId = "group",
                    label = "Saturday crew",
                    phase = CallPhase.ACTIVE,
                    call = DmCall("group", "wrenna", Demo.wrenna, participants = ids),
                    connecting = false,
                ),
                title = "Saturday crew",
                users = people,
                tracks = emptyList(),
                speakingIds = setOf("wrenna"),
                voiceStates = ids.associateWith { VoiceState("group", it, joined = true, muted = it == ids.last()) },
                selfId = Demo.milu.id,
                room = null,
                onToggleMute = {},
                onToggleDeafen = {},
                onToggleCamera = {},
                onFlipCamera = {},
                audioOutputs = listOf(CallAudioOutput("speaker", "Speaker")),
                selectedAudioOutputId = "speaker",
                onSelectAudioOutput = {},
                onHangUp = {},
                onMinimize = {},
            )
        }
        save("call")
    }

    @Test fun themes() = themes(ThemePreset.FOREST, "themes")

    @Test fun plainThemes() = themes(ThemePreset.OBSIDIAN, "themes-obsidian")

    private fun themes(preset: ThemePreset, name: String) {
        show(preset) {
            SettingsScreen(
                self = Demo.self,
                themePreference = ThemePreference.DARK,
                onThemeChange = {},
                onStatusChange = {},
                onBack = {},
                onLogout = {},
                connected = true,
                themePreset = preset,
            )
        }
        compose.onNode(hasText("Appearance") and hasClickAction()).performScrollTo().performClick()
        for (step in 0..9) {
            save("$name-$step")
            compose.onNode(hasScrollAction()).performSemanticsAction(SemanticsActions.ScrollBy) { it(0f, 160f) }
        }
    }
}
