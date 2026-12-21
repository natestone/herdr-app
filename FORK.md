# Herdr SU

This is a personal fork of [Herdr](https://github.com/herdrdev/herdr-app), the
desktop app for running coding agents in terminals. It is not the official
app and is not affiliated with or endorsed by the Herdr project. It installs
under its own name, "Herdr SU", so the two are never confused.

The `local` branch is what gets built. It is upstream `master` plus these
branches, each kept separate so it can be offered upstream on its own:

| Branch | What it adds |
|---|---|
| `webview` | A `WebView` element for mods (macOS), so a mod can show PDFs and HTML. |
| `fix/broken-links` | Links a program broke across lines are clickable: inside a box or beside a quote bar, mid-URL, and on other machines. |
| `feat/host-links` | `my-mac:/Users/me/plot.png` reads as one link naming the machine the file is on. |

The file viewer and the "link instructions for agents" dialog are mods, not
part of the app: see `examples/viewer/` on the `webview` branch.

## Build and install (macOS, Apple silicon)

    brew install rustup zig@0.16
    git clone -b local https://github.com/natestone/herdr-app.git
    cd herdr-app
    rustup toolchain install 1.95.0 && rustup override set 1.95.0
    git submodule update --init --depth 1
    scripts/install-fork

That builds the app and puts `Herdr SU.app` in `~/Applications`, signed for
this Mac only. There is no download: a build made on one Mac is not signed in
a way other Macs accept. A build from source never updates itself.

Herdr SU and the official Herdr share `~/.config/herdr-app`; run one at a time.
