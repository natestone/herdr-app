use super::*;
use gpui::{
    Context, Entity, IntoElement, Render, TestAppContext, VisualTestContext,
};
use std::ops::Deref as _;

fn url(text: &str) -> WebViewSource {
    WebViewSource::Url(text.into())
}

fn html(text: &str) -> WebViewSource {
    WebViewSource::Html(text.into())
}

fn file(url: &str, folder: &str) -> Option<Load> {
    Some(Load::File {
        url: url.into(),
        folder: folder.into(),
    })
}

#[test]
fn web_urls_load_as_given() {
    for (source, loaded) in [
        ("https://example.com/docs?page=2#top", "https://example.com/docs?page=2#top"),
        ("http://localhost:8080/", "http://localhost:8080/"),
        // A bare host gets the path every URL has.
        ("https://example.com", "https://example.com/"),
        ("  https://example.com/a  ", "https://example.com/a"),
        ("https://example.com/a b", "https://example.com/a%20b"),
        ("about:blank", "about:blank"),
    ] {
        assert_eq!(resolve(source), Some(Load::Url(loaded.into())), "{source:?}");
    }
}

#[test]
fn file_urls_may_read_the_folder_they_are_in() {
    assert_eq!(
        resolve("file:///Users/me/out/report.pdf"),
        file("file:///Users/me/out/report.pdf", "file:///Users/me/out/"),
    );
    // A page position or query is part of what loads, not of the folder.
    assert_eq!(
        resolve("file:///Users/me/out/report.pdf?v=2#page=3"),
        file("file:///Users/me/out/report.pdf?v=2#page=3", "file:///Users/me/out/"),
    );
    assert_eq!(
        resolve("file:///tmp/a%20b/index.html"),
        file("file:///tmp/a%20b/index.html", "file:///tmp/a%20b/"),
    );
    // A folder is its own read scope; the root has none above it.
    assert_eq!(resolve("file:///tmp/site/"), file("file:///tmp/site/", "file:///tmp/site/"));
    assert_eq!(resolve("file:///index.html"), file("file:///index.html", "file:///"));
}

#[test]
fn absolute_paths_become_file_urls() {
    assert_eq!(
        resolve("/Users/me/out/report.pdf"),
        file("file:///Users/me/out/report.pdf", "file:///Users/me/out/"),
    );
    assert_eq!(
        resolve("/tmp/my docs/summer report.html"),
        file("file:///tmp/my%20docs/summer%20report.html", "file:///tmp/my%20docs/"),
    );
    assert_eq!(
        resolve("/tmp/café/日本語.pdf"),
        file(
            "file:///tmp/caf%C3%A9/%E6%97%A5%E6%9C%AC%E8%AA%9E.pdf",
            "file:///tmp/caf%C3%A9/",
        ),
    );
    // In a path these are characters of the name, not URL syntax.
    assert_eq!(
        resolve("/tmp/100%/what?#1.html"),
        file("file:///tmp/100%25/what%3F%231.html", "file:///tmp/100%25/"),
    );
    assert_eq!(resolve("/tmp/a\\b.html"), file("file:///tmp/a%5Cb.html", "file:///tmp/"));
}

#[test]
fn anything_else_is_not_a_place_to_load() {
    for source in [
        "",
        "   ",
        "~/report.pdf",
        "~",
        "report.pdf",
        "./report.pdf",
        "../out/report.pdf",
        "example.com/docs",
        "not a url",
        "://missing-scheme",
        "https://",
    ] {
        assert_eq!(resolve(source), None, "{source:?}");
    }
}

#[test]
fn an_unresolved_url_loads_a_page_that_says_so() {
    let Load::Html(page) = Load::for_source(&url("~/<b>report</b>&more.pdf")) else {
        panic!("an unresolved URL must load the error page");
    };
    assert!(page.contains("Not an absolute URL or file path"), "{page}");
    // The text is shown, never run.
    assert!(page.contains("~/&lt;b&gt;report&lt;/b&gt;&amp;more.pdf"), "{page}");
    assert!(!page.contains("<b>"), "{page}");
}

#[test]
fn html_loads_verbatim_even_when_it_looks_like_a_url() {
    assert_eq!(
        Load::for_source(&html("https://example.com")),
        Load::Html("https://example.com".into()),
    );
    assert_eq!(
        Load::for_source(&html("<h1>Hello</h1>")),
        Load::Html("<h1>Hello</h1>".into()),
    );
    assert_eq!(
        Load::for_source(&url("https://example.com/")),
        Load::Url("https://example.com/".into()),
    );
}

#[test]
fn only_a_changed_source_navigates() {
    // Built by hand, not by `Page::open`: count it, as its drop will.
    probe::LIVE.set(probe::LIVE.get() + 1);
    let mut page = Page {
        native: Err("no native view".into()),
        shown: None,
    };
    assert_eq!(
        page.navigate(&url("https://example.com/a")),
        Some(Load::Url("https://example.com/a".into())),
    );
    // A re-render describes the same page again: no reload.
    assert_eq!(page.navigate(&url("https://example.com/a")), None);
    assert_eq!(
        page.navigate(&url("https://example.com/b")),
        Some(Load::Url("https://example.com/b".into())),
    );
    // The same text as HTML is a different page.
    assert_eq!(
        page.navigate(&html("https://example.com/b")),
        Some(Load::Html("https://example.com/b".into())),
    );
    assert_eq!(page.navigate(&html("https://example.com/b")), None);
    assert_eq!(page.navigate(&html("<p>edited</p>")), Some(Load::Html("<p>edited</p>".into())));
    // Going back is a navigation too.
    assert!(page.navigate(&url("https://example.com/a")).is_some());
}

/// Draws whichever web views it is told to, as a script's render would.
struct Host {
    views: Vec<WebViewSpec>,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().children(
            self.views
                .iter()
                .map(|spec| element(spec.clone(), StyleRefinement::default())),
        )
    }
}

fn spec(id: &str, source: WebViewSource) -> WebViewSpec {
    WebViewSpec {
        id: id.to_owned().into(),
        source,
    }
}

fn mount(cx: &mut TestAppContext) -> (Entity<Host>, VisualTestContext) {
    let window = cx.add_window(|_, _| Host { views: Vec::new() });
    let mut context = VisualTestContext::from_window(*window.deref(), cx);
    let host = window.root(&mut context).expect("root");
    (host, context)
}

/// One whole frame, so element state that was not used is released.
fn show(host: &Entity<Host>, context: &mut VisualTestContext, views: Vec<WebViewSpec>) {
    host.update(context, |host, cx| {
        host.views = views;
        cx.notify();
    });
    context.update(|window, cx| window.draw(cx).clear(cx));
    context.run_until_parked();
}

fn loads() -> Vec<Load> {
    probe::LOADS.with_borrow(|loads| loads.clone())
}

#[gpui::test]
fn a_page_is_kept_across_frames_and_reloads_only_for_a_new_source(cx: &mut TestAppContext) {
    let (host, mut context) = mount(cx);
    let first = spec("doc", url("https://example.com/a"));

    show(&host, &mut context, vec![first.clone()]);
    show(&host, &mut context, vec![first.clone()]);
    show(&host, &mut context, vec![first]);
    assert_eq!(probe::LIVE.get(), 1, "three frames must share one page");
    assert_eq!(loads(), [Load::Url("https://example.com/a".into())]);

    show(&host, &mut context, vec![spec("doc", url("/tmp/report.pdf"))]);
    show(&host, &mut context, vec![spec("doc", url("/tmp/report.pdf"))]);
    assert_eq!(probe::LIVE.get(), 1, "a new URL must reuse the page");
    assert_eq!(
        loads()[1..],
        [Load::File {
            url: "file:///tmp/report.pdf".into(),
            folder: "file:///tmp/".into(),
        }],
    );

    show(&host, &mut context, vec![spec("doc", html("<p>inline</p>"))]);
    assert_eq!(probe::LIVE.get(), 1);
    assert_eq!(loads()[2..], [Load::Html("<p>inline</p>".into())]);
}

#[gpui::test]
fn a_page_is_released_when_its_element_leaves_the_tree(cx: &mut TestAppContext) {
    let (host, mut context) = mount(cx);
    let doc = spec("doc", url("https://example.com/a"));

    show(&host, &mut context, vec![doc.clone()]);
    assert_eq!(probe::LIVE.get(), 1);

    show(&host, &mut context, Vec::new());
    assert_eq!(probe::LIVE.get(), 0, "the page must close with its element");

    // Coming back is a new page, which loads from scratch.
    show(&host, &mut context, vec![doc]);
    assert_eq!(probe::LIVE.get(), 1);
    assert_eq!(loads().len(), 2);
}

#[gpui::test]
fn each_id_has_its_own_page(cx: &mut TestAppContext) {
    let (host, mut context) = mount(cx);
    let left = spec("left", url("https://example.com/left"));
    let right = spec("right", url("https://example.com/right"));

    show(&host, &mut context, vec![left.clone(), right.clone()]);
    show(&host, &mut context, vec![left.clone(), right]);
    assert_eq!(probe::LIVE.get(), 2);
    assert_eq!(loads().len(), 2);

    // Dropping one leaves the other's page as it was.
    show(&host, &mut context, vec![left]);
    assert_eq!(probe::LIVE.get(), 1);
    assert_eq!(loads().len(), 2);
}

#[gpui::test]
fn a_page_is_released_with_its_window(cx: &mut TestAppContext) {
    let (host, mut context) = mount(cx);
    show(&host, &mut context, vec![spec("doc", html("<p>bye</p>"))]);
    assert_eq!(probe::LIVE.get(), 1);

    drop(host);
    context.update(|window, _| window.remove_window());
    context.run_until_parked();
    assert_eq!(probe::LIVE.get(), 0);
}

/// A test window has no native view, as a headless capture has none.
#[cfg(target_os = "macos")]
#[gpui::test]
fn a_window_without_a_native_view_draws_a_notice(cx: &mut TestAppContext) {
    let (host, mut context) = mount(cx);
    show(&host, &mut context, vec![spec("doc", url("https://example.com/"))]);
    let notice = probe::NOTICE.take().expect("a notice in place of the page");
    assert!(
        notice.starts_with("WebView unavailable: this window has no native view"),
        "{notice}"
    );
    // What it would have shown is still tracked, so a later frame doesn't reload.
    assert_eq!(loads(), [Load::Url("https://example.com/".into())]);
}

#[cfg(not(target_os = "macos"))]
#[gpui::test]
fn other_platforms_draw_a_notice_instead_of_a_page(cx: &mut TestAppContext) {
    let (host, mut context) = mount(cx);
    show(&host, &mut context, vec![spec("doc", url("https://example.com/"))]);
    assert_eq!(
        probe::NOTICE.take().as_deref(),
        Some("WebView is only available on macOS"),
    );
    assert_eq!(platform::UNAVAILABLE, "WebView is only available on macOS");
}
