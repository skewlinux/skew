#pragma once

// Runs the standard command-line front-ends of system services (nmcli,
// wpctl/pw-dump, bluetoothctl, timedatectl, hostnamectl, localectl,
// powerprofilesctl, upower, xdg-settings) for Skew Control's system pages.
// They are the services' own clients, made for scripts (nmcli -t, pw-dump
// JSON), and talk to the same D-Bus APIs with the same polkit rules as GNOME
// Settings. Programs run without a shell: arguments are passed as a list, so
// user input (an SSID, a password) is never parsed as shell syntax.

#include <QJSValue>
#include <QObject>
#include <QString>
#include <QStringList>
#include <QVariantList>

class SystemTool : public QObject {
    Q_OBJECT
public:
    using QObject::QObject;

    // Runs `program args`, writes `input` to its stdin, and calls
    // callback({code, out, err}) when it exits (code -1: could not start or
    // timed out after `timeoutMs`).
    Q_INVOKABLE void run(const QString& program, const QStringList& args, const QJSValue& callback,
                         const QString& input = QString(), int timeoutMs = 30000);
    Q_INVOKABLE bool has(const QString& program) const;
    // Small text files (/etc/os-release, /proc/meminfo); empty when unreadable.
    Q_INVOKABLE QString readFile(const QString& path) const;
    // Installed applications that open `mime` (desktop files listing it in
    // MimeType=), as [{id, name}], plus x-scheme-handler/http for browsers.
    Q_INVOKABLE QVariantList appsFor(const QString& mime) const;
    Q_INVOKABLE QString userName() const;
    // Sends one command line to the compositor's IPC socket
    // ($XDG_RUNTIME_DIR/skew-$WAYLAND_DISPLAY.sock) and calls back with the
    // parsed JSON reply, or {ok: false, error} if it cannot be reached.
    Q_INVOKABLE void compositor(const QString& command, const QJSValue& callback);
    // nmcli -t output: fields split on unescaped ':' with '\:' and '\\' undone.
    Q_INVOKABLE static QStringList splitTerse(const QString& line);
};
