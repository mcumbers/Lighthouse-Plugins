# Weather

Current weather and forecast cards for Lighthouse's screen, for any place in the world. There's
no account or key to set up. Needs Lighthouse 1.4.0 or later.

## Set up

1. Install **Weather** from the Plugins panel in Lighthouse's settings window.
2. In the same panel, type a **place**: a city or postal code, with the country if there are
   several (`Paris, France`). The panel shows which place it found.
3. Choose your units and save.
4. Click **Edit Screen Layout** and add a card, listed under **Weather**.

## Cards

- **Current weather:** a picture of the weather, the temperature and the conditions. The bottom
  line can be the high and low, what it feels like, the wind, or the place.
- **Forecast:** the next days or hours, as many as fit across the card.

The temperature, chance of rain, humidity, wind and so on can also go on Lighthouse's own Value
and Meter cards.

The weather updates every 15 minutes.

## Restyle it

The cards take their colours from your theme. To change more, style them in the theme's own
stylesheet: their classes start with `weather-`, such as `.weather-temp`. They're in
[`assets/cards.html`](assets/cards.html), there without the `weather-`. See
[Plugins' cards](https://github.com/mcumbers/Lighthouse/blob/main/docs/themes.md#plugins-cards).

## Where the weather comes from

[Open-Meteo.com](https://open-meteo.com/), under
[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). The numbers are rounded. The plugin
sends Open-Meteo the place you typed and its coordinates, and like any website it sees your IP
address. Its free service is for non-commercial use.

## Work on it

```
cargo test
cargo build
```

To run it in a development copy of Lighthouse, put the built program next to `plugin.json` and
start Lighthouse with this repo's plugins:

```
cp target/debug/lighthouse-weather* .
cargo run -p lighthoused --manifest-path ../../../Lighthouse/Cargo.toml -- --plugins ..
```
