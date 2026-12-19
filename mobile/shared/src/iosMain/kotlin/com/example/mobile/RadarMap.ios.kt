package com.example.mobile

import androidx.compose.foundation.layout.Box
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier

// shortcut: no map on iOS yet; integrate MapLibre Native iOS (UIKitView) when there is a Mac to build on.
@Composable
actual fun RadarMap(lat: Double, lon: Double, state: RadarState, modifier: Modifier, onBearing: (Double) -> Unit) {
    Box(modifier, contentAlignment = Alignment.Center) { Text("El mapa de radar llegará pronto a iOS.") }
}
