//! HERDR: `WebView`, a native web view laid out as an element.
//!
//! The page lives in window element state under the element's id: it is
//! created by the first layout (never by `check`, which only constructs
//! elements), kept while the element is drawn in consecutive frames, and
//! closed when the element leaves the tree or its window closes.
//!
//! macOS only. Wry's Linux backend needs GTK, WebKitGTK and an X11 window, and
//! its Windows one is untested here; both show a notice instead. What is
//! loaded, and when, is decided here for every platform; `platform` only
//! owns the native view.

use gpui::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId,
    IntoElement, LayoutId, ParentElement as _, Pixels, Refineable as _, SharedString,
    StyleRefinement, Styled as _, Window, div,
};

use crate::spec::{WebViewSource, WebViewSpec};

pub(super) fn element(spec: WebViewSpec, refinement: StyleRefinement) -> AnyElement {
    WebViewHost {
        spec,
        refinement,
        frame: None,
    }
    .into_any_element()
}

struct WebViewHost {
    spec: WebViewSpec,
    refinement: StyleRefinement,
    frame: Option<AnyElement>,
}

impl Element for WebViewHost {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        Some(ElementId::Name(self.spec.id.clone()))
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let content = content(&self.spec, window, cx);
        // Fills its parent unless the script sizes it.
        let mut frame = div().size_full();
        frame.style().refine(&self.refinement);
        let mut frame = frame.child(content).into_any_element();
        let layout = frame.request_layout(window, cx);
        self.frame = Some(frame);
        (layout, ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        if let Some(frame) = &mut self.frame {
            frame.prepaint(window, cx);
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        _: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(frame) = &mut self.frame {
            frame.paint(window, cx);
        }
    }
}

/// The retained page behind one element id.
struct Page {
    /// The native view, or why there is none: another platform, or a window
    /// with no native view (tests, headless capture).
    native: Result<platform::Native, SharedString>,
    /// What the page was last told to load: only a change navigates.
    shown: Option<WebViewSource>,
}

impl Page {
    fn open(window: &mut Window, cx: &mut App) -> Self {
        #[cfg(test)]
        probe::LIVE.set(probe::LIVE.get() + 1);
        Self {
            native: platform::open(window, cx),
            shown: None,
        }
    }

    /// What to load for `source`, or `None` when the page already shows it.
    fn navigate(&mut self, source: &WebViewSource) -> Option<Load> {
        if self.shown.as_ref() == Some(source) {
            return None;
        }
        self.shown = Some(source.clone());
        Some(Load::for_source(source))
    }
}

#[cfg(test)]
impl Drop for Page {
    fn drop(&mut self) {
        probe::LIVE.set(probe::LIVE.get() - 1);
    }
}

fn content(spec: &WebViewSpec, window: &mut Window, cx: &mut App) -> AnyElement {
    let page = window.use_keyed_state("page", cx, |window, cx| Page::open(window, cx));
    page.update(cx, |page, cx| {
        if let Some(load) = page.navigate(&spec.source) {
            #[cfg(test)]
            probe::LOADS.with_borrow_mut(|loads| loads.push(load.clone()));
            if let Ok(native) = &page.native {
                native.load(load, cx);
            }
        }
        match &page.native {
            Ok(native) => native.element(),
            Err(reason) => {
                #[cfg(test)]
                probe::NOTICE.set(Some(reason.clone()));
                notice(reason.clone())
            }
        }
    })
}

/// Shown where the page can't be.
fn notice(text: SharedString) -> AnyElement {
    div()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .opacity(0.6)
        .child(text)
        .into_any_element()
}

/// One navigation, with nothing left to decide for the native view.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Load {
    Html(String),
    /// Any URL that is not a local file.
    Url(String),
    /// A local file, and the folder the page may read from: its own, so the
    /// styles and images next to it load as they do in a browser.
    File { url: String, folder: String },
}

impl Load {
    fn for_source(source: &WebViewSource) -> Self {
        match source {
            WebViewSource::Html(html) => Load::Html(html.to_string()),
            WebViewSource::Url(url) => resolve(url).unwrap_or_else(|| {
                tracing::warn!("WebView: not an absolute URL or path: {url:?}");
                Load::Html(error_page(url))
            }),
        }
    }
}

/// Resolves what `WebView.url` was given: a URL with a scheme, or an absolute
/// file path. `None` for anything else (`~/…`, a relative path, no text).
fn resolve(source: &str) -> Option<Load> {
    let source = source.trim();
    let url = if source.starts_with('/') {
        // Not `Url::from_file_path`, which rejects this form on Windows. A
        // path's `%`, `?` and `#` are part of the name, not URL syntax.
        let mut url = reqwest::Url::parse("file:///").ok()?;
        url.set_path(
            &source
                .replace('%', "%25")
                .replace('\\', "%5C")
                .replace('?', "%3F")
                .replace('#', "%23"),
        );
        url
    } else {
        reqwest::Url::parse(source).ok()?
    };
    if url.scheme() != "file" {
        return Some(Load::Url(url.into()));
    }
    let mut folder = url.join(".").ok()?;
    folder.set_query(None);
    folder.set_fragment(None);
    Some(Load::File {
        url: url.into(),
        folder: folder.into(),
    })
}

/// The page shown in place of a `WebView.url` that can't be resolved.
fn error_page(source: &str) -> String {
    let source = source
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    format!(
        "<body style=\"font: 13px system-ui; color: gray; margin: 16px\">\
         Not an absolute URL or file path: {source}</body>"
    )
}

/// What the tests observe of pages that have no native view to inspect.
#[cfg(test)]
mod probe {
    use std::cell::{Cell, RefCell};

    thread_local! {
        /// Retained pages alive on this thread.
        pub(super) static LIVE: Cell<usize> = const { Cell::new(0) };
        /// Every navigation, in order.
        pub(super) static LOADS: RefCell<Vec<super::Load>> = const { RefCell::new(Vec::new()) };
        /// The notice last drawn in place of a page.
        pub(super) static NOTICE: Cell<Option<gpui::SharedString>> = const { Cell::new(None) };
    }
}

#[cfg(not(target_os = "macos"))]
mod platform {
    use gpui::{AnyElement, App, SharedString, Window};

    pub(super) const UNAVAILABLE: &str = "WebView is only available on macOS";

    /// Never constructed: there is no native view on this platform.
    pub(super) enum Native {}

    pub(super) fn open(_: &mut Window, _: &mut App) -> Result<Native, SharedString> {
        Err(UNAVAILABLE.into())
    }

    impl Native {
        pub(super) fn load(&self, _: super::Load, _: &App) {
            match *self {}
        }

        pub(super) fn element(&self) -> AnyElement {
            match *self {}
        }
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use gpui::{AnyElement, App, AppContext as _, Entity, IntoElement as _, SharedString, Window};
    use objc2_foundation::{NSString, NSURL, NSURLRequest};

    use super::Load;

    pub(super) struct Native(Entity<gpui_webview::WebView>);

    pub(super) fn open(window: &mut Window, cx: &mut App) -> Result<Native, SharedString> {
        use wry::raw_window_handle::HasWindowHandle;

        // A test or headless window has no native view to host the page. That
        // is expected there, and the notice says it: not a warning.
        if let Err(error) = HasWindowHandle::window_handle(&*window) {
            return Err(
                format!("WebView unavailable: this window has no native view ({error})").into(),
            );
        }
        match gpui_webview::WebView::build(wry::WebViewBuilder::new(), window, cx) {
            Ok(view) => Ok(Native(cx.new(|_| view))),
            Err(error) => {
                tracing::warn!("WebView unavailable: {error}");
                Err(format!("WebView unavailable: {error}").into())
            }
        }
    }

    impl Native {
        /// Wry's `load_url` panics on a string that isn't a URL and loads files
        /// without read access to their folder, so navigation goes to WebKit here.
        pub(super) fn load(&self, load: Load, cx: &App) {
            use wry::WebViewExtMacOS as _;

            let webview = self.0.read(cx).raw();
            let url = |text: &str| NSURL::URLWithString(&NSString::from_str(text));
            match &load {
                Load::Html(html) => {
                    let _ = webview.load_html(html);
                }
                Load::Url(target) => match url(target) {
                    Some(target) => unsafe {
                        webview
                            .webview()
                            .loadRequest(&NSURLRequest::requestWithURL(&target));
                    },
                    None => refused(webview, target),
                },
                Load::File { url: file, folder } => match (url(file), url(folder)) {
                    (Some(file), Some(folder)) => unsafe {
                        webview
                            .webview()
                            .loadFileURL_allowingReadAccessToURL(&file, &folder);
                    },
                    _ => refused(webview, file),
                },
            }
        }

        pub(super) fn element(&self) -> AnyElement {
            self.0.clone().into_any_element()
        }
    }

    /// WebKit didn't take a URL that parsed: say so on the page.
    fn refused(webview: &wry::WebView, url: &str) {
        tracing::warn!("WebView: WebKit rejected {url:?}");
        let _ = webview.load_html(&super::error_page(url));
    }
}

#[cfg(test)]
mod tests;
