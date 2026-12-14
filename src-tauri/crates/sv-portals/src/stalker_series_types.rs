use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum StalkerSeriesMode {
    RegularSeries,
    VodEmbeddedSeries,
    VodLazySeries,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StalkerVodEpisodeCoords {
    pub movie_id: String,
    pub season_id: String,
    pub episode_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StalkerResolvedEpisode {
    pub id: String,
    pub episode_num: i32,
    pub season_number: i32,
    pub season_key: String,
    pub title: String,
    pub custom_sid: String,
    pub season_unknown: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub original_cmd: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vod_episode: Option<StalkerVodEpisodeCoords>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub poster_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StalkerSeasonGroup {
    pub id: String,
    pub video_id: String,
    pub name: String,
    pub season_number: i32,
    pub season_key: String,
    pub episodes: Vec<StalkerResolvedEpisode>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StalkerSeriesCatalog {
    pub mode: StalkerSeriesMode,
    pub seasons: Vec<StalkerSeasonGroup>,
}

pub fn is_stalker_truthy_flag(val: Option<&Value>) -> bool {
    match val {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => {
            n.as_i64().is_some_and(|i| i != 0) || n.as_f64().is_some_and(|f| f != 0.0)
        }
        Some(Value::String(s)) => {
            let norm = s.trim().to_ascii_lowercase();
            !norm.is_empty() && norm != "0" && norm != "false"
        }
        Some(_) => false,
    }
}

pub fn is_stalker_series_item(raw: &Value) -> bool {
    if is_stalker_truthy_flag(raw.get("is_series")) {
        return true;
    }
    raw.get("series")
        .and_then(|v| v.as_array())
        .is_some_and(|a| !a.is_empty())
}

pub fn unwrap_stalker_js_data(resp: &Value) -> Option<&Value> {
    let js = resp.get("js")?;
    if let Some(obj) = js.as_object() {
        if let Some(data) = obj.get("data") {
            return Some(data);
        }
    }
    Some(js)
}

pub(crate) fn value_to_i32(val: Option<&Value>) -> Option<i32> {
    let v = val?;
    match v {
        Value::Number(n) => n.as_i64().map(|i| i as i32),
        Value::String(s) => s.trim().parse::<i32>().ok(),
        _ => None,
    }
}

pub(crate) fn value_to_usize(val: &Value) -> Option<usize> {
    match val {
        Value::Number(n) => n.as_u64().map(|u| u as usize),
        Value::String(s) => s.trim().parse::<usize>().ok(),
        _ => None,
    }
}

pub(crate) fn value_to_string(val: Option<&Value>) -> Option<String> {
    let v = val?;
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}
