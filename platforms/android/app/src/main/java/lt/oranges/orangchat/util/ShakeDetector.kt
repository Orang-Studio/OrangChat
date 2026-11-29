package lt.oranges.orangchat.util

import android.content.Context
import android.hardware.Sensor
import android.hardware.SensorEvent
import android.hardware.SensorEventListener
import android.hardware.SensorManager
import kotlin.math.sqrt

class ShakeDetector(
    private val onShake: () -> Unit,
) : SensorEventListener, AutoCloseable {
    private var manager: SensorManager? = null
    private var lastFiredAt = 0L
    private var hits = 0
    private var lastHitAt = 0L

    fun start(context: Context): ShakeDetector {
        val sensors = context.getSystemService(Context.SENSOR_SERVICE) as? SensorManager
        val accelerometer = sensors?.getDefaultSensor(Sensor.TYPE_ACCELEROMETER)
        if (accelerometer != null) {
            manager = sensors
            sensors.registerListener(this, accelerometer, SensorManager.SENSOR_DELAY_UI)
        }
        return this
    }

    override fun close() {
        manager?.unregisterListener(this)
        manager = null
    }

    override fun onAccuracyChanged(sensor: Sensor?, accuracy: Int) = Unit

    override fun onSensorChanged(event: SensorEvent) {
        val (x, y, z) = Triple(event.values[0], event.values[1], event.values[2])
        val gForce = sqrt(x * x + y * y + z * z) / SensorManager.GRAVITY_EARTH
        if (gForce < SHAKE_G_FORCE) return

        val now = System.currentTimeMillis()
        if (now - lastHitAt > HIT_WINDOW_MS) hits = 0
        lastHitAt = now
        hits++

        if (hits < HITS_REQUIRED) return
        if (now - lastFiredAt < COOLDOWN_MS) return
        lastFiredAt = now
        hits = 0
        onShake()
    }

    private companion object {
        const val SHAKE_G_FORCE = 3.0f
        const val HITS_REQUIRED = 5
        const val HIT_WINDOW_MS = 350L
        const val COOLDOWN_MS = 10_000L
    }
}