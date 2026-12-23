#pragma once

#include <QQuickImageProvider>

// Serves canonical SVGs from branding/svg/ recolored to the active Forma token
// without ever altering path geometry. Usage: image://skew/bird/<rrggbb>
class SkewSvgProvider : public QQuickImageProvider {
public:
    SkewSvgProvider();
    QImage requestImage(const QString& id, QSize* size, const QSize& requestedSize) override;
};
