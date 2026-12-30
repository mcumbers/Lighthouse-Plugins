//! The weather for Lighthouse's screen, from Open-Meteo (open-meteo.com): no account or key,
//! free for non-commercial use, data under CC BY 4.0.
//!
//! The place is looked up by name once, then its weather is fetched every 15 minutes. The
//! cards themselves are in `assets/cards.html`.

mod weather;

use lighthouse_plugin::{Host, Plugin, async_trait};
use serde_json::{Value as Json, json};
use std::time::{Duration, SystemTime};
use weather::{Place, Units};

const EVERY: Duration = Duration::from_secs(15 * 60);
/// After a failure: the first wait, which doubles up to `EVERY`.
const RETRY: Duration = Duration::from_secs(30);
/// Weather older than this is taken off the screen.
const STALE: Duration = Duration::from_secs(2 * 60 * 60);
/// How often to look at the clock. Short, so waking from sleep catches up soon.
const TICK: Duration = Duration::from_secs(15);

#[derive(Default)]
struct Weather {
    task: Option<tokio::task::JoinHandle<()>>,
}

#[async_trait]
impl Plugin for Weather {
    async fn initialize(&mut self, settings: Json, host: &Host) -> anyhow::Result<()> {
        let units = Units::from_settings(&settings);
        let name = settings["place"].as_str().unwrap_or("").trim().to_string();
        if name.is_empty() {
            host.status(false, Some("Enter a place below to see its weather."));
            nothing(host, "Choose a place in Plugins");
            return Ok(());
        }
        nothing(host, "Loading\u{2026}");
        self.task = Some(tokio::spawn(keep_updated(name, units, host.clone())));
        Ok(())
    }

    async fn shutdown(&mut self, _host: &Host) {
        if let Some(task) = self.task.take() {
            task.abort();
        }
    }
}

/// Take the weather off the screen, saying why.
fn nothing(host: &Host, message: &str) {
    let mut values = weather::blank();
    values.insert("message".into(), json!(message));
    host.data(values);
}

fn since(t: SystemTime) -> Duration {
    // The clock can be set back: then it's as if no time had passed.
    SystemTime::now().duration_since(t).unwrap_or_default()
}

async fn keep_updated(name: String, units: Units, host: Host) {
    let mut place: Option<Place> = None;
    let mut last_good: Option<SystemTime> = None;
    let mut retry = RETRY;
    loop {
        let wait = match update(&name, &units, &mut place).await {
            Ok(values) => {
                let place = place.as_ref().expect("found before its weather");
                host.status(true, Some(&format!("{}. Weather data by Open-Meteo.com.", place.full_name())));
                host.data(values);
                last_good = Some(SystemTime::now());
                retry = RETRY;
                EVERY
            }
            Err(Problem::NoSuchPlace) => {
                host.status(false, Some(&format!("Couldn't find {name:?}. Try a nearby city, or add the country: Paris, France.")));
                nothing(&host, "Place not found");
                return; // until the settings change, which restarts the plugin
            }
            Err(Problem::Other(e)) => {
                eprintln!("{e:#}");
                host.status(false, Some("Couldn't get the weather from Open-Meteo. Trying again soon."));
                if last_good.is_none_or(|t| since(t) > STALE) {
                    nothing(&host, "No connection");
                }
                let wait = retry;
                retry = (retry * 2).min(EVERY);
                wait
            }
        };
        // Watch the clock rather than sleeping it all at once: timers stop while the computer
        // sleeps, and the weather should be fresh soon after it wakes.
        let from = SystemTime::now();
        while since(from) < wait {
            tokio::time::sleep(TICK).await;
        }
    }
}

enum Problem {
    NoSuchPlace,
    Other(anyhow::Error),
}

impl<E: Into<anyhow::Error>> From<E> for Problem {
    fn from(e: E) -> Self {
        Problem::Other(e.into())
    }
}

async fn update(name: &str, units: &Units, place: &mut Option<Place>) -> Result<serde_json::Map<String, Json>, Problem> {
    let client = reqwest::Client::builder().timeout(Duration::from_secs(20)).build()?;
    let place = match place {
        Some(p) => p,
        None => place.insert(weather::find(&client, name).await?.ok_or(Problem::NoSuchPlace)?),
    };
    Ok(weather::fetch(&client, place, units).await?)
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    lighthouse_plugin::run(Weather::default()).await
}
