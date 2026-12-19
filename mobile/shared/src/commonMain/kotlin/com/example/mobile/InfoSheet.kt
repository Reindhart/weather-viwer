package com.example.mobile

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.stateDescription
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

// Small "i" next to a measurement; opens what it means, how it's measured and what each range indicates
// (web: InfoButton.svelte). `value` is in the topic's metric unit and marks the current range.
@Composable
fun InfoButton(topic: String, value: Double?, modifier: Modifier = Modifier) {
    val t = GLOSSARY.getValue(topic)
    var open by remember { mutableStateOf(false) }
    // 32 dp visual, still a 48 dp touch target thanks to IconButton's minimum interactive size.
    IconButton(onClick = { open = true }, modifier = modifier.size(32.dp)) {
        Icon(Lucide.Info, "Qué significa: ${t.title}", Modifier.size(16.dp), tint = LocalPalette.current.muted)
    }
    if (open) InfoSheet(t, t.bandIndex(value)) { open = false }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun InfoSheet(t: Topic, now: Int, onDismiss: () -> Unit) {
    val p = LocalPalette.current
    val accent = MaterialTheme.colorScheme.primary
    ModalBottomSheet(onDismissRequest = onDismiss) {
        Column(
            Modifier.verticalScroll(rememberScrollState()).padding(horizontal = 20.dp).padding(bottom = 24.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            Text(t.title, style = MaterialTheme.typography.titleLarge, modifier = Modifier.semantics { heading() })
            Text(t.what, style = MaterialTheme.typography.bodyMedium)
            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Text("Cómo se mide", style = MaterialTheme.typography.titleSmall, color = accent, modifier = Modifier.semantics { heading() })
                Text(t.how, style = MaterialTheme.typography.bodyMedium, color = p.muted)
            }
            if (t.bands.isNotEmpty()) {
                Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    Text("Qué indica", style = MaterialTheme.typography.titleSmall, color = accent, modifier = Modifier.semantics { heading() })
                    t.bands.forEachIndexed { i, b ->
                        val shape = RoundedCornerShape(14.dp)
                        val here = i == now
                        Row(
                            Modifier.fillMaxWidth().clip(shape)
                                .then(if (here) Modifier.background(p.fg.copy(alpha = 0.06f)).border(1.dp, p.fg.copy(alpha = 0.15f), shape) else Modifier)
                                .padding(horizontal = 12.dp, vertical = 8.dp)
                                .semantics(mergeDescendants = true) { if (here) stateDescription = "Ahora" },
                        ) {
                            b.color?.let {
                                Spacer(Modifier.padding(top = 4.dp).size(12.dp).clip(CircleShape).background(Color(it)).border(1.dp, p.faint, CircleShape))
                                Spacer(Modifier.width(12.dp))
                            }
                            Column(Modifier.weight(1f)) {
                                Row(verticalAlignment = Alignment.CenterVertically) {
                                    Text(b.label, style = MaterialTheme.typography.bodyMedium, fontWeight = FontWeight.Medium)
                                    if (here) {
                                        Spacer(Modifier.width(8.dp))
                                        Text(
                                            "Ahora", fontSize = 10.sp, fontWeight = FontWeight.SemiBold, color = Color(0xFF0F172A),
                                            modifier = Modifier.clip(CircleShape).background(Color(0xFFFBBF24)).padding(horizontal = 6.dp),
                                        )
                                    }
                                    Spacer(Modifier.weight(1f))
                                    Text(b.range, style = MaterialTheme.typography.labelSmall, color = p.muted)
                                }
                                Text(b.detail, style = MaterialTheme.typography.bodySmall, color = p.muted)
                            }
                        }
                    }
                }
            }
            t.note?.let {
                HorizontalDivider(color = p.faint)
                Text(it, style = MaterialTheme.typography.bodySmall, color = p.muted)
            }
        }
    }
}
