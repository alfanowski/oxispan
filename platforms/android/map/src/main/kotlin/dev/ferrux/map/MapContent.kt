package dev.ferrux.map

import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import android.util.Log
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.role
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import com.google.android.gms.common.ConnectionResult
import com.google.android.gms.common.GoogleApiAvailability
import com.google.android.gms.maps.CameraUpdateFactory
import com.google.android.gms.maps.model.CameraPosition
import com.google.android.gms.maps.model.LatLng
import com.google.android.gms.maps.model.LatLngBounds
import com.google.maps.android.compose.CameraPositionState
import com.google.maps.android.compose.GoogleMap
import com.google.maps.android.compose.GoogleMapComposable
import com.google.maps.android.compose.MapEffect
import com.google.maps.android.compose.MapsComposeExperimentalApi
import com.google.maps.android.compose.Marker
import com.google.maps.android.compose.MarkerComposable
import com.google.maps.android.compose.rememberCameraPositionState
import com.google.maps.android.compose.rememberUpdatedMarkerState
import dev.ferrux.MapProps
import dev.ferrux.Module
import dev.ferrux.PinProps
import dev.ferrux.Registry
import dev.ferrux.Symbol
import dev.ferrux.ViewContent
import java.util.concurrent.atomic.AtomicBoolean

/** Registers the Google Maps Compose map view. */
object MapViews : Module {
    override fun register(registry: Registry) {
        registry.registerMap { MapContent(it) }
    }
}

private const val MAPS_KEY = "com.google.android.geo.API_KEY"
private val loggedKey = AtomicBoolean(false)
private val loggedServices = AtomicBoolean(false)

/** Why the map cannot be drawn here, or null when it can. Logs each cause once per process. */
private fun whyUnavailable(context: Context): String? {
    if (mapsKey(context).isNullOrBlank()) {
        if (loggedKey.compareAndSet(false, true)) {
            Log.w("Ferrux", "Map needs the app's meta-data $MAPS_KEY in its manifest")
        }
        return "This map needs a Google Maps API key in the app manifest"
    }
    val status = GoogleApiAvailability.getInstance().isGooglePlayServicesAvailable(context)
    if (status != ConnectionResult.SUCCESS) {
        if (loggedServices.compareAndSet(false, true)) {
            Log.w("Ferrux", "Map needs Google Play services (connection status $status)")
        }
        return "This map needs Google Play services"
    }
    return null
}

private fun mapsKey(context: Context): String? {
    val manager = context.packageManager
    val info = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
        manager.getApplicationInfo(
            context.packageName,
            PackageManager.ApplicationInfoFlags.of(PackageManager.GET_META_DATA.toLong()),
        )
    } else {
        @Suppress("DEPRECATION")
        manager.getApplicationInfo(context.packageName, PackageManager.GET_META_DATA)
    }
    return info.metaData?.getString(MAPS_KEY)
}

/**
 * One keyed map per node. The places arrive and leave by their node; choosing one reports it every
 * time; the camera fits them once and then belongs to the user, across turns too.
 */
private class MapContent(private val map: MapProps) : ViewContent {
    private var fitted = false
    private var savedCamera: CameraPosition? = null
    private var camera: CameraPositionState? = null
    private var unavailable: String? = null
    private var checked = false
    private var active by mutableStateOf(true)
    private var released = false

    @OptIn(MapsComposeExperimentalApi::class)
    @Composable
    override fun Content(modifier: Modifier, padding: PaddingValues) {
        val context = LocalContext.current.applicationContext
        if (!checked) {
            checked = true
            unavailable = whyUnavailable(context)
        }
        val reason = unavailable
        if (reason != null) {
            MapStandIn(reason, modifier)
            return
        }
        val live = active
        if (!live || released) return
        val title = map.description
        val pins = map.pins
        val state = rememberCameraPositionState {
            savedCamera?.let { position = it }
        }
        camera = state
        LaunchedEffect(state) {
            snapshotFlow { state.position }.collect { savedCamera = it }
        }
        var loaded by remember { mutableStateOf(false) }
        var googleMap by remember { mutableStateOf<com.google.android.gms.maps.GoogleMap?>(null) }
        Box(modifier.fillMaxSize().semantics { contentDescription = title }) {
            GoogleMap(
                modifier = Modifier.fillMaxSize(),
                cameraPositionState = state,
                contentDescription = title,
                contentPadding = padding,
                onMapLoaded = { loaded = true },
            ) {
                MapEffect(Unit) { map -> googleMap = map }
                for (pin in pins) {
                    key(pin.key) { PinMarker(pin) }
                }
            }
            // The map draws its pins in a surface a screen reader cannot walk: these are their titles.
            Column(Modifier.align(Alignment.TopStart)) {
                for (pin in pins) {
                    key(pin.key) {
                        Box(
                            Modifier.size(48.dp).semantics {
                                contentDescription = pin.title
                                role = Role.Button
                                onClick(label = pin.title) {
                                    pin.chosen()
                                    true
                                }
                            },
                        )
                    }
                }
            }
        }
        LaunchedEffect(loaded, googleMap, pins, live) {
            val shown = googleMap ?: return@LaunchedEffect
            if (live && loaded && !fitted && pins.isNotEmpty()) {
                fitted = true
                fit(shown, pins)
            }
        }
    }

    private fun fit(map: com.google.android.gms.maps.GoogleMap, pins: List<PinProps>) {
        if (pins.size == 1) {
            val only = pins.single()
            map.moveCamera(
                CameraUpdateFactory.newLatLngZoom(
                    LatLng(only.coordinate.latitude, only.coordinate.longitude),
                    15f,
                ),
            )
            return
        }
        val bounds = LatLngBounds.Builder().apply {
            for (pin in pins) include(LatLng(pin.coordinate.latitude, pin.coordinate.longitude))
        }.build()
        map.moveCamera(CameraUpdateFactory.newLatLngBounds(bounds, 64))
    }

    override fun pause() {
        if (!active) return
        active = false
        camera?.let { savedCamera = it.position }
    }

    override fun resume() {
        if (released || active) return
        active = true
    }

    override fun release() {
        if (released) return
        released = true
        active = false
        camera?.let { savedCamera = it.position }
        camera = null
    }
}

@GoogleMapComposable
@Composable
private fun PinMarker(pin: PinProps) {
    val position = LatLng(pin.coordinate.latitude, pin.coordinate.longitude)
    val state = rememberUpdatedMarkerState(position)
    val choose: (com.google.android.gms.maps.model.Marker) -> Boolean = {
        pin.chosen()
        true
    }
    val symbol = pin.symbol
    if (symbol == null) {
        Marker(
            state = state,
            title = pin.title,
            contentDescription = pin.title,
            onClick = choose,
        )
    } else {
        MarkerComposable(
            keys = arrayOf<Any>(pin.title, symbol),
            state = state,
            title = pin.title,
            contentDescription = pin.title,
            anchor = Offset(0.5f, 0.5f),
            onClick = choose,
        ) {
            PinIcon(symbol)
        }
    }
}

@Composable
private fun PinIcon(symbol: Symbol) {
    Box(
        Modifier.size(36.dp).clip(CircleShape).background(MaterialTheme.colorScheme.primary),
        contentAlignment = Alignment.Center,
    ) {
        Icon(
            painterResource(symbol.icon),
            contentDescription = null,
            modifier = Modifier.size(20.dp),
            tint = MaterialTheme.colorScheme.onPrimary,
        )
    }
}

@Composable
private fun MapStandIn(reason: String, modifier: Modifier) {
    Column(
        modifier.fillMaxSize().padding(32.dp),
        verticalArrangement = Arrangement.Center,
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Text(reason, textAlign = TextAlign.Center, style = MaterialTheme.typography.titleMedium)
    }
}
