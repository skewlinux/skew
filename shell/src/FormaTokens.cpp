#include "FormaTokens.h"
#include "forma_defaults.h"

#include <QHash>
#include <algorithm>
#include <cmath>

using namespace skew::forma_defaults;

FormaTokens::FormaTokens(QObject* parent) : QObject(parent) {
    loadDefaults(true);
}

void FormaTokens::loadDefaults(bool dark) {
    m_colors.clear();
    if (dark) {
        for (const auto& entry : DARK_ROLES) {
            m_colors.insert(QString::fromLatin1(entry.role), QColor(QString::fromLatin1(entry.hex)));
        }
    } else {
        for (const auto& entry : LIGHT_ROLES) {
            m_colors.insert(QString::fromLatin1(entry.role), QColor(QString::fromLatin1(entry.hex)));
        }
    }
    m_dark = dark;
}

QColor FormaTokens::color(const char* role) const {
    auto it = m_colors.constFind(QString::fromLatin1(role));
    if (it != m_colors.constEnd()) {
        return it.value();
    }
    return QColor();
}

void FormaTokens::setDark(bool dark) {
    if (m_dark == dark) {
        return;
    }
    loadDefaults(dark);
    emit changed();
}

void FormaTokens::setRoundness(double r) {
    double clamped = std::clamp(r, 0.0, 1.5);
    if (std::abs(m_roundness - clamped) < 1e-6) {
        return;
    }
    m_roundness = clamped;
    emit changed();
}

double FormaTokens::cornerNone() const { return CORNER_NONE_BASE * m_roundness; }
double FormaTokens::cornerXs() const { return CORNER_XS_BASE * m_roundness; }
double FormaTokens::cornerSm() const { return CORNER_SM_BASE * m_roundness; }
double FormaTokens::cornerMd() const { return CORNER_MD_BASE * m_roundness; }
double FormaTokens::cornerLg() const { return CORNER_LG_BASE * m_roundness; }
double FormaTokens::cornerXl() const { return CORNER_XL_BASE * m_roundness; }
double FormaTokens::cornerFull() const { return m_roundness <= 0.0 ? 0.0 : 9999.0; }

void FormaTokens::setCompact(bool compact) {
    if (m_compact == compact) {
        return;
    }
    m_compact = compact;
    emit changed();
}

void FormaTokens::setMotionLevel(const QString& level) {
    const QString norm = level.toLower();
    if (norm != QStringLiteral("off") && norm != QStringLiteral("reduced") &&
        norm != QStringLiteral("default") && norm != QStringLiteral("playful")) {
        return;
    }
    if (m_motionLevel == norm) {
        return;
    }
    m_motionLevel = norm;
    emit changed();
}

QColor FormaTokens::withAlpha(const QColor& c, double alpha) const {
    QColor out = c;
    out.setAlphaF(std::clamp(alpha, 0.0, 1.0));
    return out;
}

double FormaTokens::radius(const QString& token, double w, double h) const {
    double maxR = std::max(0.0, std::min(w, h) * 0.5);
    const QString t = token.toLower();
    if (t == QStringLiteral("none")) {
        return 0.0;
    }
    if (t == QStringLiteral("full")) {
        return m_roundness <= 0.0 ? 0.0 : maxR;
    }
    double base = CORNER_MD_BASE;
    if (t == QStringLiteral("xs")) {
        base = CORNER_XS_BASE;
    } else if (t == QStringLiteral("sm")) {
        base = CORNER_SM_BASE;
    } else if (t == QStringLiteral("md")) {
        base = CORNER_MD_BASE;
    } else if (t == QStringLiteral("lg")) {
        base = CORNER_LG_BASE;
    } else if (t == QStringLiteral("xl")) {
        base = CORNER_XL_BASE;
    }
    return std::min(base * m_roundness, maxR);
}

double FormaTokens::nestedRadius(double outer, double padding) const {
    return std::max(0.0, outer - padding);
}

double FormaTokens::shadowOffsetY(int level) const {
    int i = std::clamp(level, 0, 5);
    return ELEVATIONS[i].offsetY;
}

double FormaTokens::shadowBlur(int level) const {
    int i = std::clamp(level, 0, 5);
    return ELEVATIONS[i].blur;
}

double FormaTokens::shadowOpacity(int level) const {
    int i = std::clamp(level, 0, 5);
    return ELEVATIONS[i].opacity;
}

void FormaTokens::applyRemoteTheme(
    const QString& name,
    bool dark,
    double roundness,
    const QString& motion,
    const QHash<QString, QColor>& colors) {
    if (!m_remoteSyncEnabled) {
        return;
    }
    m_themeName = name.isEmpty() ? QStringLiteral("Skew") : name;
    loadDefaults(dark);
    for (auto it = colors.constBegin(); it != colors.constEnd(); ++it) {
        if (it.value().isValid()) {
            m_colors.insert(it.key(), it.value());
        }
    }
    m_roundness = std::clamp(roundness, 0.0, 1.5);
    const QString m = motion.toLower();
    if (m == QStringLiteral("off") || m == QStringLiteral("reduced") ||
        m == QStringLiteral("default") || m == QStringLiteral("playful")) {
        m_motionLevel = m;
    }
    emit changed();
}
