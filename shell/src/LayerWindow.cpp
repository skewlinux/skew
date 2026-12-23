#include "LayerWindow.h"

#include <QColor>
#include <QQuickView>

#if HAVE_LAYERSHELLQT6
#include <LayerShellQt/Window>
#endif

LayerWindow::LayerWindow(QQmlEngine* engine, QWindow* parent)
    : QQuickView(engine, parent) {
    setColor(Qt::transparent);
    setFlags(Qt::FramelessWindowHint);
    setResizeMode(QQuickView::SizeRootObjectToView);
}

LayerWindow::~LayerWindow() = default;

void LayerWindow::configureLayer(
    Layer layer,
    Anchors anchors,
    int exclusiveZone,
    const QMargins& margins,
    KeyboardMode keyboardMode,
    const QString& scope,
    const QSize& desiredSize) {
    m_layer = layer;
    m_anchors = anchors;
    m_exclusiveZone = exclusiveZone;
    m_margins = margins;
    m_keyboardMode = keyboardMode;
    m_scope = scope;
    m_desiredSize = desiredSize;
    m_configured = true;

    if (desiredSize.width() > 0 && desiredSize.height() > 0) {
        resize(desiredSize);
    } else if (desiredSize.height() > 0) {
        resize(width() > 0 ? width() : 1280, desiredSize.height());
    } else if (desiredSize.width() > 0) {
        resize(desiredSize.width(), height() > 0 ? height() : 720);
    }

    setProperty("_skew_layer", static_cast<int>(layer));
    setProperty("_skew_anchors", static_cast<int>(anchors));
    setProperty("_skew_exclusive_zone", exclusiveZone);
    setProperty("_skew_margin_l", margins.left());
    setProperty("_skew_margin_t", margins.top());
    setProperty("_skew_margin_r", margins.right());
    setProperty("_skew_margin_b", margins.bottom());
    setProperty("_skew_kb_mode", static_cast<int>(keyboardMode));
    setProperty("_skew_scope", scope);
    setProperty("_skew_desired_size", desiredSize);

#if HAVE_LAYERSHELLQT6
    if (auto* lsw = LayerShellQt::Window::get(this)) {
        switch (layer) {
        case Background: lsw->setLayer(LayerShellQt::Window::LayerBackground); break;
        case Bottom: lsw->setLayer(LayerShellQt::Window::LayerBottom); break;
        case Top: lsw->setLayer(LayerShellQt::Window::LayerTop); break;
        case Overlay: lsw->setLayer(LayerShellQt::Window::LayerOverlay); break;
        }
        LayerShellQt::Window::Anchors lsAnchors;
        if (anchors & AnchorTop) lsAnchors |= LayerShellQt::Window::AnchorTop;
        if (anchors & AnchorBottom) lsAnchors |= LayerShellQt::Window::AnchorBottom;
        if (anchors & AnchorLeft) lsAnchors |= LayerShellQt::Window::AnchorLeft;
        if (anchors & AnchorRight) lsAnchors |= LayerShellQt::Window::AnchorRight;
        lsw->setAnchors(lsAnchors);
        lsw->setExclusiveZone(exclusiveZone);
        lsw->setMargins(margins);
        lsw->setScope(scope);
        switch (keyboardMode) {
        case KeyboardNone: lsw->setKeyboardInteractivity(LayerShellQt::Window::KeyboardInteractivityNone); break;
        case KeyboardExclusive: lsw->setKeyboardInteractivity(LayerShellQt::Window::KeyboardInteractivityExclusive); break;
        case KeyboardOnDemand: lsw->setKeyboardInteractivity(LayerShellQt::Window::KeyboardInteractivityOnDemand); break;
        }
        // The output follows QWindow::screen(): LayerShellQt's default
        // ScreenFromQWindow (6.3, Debian 13) has no setDesiredOutput().
    }
#endif
}

void LayerWindow::present() {
    if (!m_configured) {
        show();
        return;
    }
    create();
    show();
    if (m_keyboardMode == KeyboardExclusive) {
        requestActivate();
    }
}

void LayerWindow::dismiss() {
    hide();
    // Destroying the platform window guarantees zwlr_layer_surface_v1 is
    // unmapped immediately so skew-compositor drops exclusive keyboard focus.
    destroy();
}
