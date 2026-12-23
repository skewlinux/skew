#pragma once

#include <QObject>
#include <QString>

class FormaTokens;

// Interruptible analytical damped harmonic oscillator matching forma/src/motion.rs.
// Does zero timer work when all springs are settled or when motionLevel == "off".
class FormaSpring : public QObject {
    Q_OBJECT
    Q_PROPERTY(double target READ target WRITE setTarget NOTIFY targetChanged)
    Q_PROPERTY(double value READ value NOTIFY valueChanged)
    Q_PROPERTY(double velocity READ velocity NOTIFY velocityChanged)
    Q_PROPERTY(QString preset READ preset WRITE setPreset NOTIFY presetChanged)
    Q_PROPERTY(bool settled READ isSettled NOTIFY settledChanged)

public:
    explicit FormaSpring(QObject* parent = nullptr);
    ~FormaSpring() override;

    static void setGlobalTokens(FormaTokens* tokens);

    double target() const { return m_target; }
    void setTarget(double target);

    double value() const { return m_value; }
    double velocity() const { return m_velocity; }

    QString preset() const { return m_preset; }
    void setPreset(const QString& preset);

    bool isSettled() const { return m_settled; }

    Q_INVOKABLE void snap(double value);

signals:
    void targetChanged();
    void valueChanged();
    void velocityChanged();
    void presetChanged();
    void settledChanged();

private:
    friend class SpringDriver;
    void step(double dt);
    bool resolveParams(double& zeta, double& response) const;

    double m_value = 0.0;
    double m_velocity = 0.0;
    double m_target = 0.0;
    bool m_initialized = false;
    bool m_settled = true;
    QString m_preset = QStringLiteral("snappy");
};
