package com.example.mobile

// Map legends, ported from web/src/lib/legend.ts. Colors are the providers' own palettes (ARGB), so they match the tiles.

data class LegendLevel(val label: String, val detail: String, val color: Long)
data class LegendScale(val id: String, val title: String, val unit: String, val stops: List<Pair<Int, Long>>)

// RainViewer "Universal Blue" (scheme 2), the only one on the free tier. mm/h from Marshall-Palmer.
val RAIN_LEVELS = listOf(
    LegendLevel("Llovizna", "10 dBZ · 0.1 mm/h", 0xFFCEC087),
    LegendLevel("Lluvia ligera", "20 dBZ · 0.5 mm/h", 0xFF00A3E0),
    LegendLevel("Lluvia moderada", "30 dBZ · 2.5 mm/h", 0xFF005588),
    LegendLevel("Lluvia fuerte", "40 dBZ · 10 mm/h", 0xFFFFAA00),
    LegendLevel("Chaparrón", "50 dBZ · 50 mm/h", 0xFFC10000),
    LegendLevel("Lluvia extrema", "55 dBZ · 100 mm/h", 0xFFFFAAFF),
    LegendLevel("Lluvia extrema (posible granizo)", "60+ dBZ · 205 mm/h", 0xFFFF77FF),
)

val SNOW_LEVELS = listOf(
    LegendLevel("Nevada ligera", "10 dBZ", 0xFFBFFFFF),
    LegendLevel("Nevada moderada", "25 dBZ", 0xFF5F9FFF),
    LegendLevel("Nevada intensa", "40 dBZ", 0xFF2F6FFF),
    LegendLevel("Nevada muy intensa", "55+ dBZ", 0xFF003FFF),
)

// OpenWeather Weather Maps 1.0 palettes (their layer docs), in the order the chips show them.
val OWM_SCALES = listOf(
    LegendScale("clouds_new", "Nubes (modelo)", "%", listOf(0 to 0x00FFFFFF, 50 to 0x80FAFAFF, 100 to 0xFFF4F4FF)),
    LegendScale(
        "temp_new", "Temperatura", "°C",
        listOf(-40 to 0xFF821692, -30 to 0xFF8257DB, -20 to 0xFF208CEC, -10 to 0xFF20C4E8, 0 to 0xFF23DDDD,
            10 to 0xFFC2FF28, 20 to 0xFFFFF028, 25 to 0xFFFFC228, 30 to 0xFFFC8014),
    ),
    // OpenWeather defines it in m/s: 1, 5, 15, 25, 50.
    LegendScale("wind_new", "Viento", "km/h", listOf(4 to 0x00FFFFFF, 18 to 0x66EECECE, 54 to 0xB3B364BC, 90 to 0xCC3F213B, 180 to 0xE6744CAC)),
    LegendScale(
        "pressure_new", "Presión", "hPa",
        listOf(940 to 0xFF0073FF, 960 to 0xFF00AAFF, 980 to 0xFF4BD0D6, 1000 to 0xFF8DE7C7, 1010 to 0xFFB0F720,
            1020 to 0xFFF0B800, 1040 to 0xFFFB5515, 1060 to 0xFFF3363B, 1080 to 0xFFC60000),
    ),
)
