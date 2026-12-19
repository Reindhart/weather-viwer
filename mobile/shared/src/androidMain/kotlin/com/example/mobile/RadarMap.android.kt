package com.example.mobile

import android.content.Context
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.viewinterop.AndroidView
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import org.maplibre.android.MapLibre
import org.maplibre.android.camera.CameraPosition
import org.maplibre.android.camera.CameraUpdateFactory
import org.maplibre.android.geometry.LatLng
import org.maplibre.android.maps.MapLibreMap
import org.maplibre.android.maps.MapView
import org.maplibre.android.maps.Style
import org.maplibre.android.style.layers.CircleLayer
import org.maplibre.android.style.layers.Property
import org.maplibre.android.style.layers.PropertyFactory.circleColor
import org.maplibre.android.style.layers.PropertyFactory.circleRadius
import org.maplibre.android.style.layers.PropertyFactory.circleStrokeColor
import org.maplibre.android.style.layers.PropertyFactory.circleStrokeWidth
import org.maplibre.android.style.layers.PropertyFactory.rasterFadeDuration
import org.maplibre.android.style.layers.PropertyFactory.rasterOpacity
import org.maplibre.android.style.layers.PropertyFactory.visibility
import org.maplibre.android.style.layers.RasterLayer
import org.maplibre.android.style.sources.GeoJsonSource
import org.maplibre.android.style.sources.RasterSource
import org.maplibre.android.style.sources.TileSet
import org.maplibre.geojson.Point

@Composable
actual fun RadarMap(lat: Double, lon: Double, state: RadarState, modifier: Modifier, onBearing: (Double) -> Unit) {
    val context = LocalContext.current
    val bearingTo by rememberUpdatedState(onBearing)
    val controller = remember { RadarController(context, lat, lon) { bearingTo(it) } }
    val lifecycle = LocalLifecycleOwner.current.lifecycle
    // MapView needs the host's lifecycle forwarded by hand.
    DisposableEffect(lifecycle) {
        val observer = LifecycleEventObserver { _, e ->
            when (e) {
                Lifecycle.Event.ON_START -> controller.view.onStart()
                Lifecycle.Event.ON_RESUME -> controller.view.onResume()
                Lifecycle.Event.ON_PAUSE -> controller.view.onPause()
                Lifecycle.Event.ON_STOP -> controller.view.onStop()
                else -> Unit
            }
        }
        lifecycle.addObserver(observer)
        onDispose {
            lifecycle.removeObserver(observer)
            controller.view.onPause()
            controller.view.onStop()
            controller.view.onDestroy()
        }
    }
    AndroidView(factory = { controller.view }, modifier = modifier, update = { controller.render(state) })
}

private class RadarController(
    context: Context,
    private val lat: Double,
    private val lon: Double,
    private val onBearing: (Double) -> Unit,
) {
    val view: MapView
    private var map: MapLibreMap? = null
    private var style: Style? = null
    private var styleUrl = ""
    private var latest: RadarState? = null
    private var recentered = 0
    private var zoomedIn = 0
    private var zoomedOut = 0
    private var northed = 0

    init {
        MapLibre.getInstance(context)
        // onStart/onResume come from the lifecycle observer, which replays them when added.
        view = MapView(context).apply { onCreate(null) }
        view.getMapAsync { m ->
            m.cameraPosition = CameraPosition.Builder().target(LatLng(lat, lon)).zoom(5.5).build()
            // Two-finger rotation is on; the compass that turns it back is drawn in Compose (RadarScreen),
            // so MapLibre's own (which hides the instant north is reached) is off.
            m.uiSettings.isCompassEnabled = false
            m.uiSettings.isTiltGesturesEnabled = false
            m.addOnCameraMoveListener { onBearing(m.cameraPosition.bearing) }
            m.addOnCameraIdleListener { onBearing(m.cameraPosition.bearing) }
            map = m
            latest?.let(::render)
        }
    }

    fun render(s: RadarState) {
        latest = s
        val m = map ?: return
        if (s.recenter != recentered) {
            recentered = s.recenter
            // Close enough for streets; radar tiles overzoom past 7.
            m.animateCamera(CameraUpdateFactory.newLatLngZoom(LatLng(lat, lon), 9.0), 900)
        }
        if (s.zoomIn != zoomedIn) {
            zoomedIn = s.zoomIn
            m.animateCamera(CameraUpdateFactory.zoomIn(), 250)
        }
        if (s.zoomOut != zoomedOut) {
            zoomedOut = s.zoomOut
            m.animateCamera(CameraUpdateFactory.zoomOut(), 250)
        }
        if (s.north != northed) {
            northed = s.north
            m.animateCamera(CameraUpdateFactory.bearingTo(0.0), 500)
        }
        val url = if (s.dark) STYLE_DARK else STYLE_LIGHT
        if (url != styleUrl) {
            // A new style drops every custom layer; they are re-added once it loads.
            styleUrl = url
            style = null
            m.setStyle(Style.Builder().fromUri(url)) { st ->
                addStatic(st)
                style = st
                latest?.let(::render)
            }
            return
        }
        val st = style ?: return
        st.getLayer("satellite")?.setProperties(visibility(if (s.satellite) Property.VISIBLE else Property.NONE))
        OWM_SCALES.forEach { o -> st.getLayer(o.id)?.setProperties(visibility(if (o.id in s.owm) Property.VISIBLE else Property.NONE)) }
        val ids = s.frames.map { "radar-${it.time}" }.toSet()
        st.layers.filter { it.id.startsWith("radar-") && it.id !in ids }.forEach { st.removeLayer(it); st.removeSource(it.id) }
        s.frames.forEachIndexed { j, f ->
            val id = "radar-${f.time}"
            if (st.getSource(id) == null) {
                // 512 px images in 256-unit tiles: twice the pixels on high-density screens (the web uses 256 at ~1×).
                st.addSource(RasterSource(id, TileSet("2.2.0", radarTileUrl(s.host, f, 512)).apply { maxZoom = 7f; attribution = "RainViewer" }, 256))
                // Every frame is loaded up front and shown by opacity, so playback doesn't wait for tiles.
                st.addLayerBelow(RasterLayer(id, id).withProperties(rasterOpacity(0f), rasterFadeDuration(0f)), "me")
            }
            st.getLayer(id)?.setProperties(rasterOpacity(if (s.radar && j == s.current) 0.8f else 0f))
        }
    }

    private fun addStatic(st: Style) {
        st.addSource(RasterSource("satellite", TileSet("2.2.0", SATELLITE_TILES).apply { maxZoom = 7f; attribution = "NASA GIBS / NOAA GOES" }, 256))
        st.addLayer(RasterLayer("satellite", "satellite").withProperties(rasterOpacity(0.55f)))
        // Bottom to top: satellite, OpenWeather model layers, radar frames, the user's dot.
        OWM_SCALES.forEach { o ->
            st.addSource(RasterSource(o.id, TileSet("2.2.0", owmTileUrl(o.id)).apply { maxZoom = 12f; attribution = "OpenWeather" }, 256))
            st.addLayer(RasterLayer(o.id, o.id).withProperties(rasterOpacity(0.7f), visibility(Property.NONE)))
        }
        st.addSource(GeoJsonSource("me", Point.fromLngLat(lon, lat)))
        st.addLayer(
            CircleLayer("me", "me").withProperties(
                circleColor("#f59e0b"), circleRadius(7f), circleStrokeColor("#ffffff"), circleStrokeWidth(2f),
            ),
        )
    }
}
