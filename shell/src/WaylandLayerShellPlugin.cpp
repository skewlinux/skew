#include <QMargins>
#include <QObject>
#include <QRect>
#include <QRegion>
#include <QSize>
#include <QString>
#include <QWindow>
#include <QtWaylandClient/private/qwaylanddisplay_p.h>
#include <QtWaylandClient/private/qwaylandscreen_p.h>
#include <QtWaylandClient/private/qwaylandshellintegration_p.h>
#include <QtWaylandClient/private/qwaylandshellintegrationplugin_p.h>
#include <QtWaylandClient/private/qwaylandshellsurface_p.h>
#include <QtWaylandClient/private/qwaylandwindow_p.h>

#include <algorithm>
#include <cstring>
#include <wayland-client.h>

extern "C" {
#define namespace wlr_namespace
#include "wlr-layer-shell-unstable-v1-client-protocol.h"
#undef namespace
}

using namespace QtWaylandClient;

namespace {

class SkewLayerShellSurface final : public QWaylandShellSurface {
    Q_OBJECT

public:
    SkewLayerShellSurface(zwlr_layer_shell_v1* shell, QWaylandWindow* window)
        : QWaylandShellSurface(window) {
        QWindow* qw = window->window();
        const uint32_t layer = static_cast<uint32_t>(qw->property("_skew_layer").toInt());
        const uint32_t anchors = static_cast<uint32_t>(qw->property("_skew_anchors").toInt());
        const int32_t exclusiveZone = qw->property("_skew_exclusive_zone").toInt();
        const int32_t mLeft = qw->property("_skew_margin_l").toInt();
        const int32_t mTop = qw->property("_skew_margin_t").toInt();
        const int32_t mRight = qw->property("_skew_margin_r").toInt();
        const int32_t mBottom = qw->property("_skew_margin_b").toInt();
        const uint32_t kbMode = static_cast<uint32_t>(qw->property("_skew_kb_mode").toInt());
        const QString scope = qw->property("_skew_scope").toString().isEmpty()
                                  ? QStringLiteral("skew-shell")
                                  : qw->property("_skew_scope").toString();
        const QSize desired = qw->property("_skew_desired_size").toSize();

        wl_output* output = nullptr;
        if (QWaylandScreen* ws = window->waylandScreen()) {
            output = ws->output();
        }

        const QByteArray scopeUtf8 = scope.toUtf8();
        m_surface = zwlr_layer_shell_v1_get_layer_surface(
            shell, window->wlSurface(), output, layer, scopeUtf8.constData());

        static const zwlr_layer_surface_v1_listener listener = {
            &SkewLayerShellSurface::onConfigure,
            &SkewLayerShellSurface::onClosed,
        };
        zwlr_layer_surface_v1_add_listener(m_surface, &listener, this);

        uint32_t protoAnchor = 0;
        if (anchors & (1 << 0)) protoAnchor |= ZWLR_LAYER_SURFACE_V1_ANCHOR_TOP;
        if (anchors & (1 << 1)) protoAnchor |= ZWLR_LAYER_SURFACE_V1_ANCHOR_BOTTOM;
        if (anchors & (1 << 2)) protoAnchor |= ZWLR_LAYER_SURFACE_V1_ANCHOR_LEFT;
        if (anchors & (1 << 3)) protoAnchor |= ZWLR_LAYER_SURFACE_V1_ANCHOR_RIGHT;

        zwlr_layer_surface_v1_set_anchor(m_surface, protoAnchor);
        zwlr_layer_surface_v1_set_exclusive_zone(m_surface, exclusiveZone);
        zwlr_layer_surface_v1_set_margin(m_surface, mTop, mRight, mBottom, mLeft);
        zwlr_layer_surface_v1_set_keyboard_interactivity(m_surface, kbMode);

        const bool stretchX = (protoAnchor & ZWLR_LAYER_SURFACE_V1_ANCHOR_LEFT) &&
                              (protoAnchor & ZWLR_LAYER_SURFACE_V1_ANCHOR_RIGHT);
        const bool stretchY = (protoAnchor & ZWLR_LAYER_SURFACE_V1_ANCHOR_TOP) &&
                              (protoAnchor & ZWLR_LAYER_SURFACE_V1_ANCHOR_BOTTOM);
        const uint32_t reqW = (stretchX && desired.width() <= 0)
                                  ? 0u
                                  : static_cast<uint32_t>(std::max(1, desired.width()));
        const uint32_t reqH = (stretchY && desired.height() <= 0)
                                  ? 0u
                                  : static_cast<uint32_t>(std::max(1, desired.height()));
        m_fallbackSize = QSize(
            desired.width() > 0 ? desired.width() : std::max(1, qw->width()),
            desired.height() > 0 ? desired.height() : std::max(1, qw->height()));
        zwlr_layer_surface_v1_set_size(m_surface, reqW, reqH);

        wl_surface_commit(window->wlSurface());
    }

    ~SkewLayerShellSurface() override {
        if (m_surface) {
            zwlr_layer_surface_v1_destroy(m_surface);
            m_surface = nullptr;
        }
    }

    bool isExposed() const override { return m_configured; }

    void applyConfigure() override {
        if (m_pendingSize.isValid() && m_pendingSize.width() > 0 && m_pendingSize.height() > 0) {
            window()->resizeFromApplyConfigure(m_pendingSize);
        }
    }

    void setWindowGeometry(const QRect&) override {}

private:
    static void onConfigure(
        void* data, zwlr_layer_surface_v1* surf, uint32_t serial, uint32_t width, uint32_t height) {
        auto* self = static_cast<SkewLayerShellSurface*>(data);
        zwlr_layer_surface_v1_ack_configure(surf, serial);
        const int targetW = width > 0 ? static_cast<int>(width) : std::max(1, self->m_fallbackSize.width());
        const int targetH = height > 0 ? static_cast<int>(height) : std::max(1, self->m_fallbackSize.height());
        self->m_pendingSize = QSize(targetW, targetH);
        if (!self->m_configured) {
            self->m_configured = true;
            self->window()->resizeFromApplyConfigure(self->m_pendingSize);
#if QT_VERSION >= QT_VERSION_CHECK(6, 7, 0)
            self->window()->sendRecursiveExposeEvent();
#else
            self->window()->handleExpose(QRegion(QRect(QPoint(0, 0), self->m_pendingSize)));
#endif
        } else {
            self->applyConfigureWhenPossible();
        }
    }

    static void onClosed(void* data, zwlr_layer_surface_v1*) {
        auto* self = static_cast<SkewLayerShellSurface*>(data);
        if (self->window() && self->window()->window()) {
            self->window()->window()->close();
        }
    }

    zwlr_layer_surface_v1* m_surface = nullptr;
    QSize m_fallbackSize;
    QSize m_pendingSize;
    bool m_configured = false;
};

class SkewLayerShellIntegration final : public QWaylandShellIntegration {
public:
    ~SkewLayerShellIntegration() override {
        if (m_layerShell) {
            zwlr_layer_shell_v1_destroy(m_layerShell);
            m_layerShell = nullptr;
        }
    }

    bool initialize(QWaylandDisplay* display) override {
        m_display = display;
        for (const auto& g : display->globals()) {
            if (g.interface == QStringLiteral("zwlr_layer_shell_v1")) {
                bindGlobal(g.registry, g.id, g.version);
                break;
            }
        }
        if (!m_layerShell) {
            display->addRegistryListener(&SkewLayerShellIntegration::onRegistryGlobal, this);
        }
        return m_layerShell != nullptr;
    }

    QWaylandShellSurface* createShellSurface(QWaylandWindow* window) override {
        if (!m_layerShell) {
            return nullptr;
        }
        return new SkewLayerShellSurface(m_layerShell, window);
    }

private:
    void bindGlobal(wl_registry* registry, uint32_t id, uint32_t version) {
        if (m_layerShell) {
            return;
        }
        m_layerShell = static_cast<zwlr_layer_shell_v1*>(
            wl_registry_bind(registry, id, &zwlr_layer_shell_v1_interface, std::min(version, 4u)));
    }

    static void onRegistryGlobal(
        void* data, wl_registry* registry, uint32_t id, const QString& interface, uint32_t version) {
        if (interface == QStringLiteral("zwlr_layer_shell_v1")) {
            static_cast<SkewLayerShellIntegration*>(data)->bindGlobal(registry, id, version);
        }
    }

    QWaylandDisplay* m_display = nullptr;
    zwlr_layer_shell_v1* m_layerShell = nullptr;
};

} // namespace

class SkewLayerShellPlugin final : public QWaylandShellIntegrationPlugin {
    Q_OBJECT
    Q_PLUGIN_METADATA(IID QWaylandShellIntegrationFactoryInterface_iid FILE "skew-layer-shell.json")

public:
    QWaylandShellIntegration* create(const QString& key, const QStringList&) override {
        if (key == QStringLiteral("skew-layer-shell")) {
            return new SkewLayerShellIntegration();
        }
        return nullptr;
    }
};

#include "WaylandLayerShellPlugin.moc"
