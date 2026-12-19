// What each gauge and condition means, for the "i" sheets. Pure data, ported 1:1 to
// mobile/shared/.../Glossary.kt and desktop/src/glossary.rs: keep the three in step.
// Ranges and colors match the gauges (Gauges.svelte): UV 3/6/8/11, feels-like 10/30 °C.

export type Band = {
	upTo: number | null; // exclusive upper limit in the topic's unit; null = no limit
	range: string;
	label: string;
	detail: string;
	color?: string;
};
export type Topic = { title: string; what: string; how: string; bands: Band[]; note?: string };
export type TopicId =
	| 'uv'
	| 'humidity'
	| 'feels'
	| 'wind'
	| 'sun'
	| 'pressure'
	| 'clouds'
	| 'visibility'
	| 'precipitation'
	| 'dew'
	| 'aqi';

export const GLOSSARY: Record<TopicId, Topic> = {
	uv: {
		title: 'Índice UV',
		what: 'Intensidad de la radiación ultravioleta del sol que llega al suelo. Es la que quema la piel y daña los ojos, también en días nublados.',
		how: 'Escala de la OMS, calculada con la altura del sol, el ozono y las nubes. Se muestra el valor previsto para la hora actual.',
		bands: [
			{
				upTo: 3,
				range: '0–2',
				label: 'Bajo',
				color: '#4ade80',
				detail: 'Sin protección especial; lentes de sol si hay mucho brillo.'
			},
			{
				upTo: 6,
				range: '3–5',
				label: 'Moderado',
				color: '#facc15',
				detail: 'Sombra al mediodía, sombrero, lentes y protector solar FPS 30+.'
			},
			{
				upTo: 8,
				range: '6–7',
				label: 'Alto',
				color: '#fb923c',
				detail: 'Evita el sol de 11 a 16 h; protector cada 2 horas y ropa que cubra.'
			},
			{
				upTo: 11,
				range: '8–10',
				label: 'Muy alto',
				color: '#f87171',
				detail: 'La piel sin protección se quema en minutos; quédate a la sombra al mediodía.'
			},
			{
				upTo: null,
				range: '11+',
				label: 'Extremo',
				color: '#c084fc',
				detail: 'Evita salir al sol; protección completa aunque sea poco tiempo.'
			}
		]
	},
	humidity: {
		title: 'Humedad',
		what: 'Humedad relativa: cuánta agua hay en el aire comparada con lo máximo que podría contener a esa temperatura.',
		how: 'Se mide con higrómetros. Al 100 % el aire está saturado y se forman niebla, rocío o lluvia.',
		bands: [
			{
				upTo: 30,
				range: 'Menos de 30 %',
				label: 'Seco',
				detail: 'Piel y garganta resecas; más electricidad estática.'
			},
			{
				upTo: 60,
				range: '30–60 %',
				label: 'Cómodo',
				detail: 'El rango más agradable para la mayoría.'
			},
			{
				upTo: 80,
				range: '60–80 %',
				label: 'Húmedo',
				detail: 'Con calor se siente pegajoso; la ropa tarda en secar.'
			},
			{
				upTo: null,
				range: 'Más de 80 %',
				label: 'Muy húmedo',
				detail: 'Bochorno con calor; niebla o rocío probables al enfriar.'
			}
		],
		note: 'Debajo aparece el punto de rocío, que indica mejor cuánta humedad se siente.'
	},
	feels: {
		title: 'Sensación real',
		what: 'La temperatura que percibe tu cuerpo: combina la temperatura del aire con el viento, la humedad y el sol.',
		how: 'Se calcula como temperatura aparente a partir de temperatura, humedad, viento y radiación. Con viento y frío se siente menos; con humedad y calor, más.',
		bands: [
			{
				upTo: 10,
				range: 'Menos de 10 °C',
				label: 'Frío',
				color: '#60a5fa',
				detail: 'Abrígate; el viento hace que el frío se sienta más.'
			},
			{
				upTo: 30,
				range: '10–30 °C',
				label: 'Agradable',
				color: '#4ade80',
				detail: 'Cómodo para estar al aire libre con ropa ligera.'
			},
			{
				upTo: null,
				range: 'Más de 30 °C',
				label: 'Calor',
				color: '#f87171',
				detail: 'Hidrátate y busca sombra; arriba de 40 °C hay riesgo de golpe de calor.'
			}
		]
	},
	wind: {
		title: 'Viento',
		what: 'Velocidad media del viento a 10 m de altura y la dirección de donde viene. La flecha apunta hacia donde sopla.',
		how: 'Se mide con anemómetro y veleta. Las rachas son los golpes más fuertes, de pocos segundos.',
		bands: [
			{
				upTo: 12,
				range: 'Menos de 12 km/h',
				label: 'Calma o brisa',
				detail: 'Apenas se siente; se mueven las hojas.'
			},
			{
				upTo: 29,
				range: '12–28 km/h',
				label: 'Moderado',
				detail: 'Mueve ramas pequeñas y levanta polvo.'
			},
			{
				upTo: 50,
				range: '29–49 km/h',
				label: 'Fuerte',
				detail: 'Cuesta usar el paraguas; se mueven ramas grandes.'
			},
			{
				upTo: 75,
				range: '50–74 km/h',
				label: 'Muy fuerte',
				detail: 'Difícil caminar contra el viento; posibles daños menores.'
			},
			{
				upTo: null,
				range: '75 km/h o más',
				label: 'Temporal',
				detail: 'Caen ramas y árboles; mejor no salir.'
			}
		]
	},
	sun: {
		title: 'Sol',
		what: 'El recorrido del sol hoy, del amanecer al atardecer, en tu ubicación.',
		how: 'Se calcula con la posición astronómica del sol. El amanecer es cuando su borde superior asoma por el horizonte.',
		bands: [],
		note: 'El punto amarillo marca dónde va el sol ahora; de noche el arco queda punteado y se muestra el próximo amanecer.'
	},
	pressure: {
		title: 'Presión',
		what: 'El peso del aire sobre ti, ajustado al nivel del mar para poder comparar lugares a distinta altura.',
		how: 'Se mide con barómetro, en hectopascales (hPa). Lo normal ronda los 1013 hPa.',
		bands: [
			{
				upTo: 1000,
				range: 'Menos de 1000 hPa',
				label: 'Baja',
				detail: 'Nubes, lluvia y viento; si baja rápido, posible tormenta.'
			},
			{
				upTo: 1025,
				range: '1000–1025 hPa',
				label: 'Normal',
				detail: 'El tiempo depende de otros factores.'
			},
			{
				upTo: null,
				range: 'Más de 1025 hPa',
				label: 'Alta',
				detail: 'Tiempo estable y cielo despejado; mañanas frías en invierno.'
			}
		],
		note: 'La tendencia compara con dentro de 3 horas: si baja, el tiempo suele empeorar; si sube, mejorar.'
	},
	clouds: {
		title: 'Nubosidad',
		what: 'Qué parte del cielo está cubierta por nubes.',
		how: 'Se estima con satélites y modelos. Los observadores la cuentan en octavos de cielo (octas).',
		bands: [
			{
				upTo: 20,
				range: '0–20 %',
				label: 'Despejado',
				detail: 'Sol pleno de día; noches más frías.'
			},
			{
				upTo: 50,
				range: '20–50 %',
				label: 'Parcialmente nublado',
				detail: 'Ratos de sol entre nubes.'
			},
			{
				upTo: 85,
				range: '50–85 %',
				label: 'Mayormente nublado',
				detail: 'Sol ocasional; el día se siente más fresco.'
			},
			{
				upTo: null,
				range: '85–100 %',
				label: 'Cubierto',
				detail: 'Cielo gris; la temperatura cambia poco entre el día y la noche.'
			}
		]
	},
	visibility: {
		title: 'Visibilidad',
		what: 'La distancia máxima a la que se distingue un objeto a simple vista.',
		how: 'Se mide con sensores que detectan cuánto dispersan la luz la niebla, la lluvia, el polvo o el humo.',
		bands: [
			{
				upTo: 1,
				range: 'Menos de 1 km',
				label: 'Niebla',
				detail: 'Maneja despacio y con luces bajas.'
			},
			{ upTo: 4, range: '1–4 km', label: 'Neblina o bruma', detail: 'Precaución en carretera.' },
			{
				upTo: 10,
				range: '4–10 km',
				label: 'Moderada',
				detail: 'Algo de humedad, polvo o contaminación.'
			},
			{ upTo: null, range: 'Más de 10 km', label: 'Buena', detail: 'Aire limpio y seco.' }
		]
	},
	precipitation: {
		title: 'Precipitación',
		what: 'El agua que cae como lluvia, llovizna, nieve o granizo, medida como la altura que alcanzaría sobre un suelo plano.',
		how: 'Se mide con pluviómetros: 1 mm equivale a 1 litro de agua por metro cuadrado. En «Ahora» es lo que cayó en los últimos 15 minutos; por horas y por días, lo que se espera en ese periodo.',
		bands: [
			{
				upTo: 0.5,
				range: 'Menos de 0.5 mm',
				label: 'Llovizna o nada',
				detail: 'Apenas moja el suelo.'
			},
			{
				upTo: 2.5,
				range: '0.5–2.5 mm',
				label: 'Ligera',
				detail: 'Moja sin dejar charcos grandes.'
			},
			{
				upTo: 10,
				range: '2.5–10 mm',
				label: 'Moderada',
				detail: 'Se forman charcos; necesitas paraguas.'
			},
			{
				upTo: 50,
				range: '10–50 mm',
				label: 'Fuerte',
				detail: 'Poca visibilidad y calles encharcadas.'
			},
			{
				upTo: null,
				range: '50 mm o más',
				label: 'Torrencial',
				detail: 'Riesgo de inundaciones repentinas.'
			}
		]
	},
	dew: {
		title: 'Punto de rocío',
		what: 'La temperatura a la que el aire tendría que enfriarse para saturarse. Indica cuánta humedad hay de verdad, mejor que la humedad relativa.',
		how: 'Se calcula con la temperatura y la humedad relativa. Si el aire se enfría hasta ese valor se forma rocío, escarcha o niebla.',
		bands: [
			{ upTo: 10, range: 'Menos de 10 °C', label: 'Seco', detail: 'Aire seco y fresco.' },
			{ upTo: 16, range: '10–16 °C', label: 'Cómodo', detail: 'Agradable para la mayoría.' },
			{ upTo: 20, range: '16–20 °C', label: 'Algo húmedo', detail: 'Empieza a sentirse pegajoso.' },
			{ upTo: 24, range: '20–24 °C', label: 'Húmedo', detail: 'Bochorno; cuesta refrescarse.' },
			{
				upTo: null,
				range: '24 °C o más',
				label: 'Opresivo',
				detail: 'Muy incómodo: el sudor casi no se evapora.'
			}
		]
	},
	aqi: {
		title: 'Calidad del aire',
		what: 'El índice de calidad del aire (ICA) de EE. UU. resume en un número qué tan contaminado está el aire y qué riesgo implica para la salud.',
		how: 'Se calcula con las concentraciones de partículas finas (PM2.5 y PM10), ozono, dióxido de nitrógeno y otros gases; manda el contaminante que esté peor. Datos del modelo europeo CAMS vía Open-Meteo.',
		bands: [
			{
				upTo: 51,
				range: '0–50',
				label: 'Bueno',
				color: '#4ade80',
				detail: 'Aire limpio; disfruta las actividades al aire libre.'
			},
			{
				upTo: 101,
				range: '51–100',
				label: 'Moderado',
				color: '#facc15',
				detail: 'Aceptable; personas muy sensibles podrían notar molestias.'
			},
			{
				upTo: 151,
				range: '101–150',
				label: 'Dañino para grupos sensibles',
				color: '#fb923c',
				detail:
					'Niños, mayores y personas con asma o del corazón deben reducir el esfuerzo al aire libre.'
			},
			{
				upTo: 201,
				range: '151–200',
				label: 'Dañino',
				color: '#f87171',
				detail: 'Cualquiera puede sentir efectos; limita el ejercicio al aire libre.'
			},
			{
				upTo: 301,
				range: '201–300',
				label: 'Muy dañino',
				color: '#c084fc',
				detail: 'Alerta de salud: evita salir y cierra ventanas.'
			},
			{
				upTo: null,
				range: 'Más de 300',
				label: 'Peligroso',
				color: '#9f1239',
				detail: 'Emergencia: permanece en interiores.'
			}
		],
		note: 'PM2.5 son partículas de menos de 2.5 micras, tan finas que llegan a los pulmones; µg/m³ son microgramos por metro cúbico de aire.'
	}
};

// Index of the band holding `value`, or -1 without a value or bands.
export function bandIndex(topic: Topic, value: number | null | undefined): number {
	if (value == null || !Number.isFinite(value) || !topic.bands.length) return -1;
	const i = topic.bands.findIndex((b) => b.upTo != null && value < b.upTo);
	return i < 0 ? topic.bands.length - 1 : i;
}
