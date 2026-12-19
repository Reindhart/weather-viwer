//! What each gauge and condition means, for the "i" sheets. Pure data, ported 1:1 from
//! web/src/lib/glossary.ts and mobile Glossary.kt: keep the three in step.
//! Ranges and colors match the gauges: UV 3/6/8/11, feels-like 10/30 °C.

pub struct Band {
    pub up_to: Option<f64>, // exclusive upper limit in the topic's unit; None = no limit
    pub range: &'static str,
    pub label: &'static str,
    pub detail: &'static str,
    pub color: Option<u32>,
}

pub struct Topic {
    pub title: &'static str,
    pub what: &'static str,
    pub how: &'static str,
    pub bands: &'static [Band],
    pub note: Option<&'static str>,
}

impl Topic {
    /// Index of the band holding `value`, or None without a value or bands.
    pub fn band_index(&self, value: Option<f64>) -> Option<usize> {
        let v = value.filter(|v| v.is_finite())?;
        if self.bands.is_empty() {
            return None;
        }
        Some(
            self.bands
                .iter()
                .position(|b| b.up_to.is_some_and(|u| v < u))
                .unwrap_or(self.bands.len() - 1),
        )
    }
}

const fn b(
    up_to: Option<f64>,
    range: &'static str,
    label: &'static str,
    detail: &'static str,
    color: Option<u32>,
) -> Band {
    Band {
        up_to,
        range,
        label,
        detail,
        color,
    }
}

pub fn topic(id: &str) -> &'static Topic {
    match id {
        "uv" => &UV,
        "humidity" => &HUMIDITY,
        "feels" => &FEELS,
        "wind" => &WIND,
        "sun" => &SUN,
        "pressure" => &PRESSURE,
        "clouds" => &CLOUDS,
        "visibility" => &VISIBILITY,
        "precipitation" => &PRECIPITATION,
        "dew" => &DEW,
        "aqi" => &AQI,
        _ => unreachable!("unknown glossary topic {id}"),
    }
}

static UV: Topic = Topic {
    title: "Índice UV",
    what: "Intensidad de la radiación ultravioleta del sol que llega al suelo. Es la que quema la piel y daña los ojos, también en días nublados.",
    how: "Escala de la OMS, calculada con la altura del sol, el ozono y las nubes. Se muestra el valor previsto para la hora actual.",
    bands: &[
        b(
            Some(3.0),
            "0–2",
            "Bajo",
            "Sin protección especial; lentes de sol si hay mucho brillo.",
            Some(0x4ADE80),
        ),
        b(
            Some(6.0),
            "3–5",
            "Moderado",
            "Sombra al mediodía, sombrero, lentes y protector solar FPS 30+.",
            Some(0xFACC15),
        ),
        b(
            Some(8.0),
            "6–7",
            "Alto",
            "Evita el sol de 11 a 16 h; protector cada 2 horas y ropa que cubra.",
            Some(0xFB923C),
        ),
        b(
            Some(11.0),
            "8–10",
            "Muy alto",
            "La piel sin protección se quema en minutos; quédate a la sombra al mediodía.",
            Some(0xF87171),
        ),
        b(
            None,
            "11+",
            "Extremo",
            "Evita salir al sol; protección completa aunque sea poco tiempo.",
            Some(0xC084FC),
        ),
    ],
    note: None,
};

static HUMIDITY: Topic = Topic {
    title: "Humedad",
    what: "Humedad relativa: cuánta agua hay en el aire comparada con lo máximo que podría contener a esa temperatura.",
    how: "Se mide con higrómetros. Al 100 % el aire está saturado y se forman niebla, rocío o lluvia.",
    bands: &[
        b(
            Some(30.0),
            "Menos de 30 %",
            "Seco",
            "Piel y garganta resecas; más electricidad estática.",
            None,
        ),
        b(
            Some(60.0),
            "30–60 %",
            "Cómodo",
            "El rango más agradable para la mayoría.",
            None,
        ),
        b(
            Some(80.0),
            "60–80 %",
            "Húmedo",
            "Con calor se siente pegajoso; la ropa tarda en secar.",
            None,
        ),
        b(
            None,
            "Más de 80 %",
            "Muy húmedo",
            "Bochorno con calor; niebla o rocío probables al enfriar.",
            None,
        ),
    ],
    note: Some("Debajo aparece el punto de rocío, que indica mejor cuánta humedad se siente."),
};

static FEELS: Topic = Topic {
    title: "Sensación real",
    what: "La temperatura que percibe tu cuerpo: combina la temperatura del aire con el viento, la humedad y el sol.",
    how: "Se calcula como temperatura aparente a partir de temperatura, humedad, viento y radiación. Con viento y frío se siente menos; con humedad y calor, más.",
    bands: &[
        b(
            Some(10.0),
            "Menos de 10 °C",
            "Frío",
            "Abrígate; el viento hace que el frío se sienta más.",
            Some(0x60A5FA),
        ),
        b(
            Some(30.0),
            "10–30 °C",
            "Agradable",
            "Cómodo para estar al aire libre con ropa ligera.",
            Some(0x4ADE80),
        ),
        b(
            None,
            "Más de 30 °C",
            "Calor",
            "Hidrátate y busca sombra; arriba de 40 °C hay riesgo de golpe de calor.",
            Some(0xF87171),
        ),
    ],
    note: None,
};

static WIND: Topic = Topic {
    title: "Viento",
    what: "Velocidad media del viento a 10 m de altura y la dirección de donde viene. La flecha apunta hacia donde sopla.",
    how: "Se mide con anemómetro y veleta. Las rachas son los golpes más fuertes, de pocos segundos.",
    bands: &[
        b(
            Some(12.0),
            "Menos de 12 km/h",
            "Calma o brisa",
            "Apenas se siente; se mueven las hojas.",
            None,
        ),
        b(
            Some(29.0),
            "12–28 km/h",
            "Moderado",
            "Mueve ramas pequeñas y levanta polvo.",
            None,
        ),
        b(
            Some(50.0),
            "29–49 km/h",
            "Fuerte",
            "Cuesta usar el paraguas; se mueven ramas grandes.",
            None,
        ),
        b(
            Some(75.0),
            "50–74 km/h",
            "Muy fuerte",
            "Difícil caminar contra el viento; posibles daños menores.",
            None,
        ),
        b(
            None,
            "75 km/h o más",
            "Temporal",
            "Caen ramas y árboles; mejor no salir.",
            None,
        ),
    ],
    note: None,
};

static SUN: Topic = Topic {
    title: "Sol",
    what: "El recorrido del sol hoy, del amanecer al atardecer, en tu ubicación.",
    how: "Se calcula con la posición astronómica del sol. El amanecer es cuando su borde superior asoma por el horizonte.",
    bands: &[],
    note: Some(
        "El punto amarillo marca dónde va el sol ahora; de noche el arco queda punteado y se muestra el próximo amanecer.",
    ),
};

static PRESSURE: Topic = Topic {
    title: "Presión",
    what: "El peso del aire sobre ti, ajustado al nivel del mar para poder comparar lugares a distinta altura.",
    how: "Se mide con barómetro, en hectopascales (hPa). Lo normal ronda los 1013 hPa.",
    bands: &[
        b(
            Some(1000.0),
            "Menos de 1000 hPa",
            "Baja",
            "Nubes, lluvia y viento; si baja rápido, posible tormenta.",
            None,
        ),
        b(
            Some(1025.0),
            "1000–1025 hPa",
            "Normal",
            "El tiempo depende de otros factores.",
            None,
        ),
        b(
            None,
            "Más de 1025 hPa",
            "Alta",
            "Tiempo estable y cielo despejado; mañanas frías en invierno.",
            None,
        ),
    ],
    note: Some(
        "La tendencia compara con dentro de 3 horas: si baja, el tiempo suele empeorar; si sube, mejorar.",
    ),
};

static CLOUDS: Topic = Topic {
    title: "Nubosidad",
    what: "Qué parte del cielo está cubierta por nubes.",
    how: "Se estima con satélites y modelos. Los observadores la cuentan en octavos de cielo (octas).",
    bands: &[
        b(
            Some(20.0),
            "0–20 %",
            "Despejado",
            "Sol pleno de día; noches más frías.",
            None,
        ),
        b(
            Some(50.0),
            "20–50 %",
            "Parcialmente nublado",
            "Ratos de sol entre nubes.",
            None,
        ),
        b(
            Some(85.0),
            "50–85 %",
            "Mayormente nublado",
            "Sol ocasional; el día se siente más fresco.",
            None,
        ),
        b(
            None,
            "85–100 %",
            "Cubierto",
            "Cielo gris; la temperatura cambia poco entre el día y la noche.",
            None,
        ),
    ],
    note: None,
};

static VISIBILITY: Topic = Topic {
    title: "Visibilidad",
    what: "La distancia máxima a la que se distingue un objeto a simple vista.",
    how: "Se mide con sensores que detectan cuánto dispersan la luz la niebla, la lluvia, el polvo o el humo.",
    bands: &[
        b(
            Some(1.0),
            "Menos de 1 km",
            "Niebla",
            "Maneja despacio y con luces bajas.",
            None,
        ),
        b(
            Some(4.0),
            "1–4 km",
            "Neblina o bruma",
            "Precaución en carretera.",
            None,
        ),
        b(
            Some(10.0),
            "4–10 km",
            "Moderada",
            "Algo de humedad, polvo o contaminación.",
            None,
        ),
        b(None, "Más de 10 km", "Buena", "Aire limpio y seco.", None),
    ],
    note: None,
};

static PRECIPITATION: Topic = Topic {
    title: "Precipitación",
    what: "El agua que cae como lluvia, llovizna, nieve o granizo, medida como la altura que alcanzaría sobre un suelo plano.",
    how: "Se mide con pluviómetros: 1 mm equivale a 1 litro de agua por metro cuadrado. En «Ahora» es lo que cayó en los últimos 15 minutos; por horas y por días, lo que se espera en ese periodo.",
    bands: &[
        b(
            Some(0.5),
            "Menos de 0.5 mm",
            "Llovizna o nada",
            "Apenas moja el suelo.",
            None,
        ),
        b(
            Some(2.5),
            "0.5–2.5 mm",
            "Ligera",
            "Moja sin dejar charcos grandes.",
            None,
        ),
        b(
            Some(10.0),
            "2.5–10 mm",
            "Moderada",
            "Se forman charcos; necesitas paraguas.",
            None,
        ),
        b(
            Some(50.0),
            "10–50 mm",
            "Fuerte",
            "Poca visibilidad y calles encharcadas.",
            None,
        ),
        b(
            None,
            "50 mm o más",
            "Torrencial",
            "Riesgo de inundaciones repentinas.",
            None,
        ),
    ],
    note: None,
};

static DEW: Topic = Topic {
    title: "Punto de rocío",
    what: "La temperatura a la que el aire tendría que enfriarse para saturarse. Indica cuánta humedad hay de verdad, mejor que la humedad relativa.",
    how: "Se calcula con la temperatura y la humedad relativa. Si el aire se enfría hasta ese valor se forma rocío, escarcha o niebla.",
    bands: &[
        b(
            Some(10.0),
            "Menos de 10 °C",
            "Seco",
            "Aire seco y fresco.",
            None,
        ),
        b(
            Some(16.0),
            "10–16 °C",
            "Cómodo",
            "Agradable para la mayoría.",
            None,
        ),
        b(
            Some(20.0),
            "16–20 °C",
            "Algo húmedo",
            "Empieza a sentirse pegajoso.",
            None,
        ),
        b(
            Some(24.0),
            "20–24 °C",
            "Húmedo",
            "Bochorno; cuesta refrescarse.",
            None,
        ),
        b(
            None,
            "24 °C o más",
            "Opresivo",
            "Muy incómodo: el sudor casi no se evapora.",
            None,
        ),
    ],
    note: None,
};

static AQI: Topic = Topic {
    title: "Calidad del aire",
    what: "El índice de calidad del aire (ICA) de EE. UU. resume en un número qué tan contaminado está el aire y qué riesgo implica para la salud.",
    how: "Se calcula con las concentraciones de partículas finas (PM2.5 y PM10), ozono, dióxido de nitrógeno y otros gases; manda el contaminante que esté peor. Datos del modelo europeo CAMS vía Open-Meteo.",
    bands: &[
        b(
            Some(51.0),
            "0–50",
            "Bueno",
            "Aire limpio; disfruta las actividades al aire libre.",
            Some(0x4ADE80),
        ),
        b(
            Some(101.0),
            "51–100",
            "Moderado",
            "Aceptable; personas muy sensibles podrían notar molestias.",
            Some(0xFACC15),
        ),
        b(
            Some(151.0),
            "101–150",
            "Dañino para grupos sensibles",
            "Niños, mayores y personas con asma o del corazón deben reducir el esfuerzo al aire libre.",
            Some(0xFB923C),
        ),
        b(
            Some(201.0),
            "151–200",
            "Dañino",
            "Cualquiera puede sentir efectos; limita el ejercicio al aire libre.",
            Some(0xF87171),
        ),
        b(
            Some(301.0),
            "201–300",
            "Muy dañino",
            "Alerta de salud: evita salir y cierra ventanas.",
            Some(0xC084FC),
        ),
        b(
            None,
            "Más de 300",
            "Peligroso",
            "Emergencia: permanece en interiores.",
            Some(0x9F1239),
        ),
    ],
    note: Some(
        "PM2.5 son partículas de menos de 2.5 micras, tan finas que llegan a los pulmones; µg/m³ son microgramos por metro cúbico de aire.",
    ),
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn band_index_matches_gauge_thresholds() {
        let uv = topic("uv");
        // Same cut points as uv_label: <3 Bajo, <6 Moderado, <8 Alto, <11 Muy alto, else Extremo.
        let got: Vec<_> = [0.0, 2.9, 3.0, 7.9, 10.9, 11.0, 15.0]
            .map(|v| uv.band_index(Some(v)).unwrap())
            .to_vec();
        assert_eq!(got, [0, 0, 1, 2, 3, 4, 4]);
        assert_eq!(uv.band_index(None), None);
        assert_eq!(topic("sun").band_index(Some(5.0)), None);
        assert_eq!(topic("dew").band_index(Some(12.0)), Some(1));
    }
}
