#pragma once

#include <QByteArray>
#include <QString>
#include <QVariantList>
#include <QVariantMap>
#include <optional>

// Reads what the `skew` CLI prints (its `--json` forms, D-027). Skew Studio
// decides nothing about projects or trust itself; it shows what skew says.
namespace studio {

// `skew status --json`. Empty result: `error` says why.
std::optional<QVariantMap> parseStatus(const QByteArray& json, QString* error);

// `skew services status --json`: service name -> state.
std::optional<QVariantMap> parseServiceStates(const QByteArray& json, QString* error);

// What to show for a failed command: stderr, then the last lines of stdout
// (pkcon reports its errors there).
QString failureText(int exitCode, const QByteArray& stderrText, const QByteArray& stdoutText);

// A folder name turned into a valid skew project name (the CLI still validates).
QString projectNameFor(const QString& folderName);

}  // namespace studio
