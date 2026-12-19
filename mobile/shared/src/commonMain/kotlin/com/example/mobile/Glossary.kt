package com.example.mobile

// What each gauge and condition means, for the "i" sheets. Pure data, ported 1:1 from
// web/src/lib/glossary.ts (and to desktop/src/glossary.rs): keep the three in step.
// Ranges and colors match the gauges: UV 3/6/8/11, feels-like 10/30 °C.
// shortcut: ranges are written in metric units even when the user picked °F/mph/inHg, translate them if anyone asks.

data class Band(val upTo: Double?, val range: String, val label: String, val detail: String, val color: Long? = null)
data class Topic(val title: String, val what: String, val how: String, val bands: List<Band>, val note: String? = null)

// Index of the band holding `value`, or -1 without a value or bands.
fun Topic.bandIndex(value: Double?): Int {
    if (value == null || value.isNaN() || bands.isEmpty()) return -1
    val i = bands.indexOfFirst { it.upTo != null && value < it.upTo }
    return if (i < 0) bands.lastIndex else i
}

val GLOSSARY: Map<String, Topic> = mapOf(
    "uv" to Topic(
        "Índice UV",
        "Intensidad de la radiación ultravioleta del sol que llega al suelo. Es la que quema la piel y daña los ojos, también en días nublados.",
        "Escala de la OMS, calculada con la altura del sol, el ozono y las nubes. Se muestra el valor previsto para la hora actual.",
        listOf(
            Band(3.0, "0–2", "Bajo", "Sin protección especial; lentes de sol si hay mucho brillo.", 0xFF4ADE80),
            Band(6.0, "3–5", "Moderado", "Sombra al mediodía, sombrero, lentes y protector solar FPS 30+.", 0xFFFACC15),
            Band(8.0, "6–7", "Alto", "Evita el sol de 11 a 16 h; protector cada 2 horas y ropa que cubra.", 0xFFFB923C),
            Band(11.0, "8–10", "Muy alto", "La piel sin protección se quema en minutos; quédate a la sombra al mediodía.", 0xFFF87171),
            Band(null, "11+", "Extremo", "Evita salir al sol; protección completa aunque sea poco tiempo.", 0xFFC084FC),
        ),
    ),
    "humidity" to Topic(
        "Humedad",
        "Humedad relativa: cuánta agua hay en el aire comparada con lo máximo que podría contener a esa temperatura.",
        "Se mide con higrómetros. Al 100 % el aire está saturado y se forman niebla, rocío o lluvia.",
        listOf(
            Band(30.0, "Menos de 30 %", "Seco", "Piel y garganta resecas; más electricidad estática."),
            Band(60.0, "30–60 %", "Cómodo", "El rango más agradable para la mayoría."),
            Band(80.0, "60–80 %", "Húmedo", "Con calor se siente pegajoso; la ropa tarda en secar."),
            Band(null, "Más de 80 %", "Muy húmedo", "Bochorno con calor; niebla o rocío probables al enfriar."),
        ),
        "Debajo aparece el punto de rocío, que indica mejor cuánta humedad se siente.",
    ),
    "feels" to Topic(
        "Sensación real",
        "La temperatura que percibe tu cuerpo: combina la temperatura del aire con el viento, la humedad y el sol.",
        "Se calcula como temperatura aparente a partir de temperatura, humedad, viento y radiación. Con viento y frío se siente menos; con humedad y calor, más.",
        listOf(
            Band(10.0, "Menos de 10 °C", "Frío", "Abrígate; el viento hace que el frío se sienta más.", 0xFF60A5FA),
            Band(30.0, "10–30 °C", "Agradable", "Cómodo para estar al aire libre con ropa ligera.", 0xFF4ADE80),
            Band(null, "Más de 30 °C", "Calor", "Hidrátate y busca sombra; arriba de 40 °C hay riesgo de golpe de calor.", 0xFFF87171),
        ),
    ),
    "wind" to Topic(
        "Viento",
        "Velocidad media del viento a 10 m de altura y la dirección de donde viene. La flecha apunta hacia donde sopla.",
        "Se mide con anemómetro y veleta. Las rachas son los golpes más fuertes, de pocos segundos.",
        listOf(
            Band(12.0, "Menos de 12 km/h", "Calma o brisa", "Apenas se siente; se mueven las hojas."),
            Band(29.0, "12–28 km/h", "Moderado", "Mueve ramas pequeñas y levanta polvo."),
            Band(50.0, "29–49 km/h", "Fuerte", "Cuesta usar el paraguas; se mueven ramas grandes."),
            Band(75.0, "50–74 km/h", "Muy fuerte", "Difícil caminar contra el viento; posibles daños menores."),
            Band(null, "75 km/h o más", "Temporal", "Caen ramas y árboles; mejor no salir."),
        ),
    ),
    "sun" to Topic(
        "Sol",
        "El recorrido del sol hoy, del amanecer al atardecer, en tu ubicación.",
        "Se calcula con la posición astronómica del sol. El amanecer es cuando su borde superior asoma por el horizonte.",
        emptyList(),
        "El punto amarillo marca dónde va el sol ahora; de noche el arco queda punteado y se muestra el próximo amanecer.",
    ),
    "pressure" to Topic(
        "Presión",
        "El peso del aire sobre ti, ajustado al nivel del mar para poder comparar lugares a distinta altura.",
        "Se mide con barómetro, en hectopascales (hPa). Lo normal ronda los 1013 hPa.",
        listOf(
            Band(1000.0, "Menos de 1000 hPa", "Baja", "Nubes, lluvia y viento; si baja rápido, posible tormenta."),
            Band(1025.0, "1000–1025 hPa", "Normal", "El tiempo depende de otros factores."),
            Band(null, "Más de 1025 hPa", "Alta", "Tiempo estable y cielo despejado; mañanas frías en invierno."),
        ),
        "La tendencia compara con dentro de 3 horas: si baja, el tiempo suele empeorar; si sube, mejorar.",
    ),
    "clouds" to Topic(
        "Nubosidad",
        "Qué parte del cielo está cubierta por nubes.",
        "Se estima con satélites y modelos. Los observadores la cuentan en octavos de cielo (octas).",
        listOf(
            Band(20.0, "0–20 %", "Despejado", "Sol pleno de día; noches más frías."),
            Band(50.0, "20–50 %", "Parcialmente nublado", "Ratos de sol entre nubes."),
            Band(85.0, "50–85 %", "Mayormente nublado", "Sol ocasional; el día se siente más fresco."),
            Band(null, "85–100 %", "Cubierto", "Cielo gris; la temperatura cambia poco entre el día y la noche."),
        ),
    ),
    "visibility" to Topic(
        "Visibilidad",
        "La distancia máxima a la que se distingue un objeto a simple vista.",
        "Se mide con sensores que detectan cuánto dispersan la luz la niebla, la lluvia, el polvo o el humo.",
        listOf(
            Band(1.0, "Menos de 1 km", "Niebla", "Maneja despacio y con luces bajas."),
            Band(4.0, "1–4 km", "Neblina o bruma", "Precaución en carretera."),
            Band(10.0, "4–10 km", "Moderada", "Algo de humedad, polvo o contaminación."),
            Band(null, "Más de 10 km", "Buena", "Aire limpio y seco."),
        ),
    ),
    "precipitation" to Topic(
        "Precipitación",
        "El agua que cae como lluvia, llovizna, nieve o granizo, medida como la altura que alcanzaría sobre un suelo plano.",
        "Se mide con pluviómetros: 1 mm equivale a 1 litro de agua por metro cuadrado. En «Ahora» es lo que cayó en los últimos 15 minutos; por horas y por días, lo que se espera en ese periodo.",
        listOf(
            Band(0.5, "Menos de 0.5 mm", "Llovizna o nada", "Apenas moja el suelo."),
            Band(2.5, "0.5–2.5 mm", "Ligera", "Moja sin dejar charcos grandes."),
            Band(10.0, "2.5–10 mm", "Moderada", "Se forman charcos; necesitas paraguas."),
            Band(50.0, "10–50 mm", "Fuerte", "Poca visibilidad y calles encharcadas."),
            Band(null, "50 mm o más", "Torrencial", "Riesgo de inundaciones repentinas."),
        ),
    ),
    "dew" to Topic(
        "Punto de rocío",
        "La temperatura a la que el aire tendría que enfriarse para saturarse. Indica cuánta humedad hay de verdad, mejor que la humedad relativa.",
        "Se calcula con la temperatura y la humedad relativa. Si el aire se enfría hasta ese valor se forma rocío, escarcha o niebla.",
        listOf(
            Band(10.0, "Menos de 10 °C", "Seco", "Aire seco y fresco."),
            Band(16.0, "10–16 °C", "Cómodo", "Agradable para la mayoría."),
            Band(20.0, "16–20 °C", "Algo húmedo", "Empieza a sentirse pegajoso."),
            Band(24.0, "20–24 °C", "Húmedo", "Bochorno; cuesta refrescarse."),
            Band(null, "24 °C o más", "Opresivo", "Muy incómodo: el sudor casi no se evapora."),
        ),
    ),
    "aqi" to Topic(
        "Calidad del aire",
        "El índice de calidad del aire (ICA) de EE. UU. resume en un número qué tan contaminado está el aire y qué riesgo implica para la salud.",
        "Se calcula con las concentraciones de partículas finas (PM2.5 y PM10), ozono, dióxido de nitrógeno y otros gases; manda el contaminante que esté peor. Datos del modelo europeo CAMS vía Open-Meteo.",
        listOf(
            Band(51.0, "0–50", "Bueno", "Aire limpio; disfruta las actividades al aire libre.", 0xFF4ADE80),
            Band(101.0, "51–100", "Moderado", "Aceptable; personas muy sensibles podrían notar molestias.", 0xFFFACC15),
            Band(151.0, "101–150", "Dañino para grupos sensibles", "Niños, mayores y personas con asma o del corazón deben reducir el esfuerzo al aire libre.", 0xFFFB923C),
            Band(201.0, "151–200", "Dañino", "Cualquiera puede sentir efectos; limita el ejercicio al aire libre.", 0xFFF87171),
            Band(301.0, "201–300", "Muy dañino", "Alerta de salud: evita salir y cierra ventanas.", 0xFFC084FC),
            Band(null, "Más de 300", "Peligroso", "Emergencia: permanece en interiores.", 0xFF9F1239),
        ),
        "PM2.5 son partículas de menos de 2.5 micras, tan finas que llegan a los pulmones; µg/m³ son microgramos por metro cúbico de aire.",
    ),
)
