package lt.oranges.orangchat.ui.components

import android.content.Context
import android.content.Intent
import android.graphics.Color
import android.os.Bundle
import android.view.View
import androidx.activity.SystemBarStyle
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContract
import androidx.core.graphics.ColorUtils
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.updatePadding
import com.canhub.cropper.CropImageActivity
import com.canhub.cropper.CropImageContract
import com.canhub.cropper.CropImageContractOptions
import com.canhub.cropper.CropImageView

private const val EXTRA_COLOR = "color"

class CropContract : ActivityResultContract<CropImageContractOptions, CropImageView.CropResult>() {
    private val library = CropImageContract()

    override fun createIntent(context: Context, input: CropImageContractOptions): Intent =
        library.createIntent(context, input)
            .setClass(context, CropActivity::class.java)
            .putExtra(EXTRA_COLOR, input.cropImageOptions.toolbarColor ?: Color.BLACK)

    override fun parseResult(resultCode: Int, intent: Intent?) = library.parseResult(resultCode, intent)
}

// the library knows nothing about the system bars
class CropActivity : CropImageActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val color = intent.getIntExtra(EXTRA_COLOR, Color.BLACK)
        window.decorView.setBackgroundColor(color)
        val bars = if (ColorUtils.calculateLuminance(color) < 0.5) {
            SystemBarStyle.dark(Color.TRANSPARENT)
        } else {
            SystemBarStyle.light(Color.TRANSPARENT, Color.TRANSPARENT)
        }
        enableEdgeToEdge(bars, bars)
        ViewCompat.setOnApplyWindowInsetsListener(findViewById<View>(android.R.id.content)) { view, insets ->
            val safe = insets.getInsets(
                WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout(),
            )
            view.updatePadding(left = safe.left, right = safe.right, bottom = safe.bottom)
            insets
        }
    }
}
