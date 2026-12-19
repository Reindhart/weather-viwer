package com.example.mobile

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.Checkbox
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp

// Configuration screen of the "Indicadores" widget: which readings it shows (up to six, in this list's order).
@Composable
fun IndicatorPicker(initial: List<String>, onSave: (List<String>) -> Unit, onCancel: () -> Unit) {
    val p = LocalPalette.current
    var picked by remember { mutableStateOf(initial.toSet()) }
    val full = picked.size >= MAX_INDICATORS
    Column(Modifier.fillMaxSize().background(Brush.verticalGradient(p.gradient)).safeDrawingPadding().padding(20.dp)) {
        Text("Indicadores del widget", style = MaterialTheme.typography.titleLarge, color = p.fg, modifier = Modifier.semantics { heading() })
        Text(
            "Elige hasta $MAX_INDICATORS. Se muestran en este orden, cada uno con su nivel (bajo, alto…).",
            style = MaterialTheme.typography.bodyMedium, color = p.muted, modifier = Modifier.padding(top = 4.dp, bottom = 12.dp),
        )
        Column(Modifier.weight(1f).verticalScroll(rememberScrollState())) {
            INDICATORS.forEach { (id, label) ->
                val on = id in picked
                Row(
                    Modifier.fillMaxWidth()
                        .toggleable(on, enabled = on || !full, role = Role.Checkbox) { picked = if (it) picked + id else picked - id }
                        .padding(vertical = 6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Checkbox(checked = on, onCheckedChange = null, enabled = on || !full)
                    Text(label, color = if (on || !full) p.fg else p.muted, fontWeight = if (on) FontWeight.Medium else null, modifier = Modifier.padding(start = 12.dp))
                }
            }
        }
        Text("${picked.size} de $MAX_INDICATORS", style = MaterialTheme.typography.bodySmall, color = p.muted, modifier = Modifier.padding(vertical = 8.dp))
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp, Alignment.End)) {
            TextButton(onClick = onCancel) { Text("Cancelar") }
            Button(onClick = { onSave(INDICATORS.map { it.first }.filter { it in picked }) }, enabled = picked.isNotEmpty()) { Text("Guardar") }
        }
    }
}
