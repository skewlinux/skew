#pragma once

#include <QColor>
#include <QObject>
#include <QQuickView>
#include <QQuickWindow>
#include <QString>

// Cross-backend wlr-layer-shell wrapper for Qt6 windows.
// Uses LayerShellQt::Window on Debian 13 (Qt6 LayerShellQt >= 6.0) and falls
// back to WaylandLayerShell (Qt6::WaylandClientPrivate) on Ubuntu 24.04.
class LayerWindow : public QQuickView {
    Q_OBJECT

public:
    enum Layer {
        Background = 0,
        Bottom = 1,
        Top = 2,
        Overlay = 3,
    };

    enum Anchor {
        AnchorNone = 0,
        AnchorTop = 1 << 0,
        AnchorBottom = 1 << 1,
        AnchorLeft = 1 << 2,
        AnchorRight = 1 << 3,
    };
    Q_DECLARE_FLAGS(Anchors, Anchor)

    enum KeyboardMode {
        KeyboardNone = 0,
        KeyboardExclusive = 1,
        KeyboardOnDemand = 2,
    };

    explicit LayerWindow(QQmlEngine* engine, QWindow* parent = nullptr);
    ~LayerWindow() override;

    void configureLayer(
        Layer layer,
        Anchors anchors,
        int exclusiveZone,
        const QMargins& margins,
        KeyboardMode keyboardMode,
        const QString& scope,
        const QSize& desiredSize);

    void present();
    void dismiss();

    Layer layer() const { return m_layer; }
    Anchors anchors() const { return m_anchors; }
    int exclusiveZone() const { return m_exclusiveZone; }
    QMargins layerMargins() const { return m_margins; }
    KeyboardMode keyboardMode() const { return m_keyboardMode; }
    QString scope() const { return m_scope; }
    QSize desiredSize() const { return m_desiredSize; }

private:
    Layer m_layer = Top;
    Anchors m_anchors = AnchorNone;
    int m_exclusiveZone = 0;
    QMargins m_margins;
    KeyboardMode m_keyboardMode = KeyboardNone;
    QString m_scope = QStringLiteral("skew-shell");
    QSize m_desiredSize = QSize(0, 0);
    bool m_configured = false;
};

Q_DECLARE_OPERATORS_FOR_FLAGS(LayerWindow::Anchors)
