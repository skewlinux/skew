#pragma once

#include <QStringList>

// WinBoat 0.9.2 stores names and usage counts, never launch commands.
QStringList winBoatAppNames(const QString& usagePath);
