package lt.oranges.orangchat.feature.e2ee
import androidx.compose.foundation.shape.CircleShape
import lt.oranges.orangchat.util.AppStrings
import androidx.compose.ui.platform.LocalContext
import lt.oranges.orangchat.R
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.HelpOutline
import androidx.compose.material.icons.filled.Key
import androidx.compose.material.icons.filled.Lock
import androidx.compose.material.icons.filled.MenuBook
import androidx.compose.material.icons.filled.QrCodeScanner
import androidx.compose.material.icons.filled.Smartphone
import androidx.compose.material.icons.filled.VisibilityOff
import androidx.compose.material.icons.filled.Warning
import androidx.compose.material3.Icon
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import lt.oranges.orangchat.ui.components.OrangDialog
import lt.oranges.orangchat.ui.components.Text
import lt.oranges.orangchat.ui.theme.OrangRadius
import lt.oranges.orangchat.ui.theme.OrangTheme

@Composable
private fun ExplainerPoint(icon: ImageVector, title: Int, body: Int) {
    val context = LocalContext.current
    val c = OrangTheme.colors
    Row(horizontalArrangement = Arrangement.spacedBy(14.dp), verticalAlignment = Alignment.CenterVertically) {
        Box(
            modifier = Modifier.size(44.dp).background(c.primary.copy(alpha = 0.12f), CircleShape),
            contentAlignment = Alignment.Center,
        ) {
            Icon(icon, contentDescription = null, tint = c.primary, modifier = Modifier.size(22.dp))
        }
        Column(modifier = Modifier.weight(1f)) {
            Text(AppStrings.get(context, title), color = c.ink, fontSize = 15.sp, fontWeight = FontWeight.SemiBold)
            Text(AppStrings.get(context, body), color = c.inkSecondary, fontSize = 14.sp)
        }
    }
}

@Composable
fun EncryptionExplainerContent(modifier: Modifier = Modifier) {
    Column(modifier = modifier, verticalArrangement = Arrangement.spacedBy(18.dp)) {
        ExplainerPoint(Icons.Default.Lock, R.string.enc_explain_lock_title, R.string.enc_explain_lock_body)
        ExplainerPoint(Icons.Default.Key, R.string.enc_explain_key_title, R.string.enc_explain_key_body)
        ExplainerPoint(Icons.Default.QrCodeScanner, R.string.enc_explain_check_title, R.string.enc_explain_check_body)
        ExplainerPoint(Icons.Default.Warning, R.string.enc_explain_changed_title, R.string.enc_explain_changed_body)
        ExplainerPoint(Icons.Default.Smartphone, R.string.enc_explain_device_title, R.string.enc_explain_device_body)
        ExplainerPoint(Icons.Default.VisibilityOff, R.string.enc_explain_visible_title, R.string.enc_explain_visible_body)
    }
}

@Composable
fun EncryptionExplainerDialog(onDismiss: () -> Unit) {
        val context = LocalContext.current
    OrangDialog(
        onDismiss = onDismiss,
        title = AppStrings.get(context, R.string.enc_explain_title),
    ) {
        EncryptionExplainerContent(
            modifier = Modifier
                .heightIn(max = 520.dp)
                .verticalScroll(rememberScrollState()),
        )
    }
}

@Composable
fun HowEncryptionWorksLink(onClick: () -> Unit, modifier: Modifier = Modifier) {
        val context = LocalContext.current
    val c = OrangTheme.colors
    Row(
        modifier = modifier.clickable(onClick = onClick),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(
            Icons.Default.HelpOutline,
            contentDescription = null,
            tint = c.inkMuted,
            modifier = Modifier.size(14.dp),
        )
        Spacer(Modifier.width(6.dp))
        Text(
            AppStrings.get(context, R.string.catalog_how_does_this_work_1ae14530),
            color = c.inkMuted,
            fontSize = 12.sp,
            textDecoration = TextDecoration.Underline,
        )
    }
}