package dev.oxispan

import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.viewModels
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialExpressiveTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.dynamicDarkColorScheme
import androidx.compose.material3.dynamicLightColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.platform.LocalContext
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import dev.oxispan.custom.Drawing

/** Where the activity's saved instance state carries the kept bytes. */
private const val KEPT = "dev.oxispan.kept"

/**
 * An app written in Rust with Oxispan. This is all the Kotlin it needs:
 *
 * ```kotlin
 * class MainActivity : OxispanActivity()
 * ```
 *
 * With custom components it takes one line more, [drawings].
 *
 * The Rust side has to be in the package as `liboxispan.so`.
 */
open class OxispanActivity : ComponentActivity() {
    /** What draws the custom components: `Drawings.all`, from the app's bindings. */
    protected open val drawings: List<Drawing<*, *>> get() = emptyList()

    /** The optional modules this app links, for system screens and view words alike. */
    protected open val modules: List<Module> get() = emptyList()

    private var kept: ByteArray? = null
    private val renderer: Renderer by viewModels {
        viewModelFactory { initializer { Renderer(drawings, modules, kept, coreOpener(intent, this@OxispanActivity, drawings)) } }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        kept = savedInstanceState?.getByteArray(KEPT)
        enableEdgeToEdge()
        // Saved state is kept by node id. Without a previous instance the core starts anew, and so do its ids.
        super.onCreate(savedInstanceState.takeIf { lastNonConfigurationInstance != null })
        AskFiles.prepare(applicationContext)
        renderer.attach(this)
        // The renderer has its copy now.
        kept = null
        setContent { Theme { Screen(renderer) } }
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        if (isChangingConfigurations) return
        renderer.save()?.let { outState.putByteArray(KEPT, it) }
    }

    override fun onDestroy() {
        renderer.detach(this)
        super.onDestroy()
    }
}

/** Material with the user's own colours, where the system has them. */
@Composable
private fun Theme(content: @Composable () -> Unit) {
    val (dark, context) = isSystemInDarkTheme() to LocalContext.current
    val colors = when {
        Build.VERSION.SDK_INT < Build.VERSION_CODES.S -> if (dark) darkColorScheme() else lightColorScheme()
        dark -> dynamicDarkColorScheme(context)
        else -> dynamicLightColorScheme(context)
    }
    MaterialExpressiveTheme(colorScheme = colors, content = content)
}
