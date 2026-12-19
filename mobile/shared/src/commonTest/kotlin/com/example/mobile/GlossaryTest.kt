package com.example.mobile

import kotlin.test.Test
import kotlin.test.assertEquals

class GlossaryTest {
    @Test
    fun bandIndexMatchesGaugeThresholds() {
        val uv = GLOSSARY.getValue("uv")
        // Same cut points as uvLabel: <3 Bajo, <6 Moderado, <8 Alto, <11 Muy alto, else Extremo.
        assertEquals(listOf(0, 0, 1, 2, 3, 4, 4), listOf(0.0, 2.9, 3.0, 7.9, 10.9, 11.0, 15.0).map { uv.bandIndex(it) })
        assertEquals(listOf("Bajo", "Moderado", "Alto", "Muy alto", "Extremo"), listOf(1.0, 4.0, 7.0, 9.0, 12.0).map { uv.bands[uv.bandIndex(it)].label })
        assertEquals(-1, uv.bandIndex(null))
        assertEquals(-1, GLOSSARY.getValue("sun").bandIndex(5.0))
        assertEquals(1, GLOSSARY.getValue("dew").bandIndex(12.0))
    }
}
