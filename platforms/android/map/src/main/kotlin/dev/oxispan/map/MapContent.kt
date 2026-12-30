package dev.oxispan.map

import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import android.util.Log
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import com.google.android.gms.common.ConnectionResult
import com.google.android.gms.common.GoogleApiAvailability
import com.google.android.gms.maps.CameraUpdateFactory
import com.google.android.gms.maps.model.LatLng
import com.google.android.gms.maps.model.LatLngBounds
import com.google.maps.android.compose.CameraPositionState
import com.google.maps.android.compose.GoogleMap
import com.google.maps.android.compose.GoogleMapComposable
import com.google.maps.android.compose.Marker
import com.google.maps.android.compose.MarkerComposable
import com.google.maps.android.compose.rememberUpdatedMarkerState
import dev.oxispan.MapProps
import dev.oxispan.Module
import dev.oxispan.PinProps
import dev.oxispan.Registry
import dev.oxispan.Symbol
import dev.oxispan.Unavailable
import dev.oxispan.ViewContent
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

/** Whether the map can be drawn here. Logs each cause of its absence once per process. */
private fun mapUnavailable(context: Context): Boolean {
    if (mapsKey(context).isNullOrBlank()) {
        if (loggedKey.compareAndSet(false, true)) {
            Log.w("Oxispan", "Map needs the app's meta-data $MAPS_KEY in its manifest")
        }
        return true
    }
    val status = GoogleApiAvailability.getInstance().isGooglePlayServicesAvailable(context)
    if (status != ConnectionResult.SUCCESS) {
        if (loggedServices.compareAndSet(false, true)) {
            Log.w("Oxispan", "Map needs Google Play services (connection status $status)")
        }
        return true
    }
    return false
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
    private val camera = CameraPositionState()
    private var fitted = false
    private var unavailable = false
    private var checked = false

    @Composable
    override fun Content(modifier: Modifier, padding: PaddingValues) {
        val context = LocalContext.current.applicationContext
        if (!checked) {
            checked = true
            unavailable = mapUnavailable(context)
        }
        if (unavailable) {
            Unavailable(stringResource(R.string.oxispan_map_unavailable), modifier = modifier.fillMaxSize().padding(padding))
            return
        }
        val title = map.description
        val pins = map.pins
        var loaded by remember { mutableStateOf(false) }
        val margin = with(LocalDensity.current) { FitMargin.roundToPx() }
        GoogleMap(
            modifier = modifier.fillMaxSize(),
            cameraPositionState = camera,
            contentDescription = title,
            contentPadding = padding,
            onMapLoaded = { loaded = true },
        ) {
            for (pin in pins) {
                key(pin.key) { PinMarker(pin) }
            }
        }
        LaunchedEffect(loaded, pins) {
            if (loaded && !fitted && pins.isNotEmpty()) {
                fitted = true
                fit(pins, margin)
            }
        }
    }

    private fun fit(pins: List<PinProps>, margin: Int) {
        if (pins.size == 1) {
            val only = pins.single()
            camera.move(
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
        camera.move(CameraUpdateFactory.newLatLngBounds(bounds, margin))
    }
}

private val FitMargin = 64.dp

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
