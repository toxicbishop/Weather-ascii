use crate::geolocation::GeoLocation;
use crate::weather::WeatherData;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tokio::fs;

const LOCATION_CACHE_DURATION_SECS: u64 = 86400;
const WEATHER_CACHE_DURATION_SECS: u64 = 300;
const MAX_CACHE_FILE_BYTES: u64 = 1024 * 1024;

fn is_cache_fresh(now: u64, cached_at: u64, max_age_secs: u64) -> bool {
    now.checked_sub(cached_at)
        .is_some_and(|age| age < max_age_secs)
}

async fn read_cache_file(path: &std::path::Path) -> Option<String> {
    let metadata = fs::metadata(path).await.ok()?;
    if metadata.len() > MAX_CACHE_FILE_BYTES {
        return None;
    }
    fs::read_to_string(path).await.ok()
}

#[derive(Serialize, Deserialize)]
struct LocationCache {
    location: GeoLocation,
    cached_at: u64,
}

#[derive(Serialize, Deserialize)]
struct WeatherCache {
    data: WeatherData,
    cached_at: u64,
    location_key: String,
}

fn get_cache_dir() -> Option<PathBuf> {
    Some(dirs::cache_dir()?.join("weathr"))
}

fn current_timestamp() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn make_location_key(latitude: f64, longitude: f64) -> String {
    format!("{:.2},{:.2}", latitude, longitude)
}

pub async fn load_cached_location() -> Option<GeoLocation> {
    let cache_path = get_cache_dir()?.join("location.json");
    let contents = read_cache_file(&cache_path).await?;
    let cache: LocationCache = serde_json::from_str(&contents).ok()?;

    let now = current_timestamp();
    if is_cache_fresh(now, cache.cached_at, LOCATION_CACHE_DURATION_SECS) {
        Some(cache.location)
    } else {
        None
    }
}

pub fn save_location_cache(location: &GeoLocation) {
    let location = location.clone();
    tokio::spawn(async move {
        if let Some(cache_dir) = get_cache_dir() {
            let _ = fs::create_dir_all(&cache_dir).await;

            let cache = LocationCache {
                location,
                cached_at: current_timestamp(),
            };

            if let Ok(json) = serde_json::to_string(&cache) {
                let _ = fs::write(cache_dir.join("location.json"), json).await;
            }
        }
    });
}

pub async fn load_cached_weather(latitude: f64, longitude: f64) -> Option<WeatherData> {
    let cache_path = get_cache_dir()?.join("weather.json");
    let contents = read_cache_file(&cache_path).await?;
    let cache: WeatherCache = serde_json::from_str(&contents).ok()?;

    let location_key = make_location_key(latitude, longitude);
    if cache.location_key != location_key {
        return None;
    }

    let now = current_timestamp();
    if is_cache_fresh(now, cache.cached_at, WEATHER_CACHE_DURATION_SECS) {
        Some(cache.data)
    } else {
        None
    }
}

pub fn save_weather_cache(weather: &WeatherData, latitude: f64, longitude: f64) {
    let weather = weather.clone();
    tokio::spawn(async move {
        if let Some(cache_dir) = get_cache_dir() {
            let _ = fs::create_dir_all(&cache_dir).await;

            let cache = WeatherCache {
                data: weather,
                cached_at: current_timestamp(),
                location_key: make_location_key(latitude, longitude),
            };

            if let Ok(json) = serde_json::to_string(&cache) {
                let _ = fs::write(cache_dir.join("weather.json"), json).await;
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_cache_fresh_handles_future_timestamp() {
        assert!(is_cache_fresh(1000, 950, 300));
        assert!(!is_cache_fresh(1000, 700, 300));
        assert!(!is_cache_fresh(1000, 1001, 300));
        assert!(!is_cache_fresh(1000, u64::MAX, 300));
    }
}
