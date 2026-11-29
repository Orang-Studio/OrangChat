package lt.oranges.orangchat.data.repository

import javax.inject.Inject
import javax.inject.Singleton
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonElement
import lt.oranges.orangchat.crypto.E2ee
import lt.oranges.orangchat.crypto.E2eeKeystore
import lt.oranges.orangchat.data.model.E2eeDevice
import lt.oranges.orangchat.data.model.StorageKeyEnvelope
import lt.oranges.orangchat.data.model.StorageKeyRequest
import lt.oranges.orangchat.data.model.VaultWriteRequest
import lt.oranges.orangchat.data.remote.ApiService

@Singleton
class StorageKeyRepository @Inject constructor(
    private val api: ApiService,
    private val keystore: E2eeKeystore,
    private val e2ee: E2eeRepository,
) {
    data class StorageKey(val keyId: String, val key: ByteArray)

    data class Stored(val value: JsonElement?)

    private val lock = Mutex()
    private var cached: Pair<String, StorageKey>? = null
    private val json = Json { ignoreUnknownKeys = true }

    private suspend fun verifiedDevices(): List<E2eeDevice> {
        val list = api.getMyE2eeDevices()
        val verified = e2ee.verifyList(list)
        return list.devices.filter { verified.authorizedDeviceIds.contains(it.id) }
    }

    private fun wrapFor(
        identity: E2eeKeystore.LocalIdentity,
        keyId: String,
        key: ByteArray,
        devices: List<E2eeDevice>,
    ) = devices.map { device ->
        val wrap = E2ee.wrapConversationKey(key, E2ee.storageWrapLabel(keyId), device.id, E2ee.fromBase64(device.ikDhPub))
        StorageKeyEnvelope(
            deviceId = device.id,
            createdBy = identity.deviceId,
            ephemeralPub = E2ee.toBase64(wrap.ephemeralPub),
            wrapNonce = E2ee.toBase64(wrap.wrapNonce),
            wrapped = E2ee.toBase64(wrap.wrapped),
            signature = E2ee.toBase64(keystore.sign(E2ee.storageEnvelopeBytes(keyId, device.id, wrap))),
        )
    }

    private fun open(
        identity: E2eeKeystore.LocalIdentity,
        keyId: String,
        envelope: StorageKeyEnvelope,
        devices: List<E2eeDevice>,
    ): ByteArray {
        val wrap = E2ee.WrappedKey(
            E2ee.fromBase64(envelope.ephemeralPub),
            E2ee.fromBase64(envelope.wrapNonce),
            E2ee.fromBase64(envelope.wrapped),
        )
        val creator = devices.find { it.id == envelope.createdBy }
        val signed = creator != null && E2ee.verify(
            E2ee.fromBase64(creator.ikSigPub),
            E2ee.storageEnvelopeBytes(keyId, identity.deviceId, wrap),
            E2ee.fromBase64(envelope.signature),
        )
        if (!signed) throw E2eeRepository.E2eeException("The storage key was not wrapped by one of your devices.")
        val agreement = keystore.agreementPrivate()
            ?: throw E2eeRepository.E2eeException("This device has no encryption identity yet.")
        return E2ee.unwrapConversationKey(agreement, E2ee.storageWrapLabel(keyId), identity.deviceId, wrap)
    }

    private suspend fun resolve(identity: E2eeKeystore.LocalIdentity): StorageKey? {
        repeat(3) {
            val state = api.getStorageKey(identity.deviceId)
            val devices = verifiedDevices()
            val keyId = state.keyId
            if (keyId != null && state.envelope != null) {
                val key = open(identity, keyId, state.envelope, devices)
                val missing = devices.filterNot { state.deviceIds.contains(it.id) }
                if (missing.isNotEmpty()) {
                    runCatching { api.putStorageKey(StorageKeyRequest(keyId, wrapFor(identity, keyId, key, missing))) }
                }
                return StorageKey(keyId, key)
            }
            if (keyId != null) return null

            val newId = E2ee.toHex(E2ee.randomBytes(16))
            val key = E2ee.randomBytes(32)
            val response = api.putStorageKey(StorageKeyRequest(newId, wrapFor(identity, newId, key, devices)))
            if (response.isSuccessful) return StorageKey(newId, key)
            if (response.code() != 409) throw E2eeRepository.E2eeException("Could not save the storage key.")
        }
        return null
    }

    suspend fun storageKey(): StorageKey? = withContext(Dispatchers.IO) {
        lock.withLock {
            val identity = keystore.identity() ?: return@withLock null
            cached?.takeIf { it.first == identity.userId }?.let { return@withLock it.second }
            resolve(identity)?.also { cached = identity.userId to it }
        }
    }

    suspend fun share(): StorageKey? {
        forget()
        return storageKey()
    }

    fun forget() {
        cached = null
    }

    private suspend fun readEntry(sk: StorageKey, name: String): Pair<JsonElement?, Int> {
        val entry = api.getVault(name)
        val data = entry.data
        if (data == null || entry.keyId != sk.keyId) return null to entry.version
        val plain = E2ee.openVault(sk.key, sk.keyId, name, E2ee.fromBase64(data))
        return json.parseToJsonElement(String(plain, Charsets.UTF_8)) to entry.version
    }

    suspend fun readVault(name: String): Stored? = withContext(Dispatchers.IO) {
        val sk = storageKey() ?: return@withContext null
        Stored(readEntry(sk, name).first)
    }

    suspend fun updateVault(name: String, change: (JsonElement?) -> JsonElement): JsonElement? =
        withContext(Dispatchers.IO) {
            repeat(5) {
                val sk = storageKey() ?: return@withContext null
                val (value, version) = readEntry(sk, name)
                val next = change(value)
                val sealed = E2ee.sealVault(sk.key, sk.keyId, name, next.toString().toByteArray(Charsets.UTF_8))
                val response = api.putVault(name, VaultWriteRequest(sk.keyId, E2ee.toBase64(sealed), version))
                if (response.isSuccessful) return@withContext next
                if (response.code() != 409) throw E2eeRepository.E2eeException("Could not save; please try again.")
                forget()
            }
            throw E2eeRepository.E2eeException("Could not save; please try again.")
        }
}