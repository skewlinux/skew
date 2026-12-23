#pragma once

#include <QColor>
#include <QHash>
#include <QObject>
#include <QString>

class FormaTokens : public QObject {
    Q_OBJECT

    // 32 Material 3 / Forma semantic colour roles
    Q_PROPERTY(QColor surface READ surface NOTIFY changed)
    Q_PROPERTY(QColor surfaceDim READ surfaceDim NOTIFY changed)
    Q_PROPERTY(QColor surfaceBright READ surfaceBright NOTIFY changed)
    Q_PROPERTY(QColor surfaceContainerLowest READ surfaceContainerLowest NOTIFY changed)
    Q_PROPERTY(QColor surfaceContainerLow READ surfaceContainerLow NOTIFY changed)
    Q_PROPERTY(QColor surfaceContainer READ surfaceContainer NOTIFY changed)
    Q_PROPERTY(QColor surfaceContainerHigh READ surfaceContainerHigh NOTIFY changed)
    Q_PROPERTY(QColor surfaceContainerHighest READ surfaceContainerHighest NOTIFY changed)
    Q_PROPERTY(QColor onSurface READ onSurface NOTIFY changed)
    Q_PROPERTY(QColor onSurfaceVariant READ onSurfaceVariant NOTIFY changed)
    Q_PROPERTY(QColor primary READ primary NOTIFY changed)
    Q_PROPERTY(QColor onPrimary READ onPrimary NOTIFY changed)
    Q_PROPERTY(QColor primaryContainer READ primaryContainer NOTIFY changed)
    Q_PROPERTY(QColor onPrimaryContainer READ onPrimaryContainer NOTIFY changed)
    Q_PROPERTY(QColor secondary READ secondary NOTIFY changed)
    Q_PROPERTY(QColor onSecondary READ onSecondary NOTIFY changed)
    Q_PROPERTY(QColor secondaryContainer READ secondaryContainer NOTIFY changed)
    Q_PROPERTY(QColor onSecondaryContainer READ onSecondaryContainer NOTIFY changed)
    Q_PROPERTY(QColor tertiary READ tertiary NOTIFY changed)
    Q_PROPERTY(QColor onTertiary READ onTertiary NOTIFY changed)
    Q_PROPERTY(QColor tertiaryContainer READ tertiaryContainer NOTIFY changed)
    Q_PROPERTY(QColor onTertiaryContainer READ onTertiaryContainer NOTIFY changed)
    Q_PROPERTY(QColor error READ error NOTIFY changed)
    Q_PROPERTY(QColor onError READ onError NOTIFY changed)
    Q_PROPERTY(QColor errorContainer READ errorContainer NOTIFY changed)
    Q_PROPERTY(QColor onErrorContainer READ onErrorContainer NOTIFY changed)
    Q_PROPERTY(QColor outline READ outline NOTIFY changed)
    Q_PROPERTY(QColor outlineVariant READ outlineVariant NOTIFY changed)
    Q_PROPERTY(QColor inverseSurface READ inverseSurface NOTIFY changed)
    Q_PROPERTY(QColor inverseOnSurface READ inverseOnSurface NOTIFY changed)
    Q_PROPERTY(QColor scrim READ scrim NOTIFY changed)
    Q_PROPERTY(QColor shadow READ shadow NOTIFY changed)

    // Appearance & metadata
    Q_PROPERTY(bool dark READ dark WRITE setDark NOTIFY changed)
    Q_PROPERTY(QString themeName READ themeName NOTIFY changed)

    // Shape tokens (scaled by roundness)
    Q_PROPERTY(double roundness READ roundness WRITE setRoundness NOTIFY changed)
    Q_PROPERTY(double cornerNone READ cornerNone NOTIFY changed)
    Q_PROPERTY(double cornerXs READ cornerXs NOTIFY changed)
    Q_PROPERTY(double cornerSm READ cornerSm NOTIFY changed)
    Q_PROPERTY(double cornerMd READ cornerMd NOTIFY changed)
    Q_PROPERTY(double cornerLg READ cornerLg NOTIFY changed)
    Q_PROPERTY(double cornerXl READ cornerXl NOTIFY changed)
    Q_PROPERTY(double cornerFull READ cornerFull NOTIFY changed)

    // Spacing tokens (4px base grid, shifted by density)
    Q_PROPERTY(bool compact READ compact WRITE setCompact NOTIFY changed)
    Q_PROPERTY(QString density READ density NOTIFY changed)
    Q_PROPERTY(int space1 READ space1 NOTIFY changed)
    Q_PROPERTY(int space2 READ space2 NOTIFY changed)
    Q_PROPERTY(int space3 READ space3 NOTIFY changed)
    Q_PROPERTY(int space4 READ space4 NOTIFY changed)
    Q_PROPERTY(int space5 READ space5 NOTIFY changed)
    Q_PROPERTY(int space6 READ space6 NOTIFY changed)
    Q_PROPERTY(int space7 READ space7 NOTIFY changed)
    Q_PROPERTY(int space8 READ space8 NOTIFY changed)

    // Typography tokens
    Q_PROPERTY(QString fontFamily READ fontFamily CONSTANT)
    Q_PROPERTY(QString monoFontFamily READ monoFontFamily CONSTANT)
    Q_PROPERTY(int displaySize READ displaySize NOTIFY changed)
    Q_PROPERTY(int headlineSize READ headlineSize NOTIFY changed)
    Q_PROPERTY(int titleLarge READ titleLarge NOTIFY changed)
    Q_PROPERTY(int titleMedium READ titleMedium NOTIFY changed)
    Q_PROPERTY(int titleSmall READ titleSmall NOTIFY changed)
    Q_PROPERTY(int bodyLarge READ bodyLarge NOTIFY changed)
    Q_PROPERTY(int bodyMedium READ bodyMedium NOTIFY changed)
    Q_PROPERTY(int bodySmall READ bodySmall NOTIFY changed)
    Q_PROPERTY(int labelLarge READ labelLarge NOTIFY changed)
    Q_PROPERTY(int labelMedium READ labelMedium NOTIFY changed)
    Q_PROPERTY(int labelSmall READ labelSmall NOTIFY changed)

    // Motion level: off | reduced | default | playful
    Q_PROPERTY(QString motionLevel READ motionLevel WRITE setMotionLevel NOTIFY changed)

public:
    explicit FormaTokens(QObject* parent = nullptr);

    QColor surface() const { return color("surface"); }
    QColor surfaceDim() const { return color("surface-dim"); }
    QColor surfaceBright() const { return color("surface-bright"); }
    QColor surfaceContainerLowest() const { return color("surface-container-lowest"); }
    QColor surfaceContainerLow() const { return color("surface-container-low"); }
    QColor surfaceContainer() const { return color("surface-container"); }
    QColor surfaceContainerHigh() const { return color("surface-container-high"); }
    QColor surfaceContainerHighest() const { return color("surface-container-highest"); }
    QColor onSurface() const { return color("on-surface"); }
    QColor onSurfaceVariant() const { return color("on-surface-variant"); }
    QColor primary() const { return color("primary"); }
    QColor onPrimary() const { return color("on-primary"); }
    QColor primaryContainer() const { return color("primary-container"); }
    QColor onPrimaryContainer() const { return color("on-primary-container"); }
    QColor secondary() const { return color("secondary"); }
    QColor onSecondary() const { return color("on-secondary"); }
    QColor secondaryContainer() const { return color("secondary-container"); }
    QColor onSecondaryContainer() const { return color("on-secondary-container"); }
    QColor tertiary() const { return color("tertiary"); }
    QColor onTertiary() const { return color("on-tertiary"); }
    QColor tertiaryContainer() const { return color("tertiary-container"); }
    QColor onTertiaryContainer() const { return color("on-tertiary-container"); }
    QColor error() const { return color("error"); }
    QColor onError() const { return color("on-error"); }
    QColor errorContainer() const { return color("error-container"); }
    QColor onErrorContainer() const { return color("on-error-container"); }
    QColor outline() const { return color("outline"); }
    QColor outlineVariant() const { return color("outline-variant"); }
    QColor inverseSurface() const { return color("inverse-surface"); }
    QColor inverseOnSurface() const { return color("inverse-on-surface"); }
    QColor scrim() const { return color("scrim"); }
    QColor shadow() const { return color("shadow"); }

    bool dark() const { return m_dark; }
    void setDark(bool dark);
    QString themeName() const { return m_themeName; }

    double roundness() const { return m_roundness; }
    void setRoundness(double r);
    double cornerNone() const;
    double cornerXs() const;
    double cornerSm() const;
    double cornerMd() const;
    double cornerLg() const;
    double cornerXl() const;
    double cornerFull() const;

    bool compact() const { return m_compact; }
    void setCompact(bool compact);
    QString density() const { return m_compact ? QStringLiteral("compact") : QStringLiteral("comfortable"); }
    int space1() const { return m_compact ? 3 : 4; }
    int space2() const { return m_compact ? 6 : 8; }
    int space3() const { return m_compact ? 9 : 12; }
    int space4() const { return m_compact ? 12 : 16; }
    int space5() const { return m_compact ? 16 : 20; }
    int space6() const { return m_compact ? 20 : 24; }
    int space7() const { return m_compact ? 24 : 28; }
    int space8() const { return m_compact ? 28 : 32; }

    QString fontFamily() const { return QStringLiteral("Inter"); }
    QString monoFontFamily() const { return QStringLiteral("JetBrains Mono"); }
    int displaySize() const { return m_compact ? 28 : 32; }
    int headlineSize() const { return m_compact ? 22 : 24; }
    int titleLarge() const { return m_compact ? 18 : 20; }
    int titleMedium() const { return m_compact ? 15 : 16; }
    int titleSmall() const { return m_compact ? 13 : 14; }
    int bodyLarge() const { return m_compact ? 14 : 15; }
    int bodyMedium() const { return m_compact ? 12 : 13; }
    int bodySmall() const { return m_compact ? 11 : 12; }
    int labelLarge() const { return m_compact ? 12 : 13; }
    int labelMedium() const { return m_compact ? 11 : 12; }
    int labelSmall() const { return m_compact ? 10 : 11; }

    QString motionLevel() const { return m_motionLevel; }
    void setMotionLevel(const QString& level);

    Q_INVOKABLE QColor withAlpha(const QColor& c, double alpha) const;
    Q_INVOKABLE double radius(const QString& token, double w, double h) const;
    Q_INVOKABLE double nestedRadius(double outer, double padding) const;
    Q_INVOKABLE double shadowOffsetY(int level) const;
    Q_INVOKABLE double shadowBlur(int level) const;
    Q_INVOKABLE double shadowOpacity(int level) const;

    // Live updates from skew-shell-v1
    void applyRemoteTheme(
        const QString& name,
        bool dark,
        double roundness,
        const QString& motion,
        const QHash<QString, QColor>& colors);

    // Lock out remote theme updates during gallery preview mode
    void setRemoteSyncEnabled(bool enabled) { m_remoteSyncEnabled = enabled; }
    bool remoteSyncEnabled() const { return m_remoteSyncEnabled; }

signals:
    void changed();

private:
    QColor color(const char* role) const;
    void loadDefaults(bool dark);

    bool m_dark = true;
    bool m_compact = false;
    bool m_remoteSyncEnabled = true;
    double m_roundness = 1.0;
    QString m_themeName = QStringLiteral("Skew Amber");
    QString m_motionLevel = QStringLiteral("default");
    QHash<QString, QColor> m_colors;
};
