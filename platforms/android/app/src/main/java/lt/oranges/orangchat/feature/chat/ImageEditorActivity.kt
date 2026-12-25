package lt.oranges.orangchat.feature.chat

import android.annotation.SuppressLint
import android.app.Activity
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.BitmapShader
import android.graphics.Canvas
import android.graphics.Color as AndroidColor
import android.graphics.ColorSpace
import android.graphics.ImageDecoder
import android.graphics.Matrix
import android.graphics.Paint
import android.graphics.PointF
import android.graphics.PorterDuff
import android.graphics.PorterDuffXfermode
import android.graphics.Rect
import android.graphics.RectF
import android.graphics.Shader
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.net.Uri
import android.os.Bundle
import android.os.SystemClock
import android.view.MotionEvent
import android.view.View
import android.view.ViewConfiguration
import android.view.ViewGroup
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.TextView
import android.widget.Toast
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.PickVisualMediaRequest
import androidx.activity.result.contract.ActivityResultContract
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.systemBarsPadding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.Redo
import androidx.compose.material.icons.automirrored.filled.Undo
import androidx.compose.material.icons.filled.AddPhotoAlternate
import androidx.compose.material.icons.filled.BlurOn
import androidx.compose.material.icons.filled.Brush
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.Crop
import androidx.compose.material.icons.filled.NorthEast
import androidx.compose.material.icons.filled.Rotate90DegreesCw
import androidx.compose.material.icons.filled.TextFields
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.Icon
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.content.FileProvider
import androidx.hilt.navigation.compose.hiltViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.canhub.cropper.CropImageContract
import com.canhub.cropper.CropImageContractOptions
import com.canhub.cropper.CropImageOptions
import com.canhub.cropper.CropImageView
import dagger.hilt.android.AndroidEntryPoint
import ja.burhanrashid52.photoeditor.BrushViewChangeListener
import ja.burhanrashid52.photoeditor.DrawingView
import ja.burhanrashid52.photoeditor.OnPhotoEditorListener
import ja.burhanrashid52.photoeditor.PhotoEditor
import ja.burhanrashid52.photoeditor.PhotoEditorView
import ja.burhanrashid52.photoeditor.R as PhotoEditorR
import ja.burhanrashid52.photoeditor.TextStyleBuilder
import ja.burhanrashid52.photoeditor.ViewType
import ja.burhanrashid52.photoeditor.shape.ArrowPointerLocation
import ja.burhanrashid52.photoeditor.shape.ShapeBuilder
import ja.burhanrashid52.photoeditor.shape.ShapeType
import java.io.File
import java.io.IOException
import java.util.UUID
import java.util.WeakHashMap
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import lt.oranges.orangchat.LocalizedActivity
import lt.oranges.orangchat.R
import lt.oranges.orangchat.feature.settings.ThemeViewModel
import lt.oranges.orangchat.ui.components.ConfirmDialog
import lt.oranges.orangchat.ui.components.Text
import lt.oranges.orangchat.ui.theme.OrangChatTheme
import lt.oranges.orangchat.ui.theme.OrangTheme
import lt.oranges.orangchat.ui.theme.ThemePreference
import lt.oranges.orangchat.util.AppStrings

private const val MAX_IMAGE_SIDE = 2048
private const val MAX_STICKER_SIDE = 512
private const val MAX_SESSIONS = 6
private const val MAX_PATCH_BYTES = 96L * 1024 * 1024
private const val OUTPUT_QUALITY = 92
private const val CROP_SOURCE_QUALITY = 97
private const val TEXT_SIZE_SP = 28f
private const val CLOSE_TOUCH_RADIUS_DP = 20f

private val EDITOR_SWATCHES = listOf(
    Color(0xFFFFFFFF) to "White",
    Color(0xFF111111) to "Black",
    Color(0xFFF0443B) to "Red",
    Color(0xFFFF7A1A) to "Orange",
    Color(0xFFFFC928) to "Yellow",
    Color(0xFF35B85F) to "Green",
    Color(0xFF2E8CF0) to "Blue",
    Color(0xFFF062A6) to "Pink",
)

// Opens the editor on any readable image and returns the edited copy, or null when cancelled.
class EditImageContract : ActivityResultContract<Uri, Uri?>() {
    override fun createIntent(context: Context, input: Uri): Intent =
        Intent(context, ImageEditorActivity::class.java).setData(input)

    override fun parseResult(resultCode: Int, intent: Intent?): Uri? =
        intent?.data?.takeIf { resultCode == Activity.RESULT_OK }
}

@AndroidEntryPoint
class ImageEditorActivity : LocalizedActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        val source = intent.data
        if (source == null) {
            finish()
            return
        }
        setContent {
            val themeVm: ThemeViewModel = hiltViewModel()
            val preset by themeVm.preset.collectAsStateWithLifecycle()
            OrangChatTheme(
                preference = ThemePreference.DARK,
                preset = preset.takeIf { it.isDark },
            ) {
                ImageEditorScreen(
                    source = source,
                    onCancel = ::finish,
                    onDone = { uri ->
                        setResult(RESULT_OK, Intent().setData(uri))
                        finish()
                    },
                )
            }
        }
    }
}

private enum class EditorTool { DRAW, ARROW, CENSOR }

private enum class CensorMode { PIXELATE, BLUR }

private class EditOp(val bytes: Long = 0, val undo: () -> Unit, val redo: () -> Unit)

private data class TextSpec(val text: String, val color: Int, val background: Boolean)

private data class TextDraft(val view: View?, val spec: TextSpec)

private class CensorMap(val bitmap: Bitmap, val block: Int)

private class CensorMaps(val pixelated: CensorMap, val blurred: CensorMap) {
    fun of(mode: CensorMode) = if (mode == CensorMode.PIXELATE) pixelated else blurred
}

// One base bitmap plus its overlays. Crop and rotate start a new session so undo can return to live overlays.
@SuppressLint("ClickableViewAccessibility")
private class EditorSession(
    context: Context,
    val base: Bitmap,
    private val onChanged: () -> Unit,
    private val onEditText: (View, TextSpec) -> Unit,
) {
    val view = PhotoEditorView(context)
    private val editor: PhotoEditor
    private val drawing: DrawingView
    private val density = context.resources.displayMetrics.density
    private val undoOps = ArrayDeque<EditOp>()
    private val redoOps = ArrayDeque<EditOp>()
    private val textSpecs = WeakHashMap<View, TextSpec>()
    private var strokes = 0
    private var replaying = false
    var maps: CensorMaps? = null

    var viewWidth = 0
        private set
    var viewHeight = 0
        private set

    val canUndo get() = undoOps.isNotEmpty()
    val canRedo get() = redoOps.isNotEmpty()

    init {
        drawing = (0 until view.childCount).firstNotNullOf { view.getChildAt(it) as? DrawingView }
        editor = PhotoEditor.Builder(context, view)
            .setPinchTextScalable(true)
            .setDefaultTextTypeface(Typeface.DEFAULT_BOLD)
            .build()
        // build() resets the image's layout and scale type, so these have to come after it.
        view.source.layoutParams = view.source.layoutParams.apply { height = ViewGroup.LayoutParams.MATCH_PARENT }
        view.source.scaleType = ImageView.ScaleType.FIT_CENTER
        view.source.setImageBitmap(base)
        // The library pairs its own undo with view order, so strokes are tracked here instead.
        drawing.setBrushViewChangeListener(object : BrushViewChangeListener {
            override fun onViewAdd(drawingView: DrawingView) = syncStrokes()
            override fun onViewRemoved(drawingView: DrawingView) = Unit
            override fun onStartDrawing() = Unit
            override fun onStopDrawing() = Unit
        })
        editor.setOnPhotoEditorListener(object : OnPhotoEditorListener {
            override fun onEditTextChangeListener(rootView: View, text: String, colorCode: Int) = editText(rootView)
            override fun onAddViewListener(viewType: ViewType, numberOfAddedViews: Int) = Unit
            override fun onRemoveViewListener(viewType: ViewType, numberOfAddedViews: Int) = Unit
            override fun onStartViewChangeListener(viewType: ViewType) = Unit
            override fun onStopViewChangeListener(viewType: ViewType) = Unit
            override fun onTouchSourceImage(event: MotionEvent) = Unit
        })
    }

    fun ensureSize(width: Int, height: Int) {
        if (viewWidth > 0 || width <= 0 || height <= 0) return
        val scale = min(width.toFloat() / base.width, height.toFloat() / base.height)
        viewWidth = (base.width * scale).roundToInt().coerceAtLeast(1)
        viewHeight = (base.height * scale).roundToInt().coerceAtLeast(1)
    }

    // History

    fun undo() {
        val op = undoOps.removeLastOrNull() ?: return
        editor.clearHelperBox()
        op.undo()
        redoOps.addLast(op)
        onChanged()
    }

    fun redo() {
        val op = redoOps.removeLastOrNull() ?: return
        editor.clearHelperBox()
        op.redo()
        undoOps.addLast(op)
        onChanged()
    }

    fun clearRedo() = redoOps.clear()

    private fun push(op: EditOp) {
        redoOps.clear()
        undoOps.addLast(op)
        while (undoOps.size > 1 && undoOps.sumOf { it.bytes } > MAX_PATCH_BYTES) undoOps.removeFirst()
        onChanged()
    }

    // Drawing

    fun useShape(type: ShapeType, color: Int, size: Float) {
        editor.setShape(ShapeBuilder().withShapeType(type).withShapeColor(color).withShapeSize(size))
        editor.setBrushDrawingMode(true)
        editor.clearHelperBox()
    }

    fun useEraser(size: Float) {
        editor.setBrushDrawingMode(true)
        editor.setBrushEraserSize(size)
        editor.brushEraser()
        editor.clearHelperBox()
    }

    fun stopDrawing() = editor.setBrushDrawingMode(false)

    // A tap adds no shape and a cancelled stroke never reports one, so count shapes rather than callbacks.
    fun syncStrokes() {
        if (replaying) return
        val drawn = drawing.drawingPath.first.size
        while (strokes < drawn) {
            strokes++
            push(
                EditOp(
                    undo = { replay { drawing.undo() }; strokes-- },
                    redo = { replay { drawing.redo() }; strokes++ },
                ),
            )
        }
        strokes = drawn
    }

    private inline fun replay(block: () -> Unit) {
        replaying = true
        try {
            block()
        } finally {
            replaying = false
        }
    }

    // Text and stickers

    fun addText(spec: TextSpec) {
        editor.addText(spec.text, styleFor(spec))
        val added = adoptLast()
        textSpecs[added] = spec
        padText(added, spec)
    }

    fun updateText(target: View, spec: TextSpec) {
        val before = textSpecs[target] ?: return
        if (before == spec) return
        applyText(target, spec)
        push(EditOp(undo = { applyText(target, before) }, redo = { applyText(target, spec) }))
    }

    fun addSticker(bitmap: Bitmap) {
        editor.addImage(bitmap)
        adoptLast()
    }

    fun editText(target: View) {
        textSpecs[target]?.let { onEditText(target, it) }
    }

    fun isText(target: View) = target in textSpecs

    fun delete(target: View) {
        detach(target)
        push(EditOp(undo = { attach(target) }, redo = { detach(target) }))
    }

    private fun adoptLast(): View {
        val added = view.getChildAt(view.childCount - 1)
        added.findViewById<View>(PhotoEditorR.id.imgPhotoEditorClose)?.setOnClickListener { delete(added) }
        push(EditOp(undo = { detach(added) }, redo = { attach(added) }))
        return added
    }

    private fun attach(target: View) {
        if (target.parent == null) view.addView(target)
    }

    private fun detach(target: View) {
        editor.clearHelperBox()
        view.removeView(target)
    }

    private fun applyText(target: View, spec: TextSpec) {
        editor.editText(target, spec.text, styleFor(spec))
        textSpecs[target] = spec
        padText(target, spec)
    }

    private fun padText(target: View, spec: TextSpec) {
        val horizontal = if (spec.background) (10 * density).roundToInt() else 0
        val vertical = if (spec.background) (4 * density).roundToInt() else 0
        target.findViewById<TextView>(PhotoEditorR.id.tvPhotoEditorText)
            ?.setPadding(horizontal, vertical, horizontal, vertical)
    }

    private fun styleFor(spec: TextSpec) = TextStyleBuilder().apply {
        withTextSize(TEXT_SIZE_SP)
        withTextColor(spec.color)
        if (spec.background) {
            withBackgroundDrawable(
                GradientDrawable().apply {
                    cornerRadius = 10 * density
                    setColor(textBackdrop(Color(spec.color)).toArgb())
                },
            )
        } else {
            withBackgroundColor(AndroidColor.TRANSPARENT)
        }
    }

    // Hit testing, in the coordinates of this session's view

    fun graphicAt(point: PointF): View? {
        for (index in view.childCount - 1 downTo 0) {
            val child = view.getChildAt(index)
            if (child.tag !is ViewType) continue
            val local = toLocal(child, point) ?: continue
            if (local.x in 0f..child.width.toFloat() && local.y in 0f..child.height.toFloat()) return child
        }
        return null
    }

    // The library's delete handle is 15 to 25dp, so the tap area around it is widened here.
    fun closeTargetAt(point: PointF): View? {
        for (index in view.childCount - 1 downTo 0) {
            val child = view.getChildAt(index)
            val handle = closeHandle(child) ?: continue
            if (handle.visibility != View.VISIBLE) continue
            val center = floatArrayOf(handle.left + handle.width / 2f, handle.top + handle.height / 2f)
            child.matrix.mapPoints(center)
            val distance = hypot(center[0] + child.left - point.x, center[1] + child.top - point.y)
            if (distance <= CLOSE_TOUCH_RADIUS_DP * density) return child
        }
        return null
    }

    // The library only drags a graphic it has seen tapped, so replay a tap to select on first touch.
    fun select(target: View, rawX: Float, rawY: Float) {
        if (closeHandle(target)?.visibility == View.VISIBLE) return
        val now = SystemClock.uptimeMillis()
        for (action in intArrayOf(MotionEvent.ACTION_DOWN, MotionEvent.ACTION_UP)) {
            val event = MotionEvent.obtain(now, now, action, rawX, rawY, 0)
            event.offsetLocation(target.width / 2f - rawX, target.height / 2f - rawY)
            target.dispatchTouchEvent(event)
            event.recycle()
        }
    }

    private fun closeHandle(target: View): View? =
        if (target.tag is ViewType) target.findViewById(PhotoEditorR.id.imgPhotoEditorClose) else null

    // Censoring, painted straight into the base bitmap

    private var strokeBackup: Bitmap? = null
    private var strokePaint: Paint? = null
    private var strokeBounds = RectF()
    private var lastPoint = PointF()

    fun beginCensor(point: PointF, mode: CensorMode, diameter: Float) {
        val map = maps?.of(mode) ?: return
        val position = toBitmap(point) ?: return
        strokeBackup = base.copy(Bitmap.Config.ARGB_8888, false) ?: return
        val shader = BitmapShader(map.bitmap, Shader.TileMode.CLAMP, Shader.TileMode.CLAMP)
        shader.setLocalMatrix(Matrix().apply { setScale(map.block.toFloat(), map.block.toFloat()) })
        strokePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            this.shader = shader
            isFilterBitmap = mode == CensorMode.BLUR
            style = Paint.Style.STROKE
            strokeCap = Paint.Cap.ROUND
            strokeWidth = diameter * base.width / viewWidth.coerceAtLeast(1)
        }
        strokeBounds = RectF(position.x, position.y, position.x, position.y)
        lastPoint = position
        Canvas(base).drawPoint(position.x, position.y, strokePaint!!)
        view.source.invalidate()
    }

    fun continueCensor(points: List<PointF>) {
        val paint = strokePaint ?: return
        val canvas = Canvas(base)
        for (point in points) {
            val position = toBitmap(point) ?: continue
            canvas.drawLine(lastPoint.x, lastPoint.y, position.x, position.y, paint)
            strokeBounds.union(position.x, position.y)
            lastPoint = position
        }
        view.source.invalidate()
    }

    fun endCensor() {
        val paint = strokePaint ?: return
        val backup = strokeBackup ?: return
        strokePaint = null
        strokeBackup = null
        val reach = paint.strokeWidth / 2 + 2
        val area = Rect(
            (strokeBounds.left - reach).toInt(),
            (strokeBounds.top - reach).toInt(),
            (strokeBounds.right + reach).toInt() + 1,
            (strokeBounds.bottom + reach).toInt() + 1,
        )
        if (area.intersect(0, 0, base.width, base.height)) {
            val before = cutPatch(backup, area)
            val after = cutPatch(base, area)
            push(
                EditOp(
                    bytes = before.byteCount.toLong() + after.byteCount,
                    undo = { pastePatch(before, area) },
                    redo = { pastePatch(after, area) },
                ),
            )
        }
        backup.recycle()
    }

    private fun cutPatch(from: Bitmap, area: Rect): Bitmap {
        val patch = blankBitmap(area.width(), area.height())
        Canvas(patch).drawBitmap(from, -area.left.toFloat(), -area.top.toFloat(), null)
        return patch
    }

    private fun pastePatch(patch: Bitmap, area: Rect) {
        val paint = Paint().apply { xfermode = PorterDuffXfermode(PorterDuff.Mode.SRC) }
        Canvas(base).drawBitmap(patch, area.left.toFloat(), area.top.toFloat(), paint)
        view.source.invalidate()
    }

    private fun toBitmap(point: PointF): PointF? {
        val image = view.source
        val inverse = Matrix()
        if (!image.imageMatrix.invert(inverse)) return null
        val mapped = floatArrayOf(
            point.x - image.left - image.paddingLeft,
            point.y - image.top - image.paddingTop,
        )
        inverse.mapPoints(mapped)
        return PointF(mapped[0], mapped[1])
    }

    // Output

    private val hasOverlays: Boolean
        get() = strokes > 0 || (0 until view.childCount).any { view.getChildAt(it).tag is ViewType }

    // Rendered at the bitmap's own resolution, the library's saveAsBitmap would only capture screen pixels.
    fun flatten(): Bitmap {
        editor.clearHelperBox()
        if (!hasOverlays || viewWidth == 0) return base
        val output = blankBitmap(base.width, base.height)
        val canvas = Canvas(output)
        canvas.drawBitmap(base, 0f, 0f, null)
        canvas.scale(base.width / viewWidth.toFloat(), base.height / viewHeight.toFloat())
        for (index in 0 until view.childCount) {
            val child = view.getChildAt(index)
            if (child === view.source || child.visibility != View.VISIBLE) continue
            val saved = canvas.save()
            canvas.translate(child.left.toFloat(), child.top.toFloat())
            canvas.concat(child.matrix)
            // Eraser strokes clear pixels, the layer keeps them from clearing the photo.
            if (child is DrawingView) canvas.saveLayer(null, null)
            child.draw(canvas)
            canvas.restoreToCount(saved)
        }
        return output
    }
}

private fun toLocal(child: View, point: PointF): PointF? {
    val inverse = Matrix()
    if (!child.matrix.invert(inverse)) return null
    val mapped = floatArrayOf(point.x - child.left, point.y - child.top)
    inverse.mapPoints(mapped)
    return PointF(mapped[0], mapped[1])
}

private fun textBackdrop(color: Color): Color =
    if (color.luminance() > 0.4f) Color(0xFF111111) else Color.White

// Keeps the editor view at the size it was first laid out with and scales it, so overlays never drift.
@SuppressLint("ViewConstructor")
private class EditorHost(context: Context) : FrameLayout(context) {
    private val touchSlop = ViewConfiguration.get(context).scaledTouchSlop
    private var session: EditorSession? = null
    private var touched: View? = null
    private var closing: View? = null
    private var moved = false
    private var downX = 0f
    private var downY = 0f
    var censorMode: CensorMode? = null
    var censorDiameter = 0f

    fun show(next: EditorSession) {
        if (session === next) return
        removeAllViews()
        session = next
        addView(next.view)
    }

    override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
        val width = MeasureSpec.getSize(widthMeasureSpec)
        val height = MeasureSpec.getSize(heightMeasureSpec)
        setMeasuredDimension(width, height)
        val current = session ?: return
        current.ensureSize(width, height)
        current.view.measure(
            MeasureSpec.makeMeasureSpec(current.viewWidth, MeasureSpec.EXACTLY),
            MeasureSpec.makeMeasureSpec(current.viewHeight, MeasureSpec.EXACTLY),
        )
    }

    override fun onLayout(changed: Boolean, left: Int, top: Int, right: Int, bottom: Int) {
        val current = session ?: return
        val width = right - left
        val height = bottom - top
        if (current.viewWidth == 0 || current.viewHeight == 0) return
        val x = (width - current.viewWidth) / 2
        val y = (height - current.viewHeight) / 2
        current.view.layout(x, y, x + current.viewWidth, y + current.viewHeight)
        val fit = min(width.toFloat() / current.viewWidth, height.toFloat() / current.viewHeight)
        current.view.pivotX = current.viewWidth / 2f
        current.view.pivotY = current.viewHeight / 2f
        current.view.scaleX = fit
        current.view.scaleY = fit
    }

    override fun dispatchTouchEvent(event: MotionEvent): Boolean {
        val current = session ?: return false
        if (censorMode != null) return super.dispatchTouchEvent(event)
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                moved = false
                downX = event.x
                downY = event.y
                val point = toLocal(current.view, PointF(event.x, event.y))
                closing = point?.let(current::closeTargetAt)
                touched = if (closing == null) point?.let(current::graphicAt) else null
                touched?.let { current.select(it, event.rawX, event.rawY) }
            }
            MotionEvent.ACTION_POINTER_DOWN -> moved = true
            MotionEvent.ACTION_MOVE ->
                if (hypot(event.x - downX, event.y - downY) > touchSlop) moved = true
        }
        closing?.let { target ->
            if (event.actionMasked == MotionEvent.ACTION_UP && !moved) current.delete(target)
            if (event.actionMasked == MotionEvent.ACTION_UP || event.actionMasked == MotionEvent.ACTION_CANCEL) {
                closing = null
            }
            return true
        }
        super.dispatchTouchEvent(event)
        when (event.actionMasked) {
            MotionEvent.ACTION_UP -> {
                val tapped = touched
                touched = null
                val quick = event.eventTime - event.downTime < ViewConfiguration.getLongPressTimeout()
                if (tapped != null && !moved && quick && current.isText(tapped)) current.editText(tapped)
            }
            MotionEvent.ACTION_CANCEL -> {
                touched = null
                current.syncStrokes()
            }
        }
        return true
    }

    override fun onInterceptTouchEvent(event: MotionEvent): Boolean = censorMode != null

    @SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(event: MotionEvent): Boolean {
        val current = session ?: return false
        val mode = censorMode ?: return false
        val view = current.view
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN ->
                toLocal(view, PointF(event.x, event.y))?.let {
                    current.beginCensor(it, mode, censorDiameter / view.scaleX)
                }
            MotionEvent.ACTION_MOVE -> {
                val points = (0 until event.historySize).map {
                    PointF(event.getHistoricalX(0, it), event.getHistoricalY(0, it))
                } + PointF(event.getX(0), event.getY(0))
                // After the first finger lifts, index 0 is another finger and would draw a jump.
                if (event.getPointerId(0) == 0) current.continueCensor(points.mapNotNull { toLocal(view, it) })
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> current.endCensor()
        }
        return true
    }
}

private class ImageEditorState(private val context: Context, private val scope: CoroutineScope) {
    val host = EditorHost(context)
    private val density = context.resources.displayMetrics.density
    private val sessions = mutableListOf<EditorSession>()
    private var index = -1
    private val current get() = sessions.getOrNull(index)

    var busy by mutableStateOf(true)
        private set
    var tool by mutableStateOf<EditorTool?>(null)
        private set
    var erasing by mutableStateOf(false)
        private set
    var color by mutableStateOf(EDITOR_SWATCHES[2].first)
        private set
    var strokeDp by mutableFloatStateOf(6f)
        private set
    var censorMode by mutableStateOf(CensorMode.PIXELATE)
        private set
    var censorDp by mutableFloatStateOf(36f)
        private set
    var canUndo by mutableStateOf(false)
        private set
    var canRedo by mutableStateOf(false)
        private set
    var textDraft by mutableStateOf<TextDraft?>(null)
        private set

    suspend fun load(uri: Uri): Boolean {
        busy = true
        return try {
            openSession(decodeImage(context, uri, MAX_IMAGE_SIDE, opaque = true))
            true
        } catch (cancelled: CancellationException) {
            throw cancelled
        } catch (_: Exception) {
            false
        } catch (_: OutOfMemoryError) {
            false
        } finally {
            busy = false
        }
    }

    private fun openSession(base: Bitmap) {
        current?.clearRedo()
        while (sessions.size > index + 1) sessions.removeAt(sessions.lastIndex)
        sessions += EditorSession(
            context = context,
            base = base,
            onChanged = ::onSessionChanged,
            onEditText = { view, spec -> if (textDraft == null) textDraft = TextDraft(view, spec) },
        )
        if (sessions.size > MAX_SESSIONS) sessions.removeAt(0)
        showSession(sessions.lastIndex)
    }

    private fun showSession(next: Int) {
        index = next
        current?.let(host::show)
        applyTool()
        refresh()
    }

    private fun onSessionChanged() {
        // A fresh edit after undoing a crop or rotate drops the sessions that came after it.
        val session = current ?: return
        if (!session.canRedo && !replaying) {
            while (sessions.size > index + 1) sessions.removeAt(sessions.lastIndex)
        }
        refresh()
    }

    private var replaying = false

    private fun refresh() {
        canUndo = current?.canUndo == true || index > 0
        canRedo = current?.canRedo == true || index in 0 until sessions.lastIndex
    }

    fun undo() = replay {
        val session = current ?: return@replay
        if (session.canUndo) session.undo() else if (index > 0) showSession(index - 1)
    }

    fun redo() = replay {
        val session = current ?: return@replay
        if (session.canRedo) session.redo() else if (index < sessions.lastIndex) showSession(index + 1)
    }

    private inline fun replay(block: () -> Unit) {
        if (busy) return
        replaying = true
        try {
            block()
        } finally {
            replaying = false
        }
        refresh()
    }

    fun toggleTool(next: EditorTool) {
        tool = next.takeIf { it != tool }
        erasing = false
        applyTool()
    }

    fun pickColor(next: Color) {
        color = next
        erasing = false
        applyTool()
    }

    fun toggleEraser() {
        erasing = !erasing
        applyTool()
    }

    fun pickStroke(dp: Float) {
        strokeDp = dp
        applyTool()
    }

    fun pickCensorMode(mode: CensorMode) {
        censorMode = mode
        applyTool()
    }

    fun pickCensorSize(dp: Float) {
        censorDp = dp
        applyTool()
    }

    private fun applyTool() {
        val session = current ?: return
        host.censorMode = censorMode.takeIf { tool == EditorTool.CENSOR }
        host.censorDiameter = censorDp * density
        val size = strokeDp * density
        when (tool) {
            EditorTool.DRAW ->
                if (erasing) session.useEraser(size * 2) else session.useShape(ShapeType.Brush, color.toArgb(), size)
            EditorTool.ARROW ->
                session.useShape(ShapeType.Arrow(ArrowPointerLocation.END), color.toArgb(), size)
            EditorTool.CENSOR -> {
                session.stopDrawing()
                prepareCensor(session)
            }
            null -> session.stopDrawing()
        }
    }

    private var preparing: EditorSession? = null

    // Built once per session, before any censor stroke can touch the base.
    private fun prepareCensor(session: EditorSession) {
        if (session.maps != null || preparing === session) return
        preparing = session
        scope.launch {
            try {
                val maps = withContext(Dispatchers.Default) { buildCensorMaps(session.base) }
                if (session.maps == null) session.maps = maps
            } finally {
                preparing = null
            }
        }
    }

    private fun selectNothing() {
        tool = null
        erasing = false
        applyTool()
    }

    fun startText() {
        if (busy) return
        selectNothing()
        textDraft = TextDraft(null, TextSpec("", color.toArgb(), background = false))
    }

    fun finishText(spec: TextSpec) {
        val draft = textDraft ?: return
        textDraft = null
        val session = current ?: return
        val view = draft.view
        when {
            view == null -> if (spec.text.isNotBlank()) session.addText(spec)
            spec.text.isBlank() -> session.delete(view)
            else -> session.updateText(view, spec)
        }
    }

    fun cancelText() {
        textDraft = null
    }

    fun addSticker(uri: Uri) = work {
        val sticker = decodeImage(context, uri, MAX_STICKER_SIDE, opaque = false)
        selectNothing()
        current?.addSticker(sticker)
    }

    fun rotate() = work {
        val session = current ?: return@work
        val source = session.flatten()
        val rotated = withContext(Dispatchers.Default) {
            val turn = Matrix().apply { postRotate(90f) }
            normalized(Bitmap.createBitmap(source, 0, 0, source.width, source.height, turn, true), opaque = true)
        }
        openSession(rotated)
    }

    fun prepareCrop(onReady: (Uri) -> Unit) = work {
        val session = current ?: return@work
        val uri = writeJpeg(context, session.flatten(), "crop", CROP_SOURCE_QUALITY)
        cropSource = uri
        onReady(uri)
    }

    fun finishCrop(cropped: Uri?) {
        cropSource?.let(::discardTemporary)
        cropSource = null
        if (cropped == null || current == null) return
        work {
            openSession(decodeImage(context, cropped, MAX_IMAGE_SIDE, opaque = true))
            discardTemporary(cropped)
        }
    }

    private var cropSource: Uri? = null

    private fun discardTemporary(uri: Uri) {
        runCatching { context.contentResolver.delete(uri, null, null) }
    }

    fun export(onReady: (Uri) -> Unit) = work {
        val session = current ?: return@work
        onReady(writeJpeg(context, session.flatten(), "edited", OUTPUT_QUALITY))
    }

    private fun work(block: suspend () -> Unit) {
        if (busy) return
        busy = true
        scope.launch {
            val failed = try {
                block()
                false
            } catch (cancelled: CancellationException) {
                throw cancelled
            } catch (_: Exception) {
                true
            } catch (_: OutOfMemoryError) {
                true
            } finally {
                busy = false
            }
            if (failed) Toast.makeText(context, "Couldn't edit this image", Toast.LENGTH_SHORT).show()
        }
    }
}

private fun blankBitmap(width: Int, height: Int): Bitmap =
    Bitmap.createBitmap(width, height, Bitmap.Config.ARGB_8888).apply { density = Bitmap.DENSITY_NONE }

// ImageDecoder applies the EXIF orientation and scales while decoding, so large photos never load in full.
private suspend fun decodeImage(context: Context, uri: Uri, maxSide: Int, opaque: Boolean): Bitmap =
    withContext(Dispatchers.IO) {
        val source = ImageDecoder.createSource(context.contentResolver, uri)
        val decoded = ImageDecoder.decodeBitmap(source) { decoder, info, _ ->
            decoder.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
            decoder.isMutableRequired = true
            decoder.setTargetColorSpace(ColorSpace.get(ColorSpace.Named.SRGB))
            val longest = max(info.size.width, info.size.height)
            if (longest > maxSide) {
                val scale = maxSide.toFloat() / longest
                decoder.setTargetSize(
                    (info.size.width * scale).roundToInt().coerceAtLeast(1),
                    (info.size.height * scale).roundToInt().coerceAtLeast(1),
                )
            }
        }
        normalized(decoded, opaque)
    }

// Editing needs a mutable ARGB bitmap, and the JPEG output has no alpha so transparency becomes white.
private fun normalized(bitmap: Bitmap, opaque: Boolean): Bitmap {
    bitmap.density = Bitmap.DENSITY_NONE
    val ready = bitmap.isMutable && bitmap.config == Bitmap.Config.ARGB_8888 && !(opaque && bitmap.hasAlpha())
    if (ready) return bitmap
    val output = blankBitmap(bitmap.width, bitmap.height)
    val canvas = Canvas(output)
    if (opaque) canvas.drawColor(AndroidColor.WHITE)
    canvas.drawBitmap(bitmap, 0f, 0f, null)
    if (opaque) output.setHasAlpha(false)
    bitmap.recycle()
    return output
}

private suspend fun writeJpeg(context: Context, bitmap: Bitmap, prefix: String, quality: Int): Uri =
    withContext(Dispatchers.IO) {
        val directory = File(context.cacheDir, "camera").apply { mkdirs() }
        val file = File(directory, "$prefix-${UUID.randomUUID()}.jpg")
        val written = file.outputStream().use { bitmap.compress(Bitmap.CompressFormat.JPEG, quality, it) }
        if (!written) {
            file.delete()
            throw IOException("Could not encode the image")
        }
        FileProvider.getUriForFile(context, "${context.packageName}.fileprovider", file)
    }

private fun buildCensorMaps(base: Bitmap): CensorMaps {
    val block = (max(base.width, base.height) / 72).coerceIn(12, 28)
    val blurBlock = (block / 2).coerceAtLeast(4)
    return CensorMaps(
        pixelated = CensorMap(averageBlocks(base, block, blurPasses = 0), block),
        blurred = CensorMap(averageBlocks(base, blurBlock, blurPasses = 3), blurBlock),
    )
}

// Shrinks the image to one pixel per block, each the true average of the pixels it covers.
private fun averageBlocks(source: Bitmap, block: Int, blurPasses: Int): Bitmap {
    val columns = (source.width + block - 1) / block
    val rows = (source.height + block - 1) / block
    var averages = IntArray(columns * rows)
    val band = IntArray(source.width * block)
    for (row in 0 until rows) {
        val top = row * block
        val bandHeight = min(block, source.height - top)
        source.getPixels(band, 0, source.width, 0, top, source.width, bandHeight)
        for (column in 0 until columns) {
            val left = column * block
            val right = min(left + block, source.width)
            var red = 0
            var green = 0
            var blue = 0
            for (y in 0 until bandHeight) {
                for (x in left until right) {
                    val pixel = band[y * source.width + x]
                    red += pixel shr 16 and 0xFF
                    green += pixel shr 8 and 0xFF
                    blue += pixel and 0xFF
                }
            }
            val count = (right - left) * bandHeight
            averages[row * columns + column] = AndroidColor.rgb(red / count, green / count, blue / count)
        }
    }
    repeat(blurPasses) {
        averages = boxBlur(averages, columns, rows, horizontal = true)
        averages = boxBlur(averages, columns, rows, horizontal = false)
    }
    return blankBitmap(columns, rows).apply { setPixels(averages, 0, columns, 0, 0, columns, rows) }
}

private fun boxBlur(pixels: IntArray, width: Int, height: Int, horizontal: Boolean): IntArray {
    val radius = 2
    val output = IntArray(pixels.size)
    for (y in 0 until height) {
        for (x in 0 until width) {
            var red = 0
            var green = 0
            var blue = 0
            for (offset in -radius..radius) {
                val sampleX = if (horizontal) (x + offset).coerceIn(0, width - 1) else x
                val sampleY = if (horizontal) y else (y + offset).coerceIn(0, height - 1)
                val pixel = pixels[sampleY * width + sampleX]
                red += pixel shr 16 and 0xFF
                green += pixel shr 8 and 0xFF
                blue += pixel and 0xFF
            }
            val count = radius * 2 + 1
            output[y * width + x] = AndroidColor.rgb(red / count, green / count, blue / count)
        }
    }
    return output
}

@Composable
private fun ImageEditorScreen(source: Uri, onCancel: () -> Unit, onDone: (Uri) -> Unit) {
    val context = LocalContext.current
    val c = OrangTheme.colors
    val scope = rememberCoroutineScope()
    val state = remember { ImageEditorState(context, scope) }
    var confirmingDiscard by remember { mutableStateOf(false) }

    LaunchedEffect(source) {
        if (!state.load(source)) {
            Toast.makeText(context, "Couldn't open this image", Toast.LENGTH_SHORT).show()
            onCancel()
        }
    }

    val stickerPicker = rememberLauncherForActivityResult(ActivityResultContracts.PickVisualMedia()) { uri ->
        uri?.let(state::addSticker)
    }
    val cropper = rememberLauncherForActivityResult(CropImageContract()) { result ->
        state.finishCrop(result.uriContent.takeIf { result.isSuccessful })
    }
    val launchCrop: () -> Unit = {
        state.prepareCrop { uri ->
            cropper.launch(
                CropImageContractOptions(
                    uri = uri,
                    cropImageOptions = CropImageOptions(
                        fixAspectRatio = false,
                        allowRotation = true,
                        initialCropWindowPaddingRatio = 0f,
                        guidelines = CropImageView.Guidelines.ON_TOUCH,
                        activityBackgroundColor = c.surface0.toArgb(),
                        activityMenuIconColor = c.ink.toArgb(),
                        activityMenuTextColor = c.ink.toArgb(),
                        toolbarColor = c.surface0.toArgb(),
                        toolbarTitleColor = c.ink.toArgb(),
                        toolbarBackButtonColor = c.ink.toArgb(),
                        toolbarTintColor = c.ink.toArgb(),
                        progressBarColor = c.primary.toArgb(),
                        borderLineColor = c.primary.toArgb(),
                        borderCornerColor = c.primary.toArgb(),
                        guidelinesColor = c.ink.toArgb(),
                        outputCompressFormat = Bitmap.CompressFormat.JPEG,
                        outputCompressQuality = CROP_SOURCE_QUALITY,
                    ),
                ),
            )
        }
    }

    val close: () -> Unit = { if (state.canUndo) confirmingDiscard = true else onCancel() }
    BackHandler(onBack = close)

    Box(Modifier.fillMaxSize().background(c.surface0)) {
        Column(Modifier.fillMaxSize().systemBarsPadding()) {
            EditorTopBar(
                canUndo = state.canUndo && !state.busy,
                canRedo = state.canRedo && !state.busy,
                canFinish = !state.busy,
                onClose = close,
                onUndo = state::undo,
                onRedo = state::redo,
                onDone = { state.export(onDone) },
            )
            Box(Modifier.weight(1f).fillMaxWidth()) {
                AndroidView(
                    factory = { state.host },
                    modifier = Modifier.fillMaxSize().padding(12.dp),
                )
                if (state.busy) {
                    CircularProgressIndicator(
                        color = c.primary,
                        strokeWidth = 3.dp,
                        modifier = Modifier.align(Alignment.Center).size(36.dp),
                    )
                }
            }
            AnimatedVisibility(
                visible = state.tool != null,
                enter = fadeIn(tween(160)),
                exit = fadeOut(tween(120)),
            ) {
                // Holds the last tool while the bar fades out.
                var shown by remember { mutableStateOf(state.tool) }
                state.tool?.let { shown = it }
                Box(Modifier.fillMaxWidth().background(c.surface2)) {
                    if (shown == EditorTool.CENSOR) CensorOptions(state)
                    else StrokeOptions(state, withEraser = shown == EditorTool.DRAW)
                }
            }
            Row(
                horizontalArrangement = Arrangement.spacedBy(4.dp),
                modifier = Modifier
                    .fillMaxWidth()
                    .background(c.surface2)
                    .horizontalScroll(rememberScrollState())
                    .padding(horizontal = 8.dp, vertical = 8.dp),
            ) {
                ToolButton(Icons.Default.Brush, "Draw", state.tool == EditorTool.DRAW) {
                    state.toggleTool(EditorTool.DRAW)
                }
                ToolButton(Icons.Default.NorthEast, "Arrow", state.tool == EditorTool.ARROW) {
                    state.toggleTool(EditorTool.ARROW)
                }
                ToolButton(
                    Icons.Default.TextFields,
                    AppStrings.get(context, R.string.widget_field_body),
                    selected = false,
                    onClick = state::startText,
                )
                ToolButton(Icons.Default.BlurOn, "Censor", state.tool == EditorTool.CENSOR) {
                    state.toggleTool(EditorTool.CENSOR)
                }
                ToolButton(Icons.Default.AddPhotoAlternate, "Sticker", selected = false) {
                    if (!state.busy) {
                        stickerPicker.launch(
                            PickVisualMediaRequest(ActivityResultContracts.PickVisualMedia.ImageOnly),
                        )
                    }
                }
                ToolButton(Icons.Default.Crop, "Crop", selected = false, onClick = launchCrop)
                ToolButton(Icons.Default.Rotate90DegreesCw, "Rotate", selected = false, onClick = state::rotate)
            }
        }

        if (state.busy) {
            // Swallows touches while a bitmap is being replaced.
            Box(
                Modifier
                    .fillMaxSize()
                    .clickable(interactionSource = remember { MutableInteractionSource() }, indication = null) {},
            )
        }

        AnimatedContent(
            targetState = state.textDraft,
            transitionSpec = { fadeIn(tween(160)) togetherWith fadeOut(tween(120)) },
            label = "text",
            modifier = Modifier.fillMaxSize(),
        ) { draft ->
            if (draft != null) {
                TextEditorOverlay(
                    draft = draft,
                    active = draft === state.textDraft,
                    onCancel = state::cancelText,
                    onDone = state::finishText,
                )
            }
        }
    }

    if (confirmingDiscard) {
        ConfirmDialog(
            onDismiss = { confirmingDiscard = false },
            onConfirm = onCancel,
            title = "Discard edits?",
            message = "Your changes to this image will be lost.",
            confirmText = "Discard",
            cancelText = "Keep editing",
            destructive = true,
        )
    }
}

@Composable
private fun EditorTopBar(
    canUndo: Boolean,
    canRedo: Boolean,
    canFinish: Boolean,
    onClose: () -> Unit,
    onUndo: () -> Unit,
    onRedo: () -> Unit,
    onDone: () -> Unit,
) {
    val context = LocalContext.current
    Row(
        verticalAlignment = Alignment.CenterVertically,
        modifier = Modifier.fillMaxWidth().height(56.dp).padding(horizontal = 6.dp),
    ) {
        BarIcon(Icons.Default.Close, AppStrings.get(context, R.string.catalog_cancel_77dfd213), onClick = onClose)
        Spacer(Modifier.weight(1f))
        BarIcon(Icons.AutoMirrored.Filled.Undo, "Undo", enabled = canUndo, onClick = onUndo)
        BarIcon(Icons.AutoMirrored.Filled.Redo, "Redo", enabled = canRedo, onClick = onRedo)
        Spacer(Modifier.weight(1f))
        DoneButton(enabled = canFinish, onClick = onDone)
    }
}

@Composable
private fun BarIcon(icon: ImageVector, label: String, enabled: Boolean = true, onClick: () -> Unit) {
    val c = OrangTheme.colors
    Box(
        contentAlignment = Alignment.Center,
        modifier = Modifier
            .size(48.dp)
            .clip(CircleShape)
            .clickable(enabled = enabled, role = Role.Button, onClick = onClick),
    ) {
        Icon(
            icon,
            contentDescription = label,
            tint = if (enabled) c.ink else c.inkMuted.copy(alpha = 0.6f),
            modifier = Modifier.size(24.dp),
        )
    }
}

@Composable
private fun DoneButton(enabled: Boolean = true, onClick: () -> Unit) {
    val c = OrangTheme.colors
    Box(
        contentAlignment = Alignment.Center,
        modifier = Modifier
            .padding(end = 6.dp)
            .height(44.dp)
            .clip(RoundedCornerShape(12.dp))
            .background(if (enabled) c.primary else c.primary.copy(alpha = 0.5f))
            .clickable(enabled = enabled, role = Role.Button, onClick = onClick)
            .padding(horizontal = 18.dp),
    ) {
        Text(
            AppStrings.get(LocalContext.current, R.string.catalog_done_e9b450d1),
            color = c.inkOnPrimary,
            fontSize = 15.sp,
            fontWeight = FontWeight.SemiBold,
        )
    }
}

@Composable
private fun ToolButton(icon: ImageVector, label: String, selected: Boolean, onClick: () -> Unit) {
    val c = OrangTheme.colors
    val tint = if (selected) c.ink else c.inkSecondary
    Column(
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(4.dp, Alignment.CenterVertically),
        modifier = Modifier
            .clip(RoundedCornerShape(12.dp))
            .background(if (selected) c.surface4 else Color.Transparent)
            .selectable(selected = selected, role = Role.Button, onClick = onClick)
            .widthIn(min = 68.dp)
            .heightIn(min = 60.dp)
            .padding(horizontal = 8.dp, vertical = 6.dp),
    ) {
        Icon(icon, contentDescription = null, tint = tint, modifier = Modifier.size(24.dp))
        Text(label, color = tint, fontSize = 14.sp, fontWeight = FontWeight.Medium, maxLines = 1)
    }
}

@Composable
private fun StrokeOptions(state: ImageEditorState, withEraser: Boolean) {
    Column(Modifier.fillMaxWidth().padding(top = 8.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.padding(end = 12.dp)) {
            SwatchStrip(
                selected = state.color.takeIf { !state.erasing },
                onPick = state::pickColor,
                modifier = Modifier.weight(1f),
            )
            if (withEraser) ToggleChip("Eraser", state.erasing, state::toggleEraser)
        }
        SizeSlider(state.strokeDp, 2f..24f, "Stroke size", state::pickStroke)
    }
}

@Composable
private fun CensorOptions(state: ImageEditorState) {
    val c = OrangTheme.colors
    Column(Modifier.fillMaxWidth().padding(top = 8.dp)) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp)
                .background(c.surface0, RoundedCornerShape(12.dp))
                .padding(4.dp),
        ) {
            listOf(CensorMode.PIXELATE to "Pixelate", CensorMode.BLUR to "Blur").forEach { (mode, label) ->
                val selected = state.censorMode == mode
                Box(
                    contentAlignment = Alignment.Center,
                    modifier = Modifier
                        .weight(1f)
                        .height(40.dp)
                        .clip(RoundedCornerShape(8.dp))
                        .background(if (selected) c.surface4 else Color.Transparent)
                        .selectable(selected = selected, role = Role.RadioButton) { state.pickCensorMode(mode) },
                ) {
                    Text(
                        label,
                        color = if (selected) c.ink else c.inkSecondary,
                        fontSize = 14.sp,
                        fontWeight = FontWeight.SemiBold,
                    )
                }
            }
        }
        SizeSlider(state.censorDp, 12f..96f, "Brush size", state::pickCensorSize)
    }
}

@Composable
private fun SizeSlider(value: Float, range: ClosedFloatingPointRange<Float>, label: String, onChange: (Float) -> Unit) {
    val c = OrangTheme.colors
    Slider(
        value = value,
        onValueChange = onChange,
        valueRange = range,
        colors = SliderDefaults.colors(
            thumbColor = c.primary,
            activeTrackColor = c.primary,
            inactiveTrackColor = c.surface4,
        ),
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 16.dp)
            .semantics { contentDescription = label },
    )
}

@Composable
private fun SwatchStrip(selected: Color?, onPick: (Color) -> Unit, modifier: Modifier = Modifier) {
    val c = OrangTheme.colors
    Row(
        modifier = modifier
            .horizontalScroll(rememberScrollState())
            .padding(horizontal = 10.dp),
    ) {
        EDITOR_SWATCHES.forEach { (swatch, name) ->
            val active = swatch == selected
            Box(
                contentAlignment = Alignment.Center,
                modifier = Modifier
                    .size(44.dp)
                    .clip(CircleShape)
                    .selectable(selected = active, role = Role.RadioButton) { onPick(swatch) }
                    .semantics { contentDescription = name },
            ) {
                val size: Dp = if (active) 24.dp else 28.dp
                if (active) Box(Modifier.size(34.dp).border(2.dp, c.ink, CircleShape))
                Box(Modifier.size(size).background(swatch, CircleShape).border(1.dp, c.borderStrong, CircleShape))
            }
        }
    }
}

@Composable
private fun ToggleChip(label: String, checked: Boolean, onToggle: () -> Unit) {
    val c = OrangTheme.colors
    Box(
        contentAlignment = Alignment.Center,
        modifier = Modifier
            .height(44.dp)
            .clip(RoundedCornerShape(12.dp))
            .background(if (checked) c.primary else c.surface4)
            .toggleable(value = checked, role = Role.Switch) { onToggle() }
            .padding(horizontal = 14.dp),
    ) {
        Text(
            label,
            color = if (checked) c.inkOnPrimary else c.ink,
            fontSize = 14.sp,
            fontWeight = FontWeight.SemiBold,
        )
    }
}

@Composable
private fun TextEditorOverlay(
    draft: TextDraft,
    active: Boolean,
    onCancel: () -> Unit,
    onDone: (TextSpec) -> Unit,
) {
    val c = OrangTheme.colors
    val context = LocalContext.current
    val focus = remember { FocusRequester() }
    var value by remember { mutableStateOf(TextFieldValue(draft.spec.text, TextRange(draft.spec.text.length))) }
    var color by remember { mutableIntStateOf(draft.spec.color) }
    var background by remember { mutableStateOf(draft.spec.background) }

    BackHandler(enabled = active, onBack = onCancel)
    LaunchedEffect(Unit) { focus.requestFocus() }

    Column(
        Modifier
            .fillMaxSize()
            .background(Color.Black.copy(alpha = 0.86f))
            .clickable(
                interactionSource = remember { MutableInteractionSource() },
                indication = null,
            ) { focus.requestFocus() }
            .systemBarsPadding()
            .imePadding(),
    ) {
        Row(
            verticalAlignment = Alignment.CenterVertically,
            modifier = Modifier.fillMaxWidth().height(56.dp).padding(horizontal = 6.dp),
        ) {
            BarIcon(Icons.Default.Close, AppStrings.get(context, R.string.catalog_cancel_77dfd213), onClick = onCancel)
            Spacer(Modifier.weight(1f))
            DoneButton { onDone(TextSpec(value.text.trim(), color, background)) }
        }
        Box(
            contentAlignment = Alignment.Center,
            modifier = Modifier.weight(1f).fillMaxWidth().padding(horizontal = 24.dp),
        ) {
            val ink = Color(color)
            BasicTextField(
                value = value,
                onValueChange = { value = it },
                textStyle = TextStyle(
                    color = ink,
                    fontSize = TEXT_SIZE_SP.sp,
                    fontWeight = FontWeight.Bold,
                    textAlign = TextAlign.Center,
                ),
                cursorBrush = SolidColor(if (background) ink else c.primary),
                keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Sentences),
                modifier = Modifier
                    .widthIn(min = 48.dp)
                    .background(
                        if (background) textBackdrop(ink) else Color.Transparent,
                        RoundedCornerShape(10.dp),
                    )
                    .padding(horizontal = 10.dp, vertical = 4.dp)
                    .verticalScroll(rememberScrollState())
                    .focusRequester(focus)
                    .semantics { contentDescription = "Text" },
            )
        }
        Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.padding(end = 12.dp, bottom = 10.dp)) {
            SwatchStrip(
                selected = Color(color),
                onPick = { color = it.toArgb() },
                modifier = Modifier.weight(1f),
            )
            ToggleChip("Background", background) { background = !background }
        }
    }
}
