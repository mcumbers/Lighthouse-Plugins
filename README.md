# <img width="32" height="32" src="https://raw.githubusercontent.com/mcumbers/Lighthouse/main/assets/icon/app-512.png"> Lighthouse Plugins

**The official plugins for [Lighthouse](https://github.com/mcumbers/Lighthouse), the custom companion app for the BEACN Mix Create.**

Plugins teach Lighthouse new tricks. They can add actions to bind to your knobs and buttons,
cards for the screen, and live values to show on it. This is where the official ones live:
their source code, and the downloads Lighthouse installs them from.

Lighthouse keeps to the essentials out of the box, and you add only the plugins you want.

## Requirements

- **Lighthouse 1.4.0 or later** (not released yet), on Windows, macOS or Linux. Earlier
  versions can't install plugins from here.

Some plugins need extra software, or only work on some systems. Each plugin's description says
so.

## Plugins

| Plugin | What it adds | Works on |
| --- | --- | --- |
| [Weather](plugins/weather) | Current weather and forecast cards for the screen, for any place in the world. No account needed. | Windows, macOS, Linux |

The OBS Studio plugin comes with Lighthouse, so you won't find it here: its source is in the
[main repo](https://github.com/mcumbers/Lighthouse/tree/main/plugins/obs).

## Install

You don't need to download anything from this page. In Lighthouse's settings window:

1. Open the **Plugins** panel.
2. Find the plugin under **Get more plugins**, and click **Install**.
3. Fill in its settings, if it has any.
4. Bind its actions to a knob or button, or add its cards with **Edit Screen Layout**.

When a plugin has a new version, the same list offers the update. You can switch a plugin off
in the Plugins panel, so it doesn't run at all, or remove it.

## Safety

A plugin is a program that runs with your permissions, so only install ones you trust. The
plugins here are published by Lighthouse's developer. The list of them is signed, and
Lighthouse checks that signature, and every download against the list, before installing
anything.

## Write your own

A plugin can be written in any language: it's a separate program that talks to Lighthouse over
its standard input and output. You don't need this repo to make or use one, as Lighthouse also
loads plugins from a folder on your computer. The
[plugin docs](https://github.com/mcumbers/Lighthouse/blob/main/docs/plugins.md) have everything
you need, including a quick start.

## Maintaining this repo

Each plugin is a folder in `plugins/`, named after its id, with its `plugin.json`. As well as
the usual fields, the catalog uses `description`, `author`, `homepage` and `min_lighthouse`
(the oldest Lighthouse it works with).

- **Rust plugins** have a `Cargo.toml`, and are built for every platform Lighthouse runs on.
  The download holds `plugin.json`, the program that `run` names (without `.exe`), and the
  `assets` folder if there is one.
- **Script plugins** (Python, Node and so on) have no `Cargo.toml`. The whole folder is the
  download, the same for every platform. Say in the description which interpreter it needs.

To release, raise the version of each plugin that changed, commit, then push a new tag starting
with `v`, such as the date:

```
git tag v2026.12.1
git push origin main v2026.12.1
```

The [release workflow](.github/workflows/release.yml) builds every plugin, signs the catalog
and drafts a release. Lighthouse sees it once it's published. Signing needs the `UPDATE_KEY` and
`UPDATE_KEY_PASSWORD` Actions secrets, the same ones as the main repo.
