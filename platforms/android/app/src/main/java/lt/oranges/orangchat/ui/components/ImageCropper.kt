package lt.oranges.orangchat.ui.components

import android.graphics.Bitmap
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.toArgb
import com.canhub.cropper.CropImageContract
import com.canhub.cropper.CropImageContractOptions
import com.canhub.cropper.CropImageOptions
import com.canhub.cropper.CropImageView
import lt.oranges.orangchat.ui.theme.OrangTheme

@Composable
fun rememberCropImageLauncher(
    aspectRatioX: Int,
    aspectRatioY: Int,
    cropShape: CropImageView.CropShape = CropImageView.CropShape.RECTANGLE,
    onCropped: (Uri) -> Unit,
): (Uri) -> Unit {
    val colors = OrangTheme.colors
    val launcher = rememberLauncherForActivityResult(CropImageContract()) { result ->
        if (result.isSuccessful) {
            result.uriContent?.let(onCropped)
        }
    }
    return { uri ->
        launcher.launch(
            CropImageContractOptions(
                uri = uri,
                cropImageOptions = CropImageOptions(
                    fixAspectRatio = true,
                    aspectRatioX = aspectRatioX,
                    aspectRatioY = aspectRatioY,
                    cropShape = cropShape,
                    guidelines = CropImageView.Guidelines.ON_TOUCH,
                    activityBackgroundColor = colors.surface0.toArgb(),
                    activityMenuIconColor = colors.ink.toArgb(),
                    activityMenuTextColor = colors.ink.toArgb(),
                    toolbarColor = colors.surface0.toArgb(),
                    toolbarTitleColor = colors.ink.toArgb(),
                    toolbarBackButtonColor = colors.ink.toArgb(),
                    toolbarTintColor = colors.ink.toArgb(),
                    progressBarColor = colors.primary.toArgb(),
                    borderLineColor = colors.primary.toArgb(),
                    borderCornerColor = colors.primary.toArgb(),
                    guidelinesColor = colors.ink.toArgb(),
                    outputCompressFormat = Bitmap.CompressFormat.JPEG,
                    outputCompressQuality = 90,
                ),
            ),
        )
    }
}