// The Herdr viewer: one file, shown in a tab. Opened by clicking a path in a
// terminal (link.js) or when an agent asks to show a file (the "herdr.show"
// terminal label, see the herdr-ios notifier). Props: { path, machine, line }.
//
// Images are drawn here, text and code in a read-only editor. Everything else
// (PDFs, HTML, office files) opens in its usual Mac app, since a mod has no
// PDF or web view. Files on another machine are fetched through herdr-core.
import { View, div, image } from "gpui-kit";
import * as base from "gpui-base";
const { v_flex, h_flex, Editor, EditorState, TextView } = base;
// Our build of Herdr adds a web view; the official one has none, and those files open in their Mac app.
const WebView = base.WebView ?? null;
import { exec, readTextFile, theme, settings, props, appHome, home, checking, run } from "herdr";

const IMAGES = ["png", "jpg", "jpeg", "gif", "webp", "bmp", "tif", "tiff", "svg"];
const EXTERNAL = ["pdf", "html", "htm", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "key", "pages", "numbers",
  "zip", "mp4", "mov", "mp3", "wav", "heic"];
const WEB = ["pdf", "html", "htm"];
const LANG = { ts: "js", tsx: "js", mts: "js", cts: "js", jsx: "js", mjs: "js", toml: "yaml", jsonc: "json",
  svelte: "html", vue: "html", markdown: "md", log: "txt", csv: "txt" };

// Copies a file (from this Mac or another machine) to a place on this Mac.
const FETCH = `
set -e
mkdir -p "$(dirname "$3")"
# Copies made more than a day ago are no longer on screen.
find "$HOME/.config/herdr-app/data/viewer" "$HOME/Library/Caches/herdr-viewer" -type f -mmin +1440 -delete 2>/dev/null || true
if [ -n "$1" ]; then
  HC="$HOME/.local/bin/hc"; [ -x "$HC" ] || HC=hc
  "$HC" exec --on "$1" cat "$2" > "$3"
else
  src="$2"; case "$src" in "~"/*) src="$HOME/\${src#\\~/}";; esac
  cp "$src" "$3"
fi`;

export default class Viewer extends View {
  init(_props, cx) {
    const p = props() ?? {};
    this.path = p.path ?? null;
    this.machine = p.machine ?? null;
    this.line = p.line ?? null;
    this.name = this.path ? this.path.split("/").pop() : "";
    this.ext = this.name.includes(".") ? this.name.split(".").pop().toLowerCase() : "";
    this.kind = "loading";
    this.note = null;
    if (!this.path) { this.kind = "note"; this.note = "No file to show"; return; }
    if (checking()) return;
    this.load(cx);
  }

  // A copy on this Mac, for drawing an image or handing to another app.
  async fetch(dest) {
    const r = await exec("sh", ["-c", FETCH, "sh", this.machine ?? "", this.path, dest], { timeout: 120000 });
    if (r.code !== 0) throw new Error(r.stderr.trim().split("\n").pop() || "The file could not be read");
  }

  load(cx) {
    cx.spawn(async (cx) => {
      try {
        const stamp = Date.now();
        if (IMAGES.includes(this.ext)) {
          // image() only reads from Herdr's own folder.
          const rel = `data/viewer/${stamp}.${this.ext}`;
          await this.fetch(`${appHome()}/${rel}`);
          this.local = `${appHome()}/${rel}`;
          this.picture = rel;
          // An image element has no size of its own, so measure the file (svg: let it fill the pane).
          const dims = await exec("sips", ["-g", "pixelWidth", "-g", "pixelHeight", this.local]);
          const w = /pixelWidth: (\d+)/.exec(dims.stdout), h = /pixelHeight: (\d+)/.exec(dims.stdout);
          this.pixels = w && h ? { w: Number(w[1]), h: Number(h[1]) } : null;
          this.kind = "image";
        } else if (WebView && WEB.includes(this.ext)) {
          // The web view reads straight from disk, so a file on another machine is copied here first.
          if (this.machine) {
            this.local = `${home()}/Library/Caches/herdr-viewer/${stamp}/${this.name}`;
            await this.fetch(this.local);
          } else {
            this.local = this.path.startsWith("~/") ? home() + this.path.slice(1) : this.path;
          }
          this.kind = "web";
        } else if (EXTERNAL.includes(this.ext)) {
          await this.openOutside();
        } else {
          const text = await readTextFile(this.path, { on: this.machine });
          if (text === null) throw new Error("This file does not exist, or can't be read");
          if (text.includes("\0")) { await this.openOutside(); return; }
          const t = theme();
          this.code = EditorState.new({
            language: LANG[this.ext] ?? (this.ext || "txt"), readonly: true,
            value: text.length > 400000 ? text.slice(0, 400000) + "\n… (file truncated)" : text,
            syntax: { keyword: t.ansi5, string: t.ansi2, comment: t.dim, function: t.ansi4, type: t.ansi3, number: t.ansi1, constant: t.ansi6 },
          });
          this.kind = "text";
          // Markdown reads as a document by default; the button switches to its source.
          if (this.ext === "md" || this.ext === "markdown") { this.markdown = text; this.rendered = true; }
        }
      } catch (error) {
        this.kind = "note";
        this.note = String(error?.message ?? error);
      } finally { cx.notify(); }
    });
  }

  // Hands the file to its usual Mac app (Preview for a PDF, the browser for HTML).
  async openOutside() {
    if (!this.local) {
      if (this.machine) {
        this.local = `${home()}/Library/Caches/herdr-viewer/${Date.now()}/${this.name}`;
        await this.fetch(this.local);
      } else {
        this.local = this.path.startsWith("~/") ? home() + this.path.slice(1) : this.path;
      }
    }
    const r = await exec("open", [this.local]);
    if (r.code !== 0) throw new Error(r.stderr.trim() || "No app could open this file");
    if (this.kind !== "image" && this.kind !== "text" && this.kind !== "web") {
      this.kind = "note";
      this.note = "Opened in its Mac app";
    }
  }

  // A link inside a Markdown document: another file opens in the viewer, a web address in the browser.
  follow(url) {
    if (/^(https?|mailto):/i.test(url)) { exec("open", [url]); return; }
    let target = url.replace(/^file:\/\/[^/]*/, "").split("#")[0];
    try { target = decodeURIComponent(target); } catch {}
    if (!target) return;
    if (!target.startsWith("/") && !target.startsWith("~")) {
      target = `${this.path.slice(0, this.path.lastIndexOf("/"))}/${target.replace(/^\.\//, "")}`;
    }
    run("tab.new", { name: target.split("/").pop(), mod: "viewer", props: { path: target, machine: this.machine, line: null } });
  }

  render(cx) {
    const t = theme(), s = settings();
    const where = (this.machine ? `${this.machine} · ` : "") + (this.path ?? "");
    const button = (id, label, action) => div().id(id).px(10).py(4).rounded(6).cursor_pointer()
      .text_size(12).text_color(t.muted).border_1().border_color(t.border ?? t.dim)
      .on_click((_e, cx) => { cx.spawn(async (cx) => { try { await action(); } catch (e) { this.note = String(e?.message ?? e); this.kind = "note"; } cx.notify(); }); })
      .child(label);
    // Fit the picture to the pane's width, never larger than its own pixels (halved: files are usually 2x).
    const room = Math.max(100, (this.size?.width ?? 800) - 24);
    const px = this.pixels ?? { w: room, h: room * 0.75 };
    const shownW = Math.min(room, Math.max(px.w / 2, Math.min(px.w, room)));
    const shownH = shownW * px.h / px.w;
    const body = this.kind === "web"
      ? div().id("viewer-web").flex_1().min_h(0).child(WebView.url("viewer-page", this.local))
      : this.kind === "image"
      ? div().id("viewer-image").flex_1().min_h(0).overflow_y_scrollbar().p(12)
          .child(image(this.picture).w(shownW).h(shownH).flex_none())
      : this.kind === "text"
        ? (this.markdown != null && this.rendered
          ? div().id("viewer-doc").flex_1().min_h(0).overflow_y_scrollbar().px(28).py(20)
              .child(div().max_w(860).text_size(14).text_color(t.foreground)
                .child(TextView.markdown("viewer-md", this.markdown).selectable(true).on_link_click((url) => this.follow(url))))
          : Editor.new(this.code).font_family(s.font ?? "monospace").text_size(13).flex_1().min_h(0))
        : div().p(16).text_color(t.dim).child(this.kind === "loading" ? "Loading…" : this.note ?? "");
    return v_flex().id("viewer-root").size_full().bg(t.background)
      .on_size_change((size, cx) => { this.size = size; cx.notify(); })
      .child(h_flex().flex_none().items_center().gap(10).px(12).py(8).border_b_1().border_color(t.border ?? t.dim)
        .child(div().font_semibold().text_size(13).text_color(t.foreground).child(this.name))
        .child(div().flex_1().min_w(0).truncate().text_size(12).text_color(t.dim).child(where))
        .when(this.markdown != null, (el) => el.child(button("viewer-source", this.rendered ? "Source" : "Rendered", async () => { this.rendered = !this.rendered; })))
        .when(Boolean(this.path), (el) => el.child(button("viewer-open", "Open in Mac app", () => this.openOutside()))))
      .child(body);
  }
}
