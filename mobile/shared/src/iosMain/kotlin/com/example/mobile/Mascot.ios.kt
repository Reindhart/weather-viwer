package com.example.mobile

import androidx.compose.foundation.layout.Box
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier

// shortcut: iOS shows no mascot (Art uses android.graphics); port the drawing to Compose's DrawScope when iOS is in scope.
@Composable
actual fun MascotScene(m: Mascot, modifier: Modifier) = Box(modifier)
