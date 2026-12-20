// Shape of GET /api/weather: Open-Meteo's JSON as the backend relays it (only the fields the page reads).
type Wind = {
	wind_speed_10m: number;
	wind_gusts_10m: number;
	wind_direction_10m: number;
};
type Series<T> = { [K in keyof T]: T[K][] };

type Now = Wind & {
	time: string;
	temperature_2m: number;
	apparent_temperature: number;
	relative_humidity_2m: number;
	dew_point_2m: number;
	precipitation: number;
	weather_code: number;
	is_day: number;
	cloud_cover: number;
	visibility: number; // m
	pressure_msl: number;
	uv_index: number;
};

type Hour = Omit<Now, 'time' | 'cloud_cover'> & { precipitation_probability: number };

type Day = {
	weather_code: number;
	temperature_2m_max: number;
	temperature_2m_min: number;
	precipitation_probability_max: number;
	precipitation_sum: number;
	relative_humidity_2m_mean: number;
	wind_speed_10m_max: number;
	wind_gusts_10m_max: number;
	wind_direction_10m_dominant: number;
	uv_index_max: number;
	sunrise: string;
	sunset: string;
};

export type Forecast = {
	timezone: string;
	current: Now;
	hourly: Series<Hour> & { time: string[] };
	daily: Series<Day> & { time: string[] };
	minutely_15: { time: string[]; precipitation: number[] };
};

export type WeatherResponse = {
	place?: string;
	forecast: Forecast;
	air_quality: {
		current: {
			us_aqi: number;
			pm2_5: number;
			pm10: number;
			ozone: number;
			nitrogen_dioxide: number;
		};
	} | null;
};
