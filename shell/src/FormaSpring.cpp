#include "FormaSpring.h"
#include "FormaTokens.h"
#include "forma_defaults.h"

#include <QElapsedTimer>
#include <QList>
#include <QTimer>
#include <algorithm>
#include <cmath>

using namespace skew::forma_defaults;

namespace {

constexpr double kPi = 3.14159265358979323846;
constexpr double kSettleEpsilon = 0.005;
constexpr int kFrameMs = 16; // ~60 Hz driver, stops completely when idle

FormaTokens* g_tokens = nullptr;

} // namespace

class SpringDriver {
public:
    static SpringDriver& instance() {
        static SpringDriver driver;
        return driver;
    }

    void activate(FormaSpring* spring) {
        if (!m_active.contains(spring)) {
            m_active.append(spring);
        }
        if (!m_timer.isActive()) {
            m_elapsed.restart();
            m_timer.start(kFrameMs);
        }
    }

    void remove(FormaSpring* spring) {
        m_active.removeAll(spring);
        if (m_active.isEmpty() && m_timer.isActive()) {
            m_timer.stop();
        }
    }

private:
    SpringDriver() {
        m_timer.setTimerType(Qt::PreciseTimer);
        QObject::connect(&m_timer, &QTimer::timeout, [this]() { tick(); });
    }

    void tick() {
        qint64 ns = m_elapsed.nsecsElapsed();
        m_elapsed.restart();
        double dt = std::clamp(ns / 1e9, 0.001, 0.05);

        const auto list = m_active;
        for (FormaSpring* s : list) {
            s->step(dt);
        }
        if (m_active.isEmpty()) {
            m_timer.stop();
        }
    }

    QTimer m_timer;
    QElapsedTimer m_elapsed;
    QList<FormaSpring*> m_active;
};

FormaSpring::FormaSpring(QObject* parent) : QObject(parent) {}

FormaSpring::~FormaSpring() {
    SpringDriver::instance().remove(this);
}

void FormaSpring::setGlobalTokens(FormaTokens* tokens) {
    g_tokens = tokens;
}

bool FormaSpring::resolveParams(double& zeta, double& response) const {
    SpringSpec spec = SPRING_SNAPPY;
    if (m_preset == QStringLiteral("expressive")) {
        spec = SPRING_EXPRESSIVE;
    } else if (m_preset == QStringLiteral("gentle")) {
        spec = SPRING_GENTLE;
    }

    const QString level = g_tokens ? g_tokens->motionLevel() : QStringLiteral("default");
    if (level == QStringLiteral("off")) {
        return false;
    }
    if (level == QStringLiteral("reduced")) {
        // Short, critically damped: no overshoot or travel wobble (DESIGN.md §4).
        zeta = 1.0;
        response = std::min(spec.response * 0.5, 0.14);
        return true;
    }
    if (level == QStringLiteral("playful")) {
        zeta = std::max(0.55, spec.dampingRatio * 0.8);
        response = spec.response;
        return true;
    }
    zeta = spec.dampingRatio;
    response = spec.response;
    return true;
}

void FormaSpring::setTarget(double target) {
    if (!m_initialized) {
        m_initialized = true;
        m_target = target;
        snap(target);
        emit targetChanged();
        return;
    }
    if (std::abs(m_target - target) < 1e-9) {
        return;
    }
    m_target = target;
    emit targetChanged();

    double zeta = 0.0;
    double response = 0.0;
    if (!resolveParams(zeta, response)) {
        snap(target);
        return;
    }
    if (m_settled) {
        m_settled = false;
        emit settledChanged();
    }
    // Preserve current position & velocity for interruptible retargeting.
    SpringDriver::instance().activate(this);
}

void FormaSpring::setPreset(const QString& preset) {
    const QString p = preset.toLower();
    if (m_preset == p) {
        return;
    }
    m_preset = p;
    emit presetChanged();
}

void FormaSpring::snap(double value) {
    bool vChanged = std::abs(m_value - value) > 1e-9;
    bool velChanged = std::abs(m_velocity) > 1e-9;
    m_initialized = true;
    m_value = value;
    m_target = value;
    m_velocity = 0.0;
    SpringDriver::instance().remove(this);
    if (vChanged) {
        emit valueChanged();
    }
    if (velChanged) {
        emit velocityChanged();
    }
    if (!m_settled) {
        m_settled = true;
        emit settledChanged();
    }
}

// Analytical solution matching forma/src/motion.rs (underdamped / critical / overdamped).
void FormaSpring::step(double dt) {
    double zeta = 0.0;
    double response = 0.0;
    if (!resolveParams(zeta, response) || response <= 1e-6) {
        snap(m_target);
        return;
    }

    const double omega = (2.0 * kPi) / response;
    const double x0 = m_value - m_target;
    const double v0 = m_velocity;

    double x = 0.0;
    double v = 0.0;

    if (zeta < 1.0 - 1e-6) {
        const double omegaD = omega * std::sqrt(1.0 - zeta * zeta);
        const double e = std::exp(-zeta * omega * dt);
        const double c = x0;
        const double s = (v0 + zeta * omega * x0) / omegaD;
        const double cosT = std::cos(omegaD * dt);
        const double sinT = std::sin(omegaD * dt);
        x = e * (c * cosT + s * sinT);
        v = -zeta * omega * x + e * (-c * omegaD * sinT + s * omegaD * cosT);
    } else if (zeta > 1.0 + 1e-6) {
        const double r = omega * std::sqrt(zeta * zeta - 1.0);
        const double r1 = -zeta * omega + r;
        const double r2 = -zeta * omega - r;
        const double c2 = (v0 - r1 * x0) / (r2 - r1);
        const double c1 = x0 - c2;
        const double e1 = std::exp(r1 * dt);
        const double e2 = std::exp(r2 * dt);
        x = c1 * e1 + c2 * e2;
        v = c1 * r1 * e1 + c2 * r2 * e2;
    } else {
        const double e = std::exp(-omega * dt);
        const double c1 = x0;
        const double c2 = v0 + omega * x0;
        x = e * (c1 + c2 * dt);
        v = e * (c2 - omega * (c1 + c2 * dt));
    }

    if (std::abs(x) < kSettleEpsilon && std::abs(v) < kSettleEpsilon) {
        snap(m_target);
        return;
    }

    m_value = m_target + x;
    m_velocity = v;
    emit valueChanged();
    emit velocityChanged();
}
