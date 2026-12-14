# Viewer: a file viewer mod

A worked example for the `WebView` component. It shows one file in a tab:

- images are drawn in the tab, fitted to its width;
- Markdown is rendered (a button switches to the source), and links to other files open in another viewer tab;
- text and code open in a read-only editor;
- PDFs and HTML open in a `WebView` when the app has one (macOS), and in their usual app otherwise;
- files on another machine are fetched through herdr-core first.

## Install

```sh
cp -R examples/viewer ~/.config/herdr-app/mods/viewer
herdr-app check ~/.config/herdr-app/mods/viewer
```

The mod handles Cmd-clicks (Ctrl-clicks on Linux and Windows) on paths to images, PDFs, Markdown, text and
HTML. Herdr only attaches link handlers to a layout you own, so duplicate the shipped layout once:

```sh
herdr-app do layout.clone '{"name":"main","as":"main-viewer"}'
```

## Open a file

Cmd-click a full path in a terminal, or open a tab directly:

```sh
herdr-app do tab.new '{"name":"report.pdf","mod":"viewer","props":{"path":"/abs/path/report.pdf","machine":null}}'
```

## Telling agents about it

An agent does not know that a full path is a clickable link. `AGENT_INSTRUCTIONS.md` is a note to add to the
file your agent reads at the start of every session (for Claude Code, `~/.claude/CLAUDE.md` on each machine).
Its second half, the `herdr.show` terminal label, needs something watching for that label: the unofficial iOS
client's notifier does (https://github.com/natestone/herdr-ios), and opens the file in this mod when you are at
the Mac. Without it, use only the first half.
