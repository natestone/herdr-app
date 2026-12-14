//! HERDR: `WebView`, a native web view laid out as an element.
//!
//! The page lives in window element state under the element's id: it is
//! created by the first layout (never by `check`, which only constructs
//! elements), kept while the element is drawn in consecutive frames, and
//! closed when the element leaves the tree or its window closes.
//!
//! macOS only. Wry's Linux backend needs GTK, WebKitGTK and an X11 window, and
//! its Windows one is untested here; both show a notice instead.

use gpui::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId,
    IntoElement, LayoutId, ParentElement as _, Pixels, Refineable as _, StyleRefinement,
    Styled as _, Window, div,
};

use crate::spec::WebViewSpec;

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
        let content = platform::content(&self.spec, window, cx);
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

/// Shown where the page can't be: another platform, or a window with no
/// native view (tests, headless capture).
fn notice(text: impl Into<gpui::SharedString>) -> AnyElement {
    div()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .opacity(0.6)
        .child(text.into())
        .into_any_element()
}

#[cfg(not(target_os = "macos"))]
mod platform {
    use gpui::{AnyElement, App, Window};

    use crate::spec::WebViewSpec;

    pub(super) fn content(_: &WebViewSpec, _: &mut Window, _: &mut App) -> AnyElement {
        super::notice("WebView is only available on macOS")
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use gpui::{AnyElement, App, AppContext as _, Entity, IntoElement as _, SharedString, Window};
    use objc2_foundation::{NSString, NSURL, NSURLRequest};

    use crate::spec::{WebViewSource, WebViewSpec};

    #[derive(Default)]
    struct Page {
        view: Option<Entity<gpui_webview::WebView>>,
        /// What the page was last told to load: only a change navigates.
        shown: Option<WebViewSource>,
        error: Option<SharedString>,
    }

    pub(super) fn content(spec: &WebViewSpec, window: &mut Window, cx: &mut App) -> AnyElement {
        let page = window.use_keyed_state("page", cx, |_, _| Page::default());
        page.update(cx, |page, cx| {
            if page.view.is_none() && page.error.is_none() {
                match build(window, cx) {
                    Ok(view) => page.view = Some(cx.new(|_| view)),
                    Err(error) => {
                        tracing::warn!("WebView {:?} unavailable: {error:#}", spec.id);
                        page.error = Some(format!("WebView unavailable: {error:#}").into());
                    }
                }
            }
            if let Some(view) = &page.view
                && page.shown.as_ref() != Some(&spec.source)
            {
                navigate(view.read(cx).raw(), &spec.source);
                page.shown = Some(spec.source.clone());
            }
            match (&page.view, &page.error) {
                (Some(view), _) => view.clone().into_any_element(),
                (None, error) => super::notice(error.clone().unwrap_or_default()),
            }
        })
    }

    fn build(window: &mut Window, cx: &mut App) -> anyhow::Result<gpui_webview::WebView> {
        use wry::raw_window_handle::HasWindowHandle;

        // A test or headless window has no native view to host the page.
        HasWindowHandle::window_handle(&*window)
            .map_err(|error| anyhow::anyhow!("this window has no native view ({error})"))?;
        gpui_webview::WebView::build(wry::WebViewBuilder::new(), window, cx)
            .map_err(|error| anyhow::anyhow!("{error}"))
    }

    /// Wry's `load_url` panics on a string that isn't a URL and loads files
    /// without read access to their folder, so navigation goes to WebKit here.
    fn navigate(webview: &wry::WebView, source: &WebViewSource) {
        use wry::WebViewExtMacOS as _;

        let url = match source {
            WebViewSource::Html(html) => {
                let _ = webview.load_html(html);
                return;
            }
            WebViewSource::Url(url) => url.trim(),
        };
        let target = if url.starts_with('/') {
            Some(NSURL::fileURLWithPath(&NSString::from_str(url)))
        } else {
            NSURL::URLWithString(&NSString::from_str(url)).filter(|url| url.scheme().is_some())
        };
        let Some(target) = target else {
            tracing::warn!("WebView: not an absolute URL or path: {url:?}");
            let _ = webview.load_html(&format!(
                "<body style=\"font: 13px system-ui; color: gray; margin: 16px\">\
                 Not an absolute URL or file path: {}</body>",
                escape_html(url),
            ));
            return;
        };
        let native = webview.webview();
        if target.isFileURL() {
            // The page may load what sits next to it (styles, images), as in a browser.
            let folder = target
                .URLByDeletingLastPathComponent()
                .unwrap_or_else(|| target.clone());
            unsafe { native.loadFileURL_allowingReadAccessToURL(&target, &folder) };
        } else {
            unsafe { native.loadRequest(&NSURLRequest::requestWithURL(&target)) };
        }
    }

    fn escape_html(text: &str) -> String {
        text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
    }
}
