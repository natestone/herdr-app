# WebView for mods (macOS), with a file viewer mod as the example

## Why

Mods can draw images and render Markdown, but they cannot show a PDF or an HTML page, so a mod that previews
files has to send those to another app. Working with agents means looking at a lot of screenshots, reports and
PDFs, and leaving the window for each one is the main reason to keep a second editor open.

## What this adds

- **`WebView` component** in `gpui-base` for mods, on macOS:
  - `WebView.url(id, url)` takes an `http(s)://` URL, a `file://` URL, or an absolute path. A local file may read
    its own folder and below, so sibling scripts, styles and images load.
  - `WebView.html(id, html)` shows an HTML string.
  - One page is created per id and kept while the element stays in the tree. It reloads only when the URL or
    HTML changes, and is released when the element leaves the tree or the window closes.
  - Input that is neither a URL nor an absolute path shows an error page.
  - On Linux and Windows the element draws "WebView is only available on macOS".
- **Vendored `gpui-webview`** (`vendor/gpui-kit/crates/webview`, from gpui-kit 832cfdc0, wry 0.57), adapted to
  depend on gpui-pre directly. Recorded as WV1 in `vendor/PATCHES.md`.
- **Typings and API lock**: `api/gpui-kit.d.ts` regenerated; `api/released/` untouched.
- **`examples/viewer`**: a file viewer mod that uses it, with a link handler and a note for agents.

## How to test

Automated:

```sh
just build
cargo test --locked -p herdr-shell web_view
cargo test --locked -p herdr-app -p herdr-shell --no-fail-fast
```

By hand, on macOS:

1. `just install`, then quit and reopen Herdr.
2. Install the example mod and duplicate the layout (see `examples/viewer/README.md`).
3. Cmd-click a full path to each of: a PNG, a Markdown file, a PDF, an HTML file with a script and an image
   beside it, a text file. Each opens in its own tab; the PDF and the HTML page draw inside the tab, and the
   HTML page's script and image work.
4. Switch to another tab and back: the page comes back (reloaded).
5. Close the tab: no web view is left over the window.

## Tests

14 new tests, none needing a window or the network:

- source resolution: web URLs, `file://` URLs and their read folder, absolute paths with spaces, non-ASCII and
  `% ? # \` in names, and input that is not a place to load;
- the error page escapes what it shows;
- HTML is never mistaken for a URL;
- only a changed source navigates;
- a page is kept across frames, has one page per id, and is released with its element or its window;
- the notice drawn without a native view, and on other platforms;
- both constructors are declared in the typings; the kitchen-sink fixture uses them.

Results on macOS (Apple Silicon):

- `herdr-shell`: 755 passed, 2 failed. `herdr-app`: 724 passed, 2 failed. Integration targets all pass.
- The failures are not from this change. On the base commit (3b155aa) `a_readonly_script_editor_remains_selectable`
  fails every run, `websocket_sends_ordinary_and_custom_protocol_headers` fails in the full suite and passes
  alone, and the `files::tests` watcher tests fail in a different subset each run.
- `cargo deny check`: ok.

## Known limits

- **Stacking**: the page is a native view above all GPUI content. Popovers, dialogs and toasts cannot draw over
  it, and parents do not clip or round it.
- **Focus**: once clicked, the page holds the keyboard until a click outside it.
- **Tab switches**: when its element is not drawn the page is destroyed, and reloads on return.
- **`herdr-app shot`** does not include the page.
- **No channel from the page to the mod**: no navigation or title events, no script evaluation, no back,
  forward or zoom. The vendored crate supports these.
- **Not gated**: network capability grants are not consulted. A mod can already run programs.

## Open questions before this goes upstream

- This grows the shared mod API, which `AGENTS.md` says needs Can's go-ahead.
- Linux and Windows were not compiled here; they only get the notice. The vendored `linux.rs` and `windows.rs`
  are unpatched and unbuilt.
- `Cargo.lock` grows by about 1,060 lines, because wry's GTK, WebKitGTK and WebView2 packages are locked for
  every platform although only macOS links wry.
- Native creation, sizing and loading are checked by hand only; test windows have no native view.
