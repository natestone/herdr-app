// Clicking a figure, PDF or document path in a terminal opens it in the viewer,
// including files on other machines, which Herdr has no opener for.
import { run } from "herdr";

export async function handleLink(click) {
  const { link, source } = click;
  if (link.kind !== "file") return "pass";
  let path = link.path;
  if (!path) {
    // Remote or unresolved: work it out from what was clicked and the terminal's folder.
    let raw = link.raw.replace(/^file:\/\/[^/]*/, "").replace(/(:\d+){1,2}$|#L\d+(-L?\d+)?$/, "");
    try { raw = decodeURIComponent(raw); } catch {}
    if (raw.startsWith("/") || raw.startsWith("~")) path = raw;
    else if (source.cwd) path = `${source.cwd.replace(/\/$/, "")}/${raw.replace(/^\.\//, "")}`;
    else return "pass";
  }
  run("tab.new", {
    name: path.split("/").pop(),
    space: source.space ?? undefined,
    mod: "viewer",
    props: { path, machine: source.machine ?? null, line: link.line ?? null },
  });
  return "handled";
}
