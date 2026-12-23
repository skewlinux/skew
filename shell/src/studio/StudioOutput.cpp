#include "StudioOutput.h"

#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QStringList>

namespace studio {
namespace {

constexpr int kSchema = 1;
constexpr int kMaxFailureLines = 12;
constexpr int kMaxProjectName = 40;

std::optional<QJsonObject> parseObject(const QByteArray& json, QString* error) {
    QJsonParseError parse{};
    const auto document = QJsonDocument::fromJson(json, &parse);
    if (parse.error != QJsonParseError::NoError || !document.isObject()) {
        *error = QStringLiteral("Could not read the output of skew: %1").arg(parse.errorString());
        return std::nullopt;
    }
    const auto object = document.object();
    if (object.value(QStringLiteral("schema")).toInt() != kSchema) {
        *error = QStringLiteral("This version of skew is not supported by Skew Studio.");
        return std::nullopt;
    }
    return object;
}

QString lastLines(const QByteArray& text) {
    auto lines = QString::fromUtf8(text).trimmed().split(QLatin1Char('\n'));
    if (lines.size() > kMaxFailureLines) {
        lines = lines.mid(lines.size() - kMaxFailureLines);
    }
    return lines.join(QLatin1Char('\n'));
}

}  // namespace

std::optional<QVariantMap> parseStatus(const QByteArray& json, QString* error) {
    const auto object = parseObject(json, error);
    if (!object) {
        return std::nullopt;
    }
    for (const auto* key : {"name", "root", "sha256", "trust"}) {
        if (!object->value(QLatin1String(key)).isString()) {
            *error = QStringLiteral("skew's status output has no \"%1\".").arg(QLatin1String(key));
            return std::nullopt;
        }
    }
    const auto trust = object->value(QStringLiteral("trust")).toString();
    if (trust != QLatin1String("trusted") && trust != QLatin1String("untrusted")
        && trust != QLatin1String("changed")) {
        *error = QStringLiteral("skew reported an unknown trust state: %1").arg(trust);
        return std::nullopt;
    }
    if (!object->value(QStringLiteral("toolchains")).isArray()
        || !object->value(QStringLiteral("services")).isArray()) {
        *error = QStringLiteral("skew's status output is incomplete.");
        return std::nullopt;
    }
    return object->toVariantMap();
}

std::optional<QVariantMap> parseServiceStates(const QByteArray& json, QString* error) {
    const auto object = parseObject(json, error);
    if (!object) {
        return std::nullopt;
    }
    if (!object->value(QStringLiteral("services")).isArray()) {
        *error = QStringLiteral("skew's service output is incomplete.");
        return std::nullopt;
    }
    QVariantMap states;
    const auto services = object->value(QStringLiteral("services")).toArray();
    for (const auto& value : services) {
        const auto service = value.toObject();
        states.insert(service.value(QStringLiteral("name")).toString(),
                      service.value(QStringLiteral("state")).toString());
    }
    return states;
}

QString failureText(int exitCode, const QByteArray& stderrText, const QByteArray& stdoutText) {
    QStringList parts;
    for (const auto& part : {lastLines(stderrText), lastLines(stdoutText)}) {
        if (!part.isEmpty()) {
            parts << part;
        }
    }
    if (parts.isEmpty()) {
        return QStringLiteral("skew failed (exit code %1).").arg(exitCode);
    }
    return QStringLiteral("%1\n(exit code %2)").arg(parts.join(QLatin1Char('\n'))).arg(exitCode);
}

QString projectNameFor(const QString& folderName) {
    QString name;
    const auto lower = folderName.toLower();
    for (const QChar c : lower) {
        if ((c >= QLatin1Char('a') && c <= QLatin1Char('z')) || (c >= QLatin1Char('0') && c <= QLatin1Char('9'))) {
            name += c;
        } else if (!name.isEmpty() && !name.endsWith(QLatin1Char('-'))) {
            name += QLatin1Char('-');
        }
    }
    name.truncate(kMaxProjectName);
    while (name.endsWith(QLatin1Char('-'))) {
        name.chop(1);
    }
    return name;
}

}  // namespace studio
