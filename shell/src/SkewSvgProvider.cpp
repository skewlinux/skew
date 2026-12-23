#include "SkewSvgProvider.h"

#include <QFile>
#include <QPainter>
#include <QRegularExpression>
#include <QSvgRenderer>

SkewSvgProvider::SkewSvgProvider() : QQuickImageProvider(QQuickImageProvider::Image) {}

QImage SkewSvgProvider::requestImage(const QString& id, QSize* size, const QSize& requestedSize) {
    QString resource = QStringLiteral(":/branding/skew-bird.svg");
    QString hex = QStringLiteral("FFB547");

    const QStringList parts = id.split('/', Qt::SkipEmptyParts);
    if (!parts.isEmpty()) {
        if (parts[0] == QStringLiteral("wordmark")) {
            resource = QStringLiteral(":/branding/skew-wordmark.svg");
        } else if (parts[0] == QStringLiteral("lockup")) {
            resource = QStringLiteral(":/branding/skew-lockup.svg");
        }
        if (parts.size() >= 2) {
            static const QRegularExpression re(QStringLiteral("^[0-9a-fA-F]{6}$"));
            if (re.match(parts[1]).hasMatch()) {
                hex = parts[1].toUpper();
            }
        }
    }

    QFile file(resource);
    QByteArray svg;
    if (file.open(QIODevice::ReadOnly)) {
        svg = file.readAll();
    }
    svg.replace("fill=\"#FFB547\"", QStringLiteral("fill=\"#%1\"").arg(hex).toUtf8());

    QSvgRenderer renderer(svg);
    QSize out = requestedSize.isValid() && requestedSize.width() > 0 && requestedSize.height() > 0
                    ? requestedSize
                    : (renderer.defaultSize().isValid() ? renderer.defaultSize() : QSize(64, 64));
    if (size) {
        *size = out;
    }

    QImage img(out, QImage::Format_ARGB32_Premultiplied);
    img.fill(Qt::transparent);
    QPainter p(&img);
    p.setRenderHint(QPainter::Antialiasing, true);
    p.setRenderHint(QPainter::SmoothPixmapTransform, true);
    renderer.render(&p, QRectF(0, 0, out.width(), out.height()));
    p.end();
    return img;
}
