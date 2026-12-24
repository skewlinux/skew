#include "SystemTool.h"

#include <memory>

#include <QJsonDocument>
#include <QJsonObject>
#include <QLocalSocket>
#include <QTimer>

#include <QDir>
#include <QFile>
#include <QJSEngine>
#include <QPointer>
#include <QProcess>
#include <QSettings>
#include <QStandardPaths>
#include <QTimer>

void SystemTool::run(const QString& program, const QStringList& args, const QJSValue& callback, const QString& input,
                     int timeoutMs)
{
    auto* proc = new QProcess(this);
    // Untranslated, so outputs parse the same in every language.
    QProcessEnvironment env = QProcessEnvironment::systemEnvironment();
    env.insert(QStringLiteral("LC_ALL"), QStringLiteral("C.UTF-8"));
    proc->setProcessEnvironment(env);
    auto done = std::make_shared<bool>(false);
    QJSValue cb = callback;
    auto finish = [this, proc, cb, done](int code, const QString& out, const QString& err) mutable {
        if (*done) {
            return;
        }
        *done = true;
        if (cb.isCallable()) {
            QJSEngine* engine = qjsEngine(this);
            if (engine) {
                QJSValue result = engine->newObject();
                result.setProperty(QStringLiteral("code"), code);
                result.setProperty(QStringLiteral("out"), out);
                result.setProperty(QStringLiteral("err"), err);
                cb.call({result});
            }
        }
        proc->deleteLater();
    };
    connect(proc, &QProcess::finished, this, [proc, finish](int code, QProcess::ExitStatus status) mutable {
        finish(status == QProcess::NormalExit ? code : -1, QString::fromUtf8(proc->readAllStandardOutput()),
               QString::fromUtf8(proc->readAllStandardError()));
    });
    connect(proc, &QProcess::errorOccurred, this, [proc, program, finish](QProcess::ProcessError e) mutable {
        if (e == QProcess::FailedToStart) {
            finish(-1, QString(), program + QStringLiteral(" is not installed"));
        }
    });
    QTimer::singleShot(timeoutMs, proc, [proc, finish]() mutable {
        if (proc->state() != QProcess::NotRunning) {
            proc->kill();
            finish(-1, QString(), QStringLiteral("timed out"));
        }
    });
    proc->start(program, args);
    if (!input.isEmpty()) {
        proc->write(input.toUtf8());
    }
    proc->closeWriteChannel();
}

bool SystemTool::has(const QString& program) const
{
    return !QStandardPaths::findExecutable(program).isEmpty()
        || !QStandardPaths::findExecutable(program, {QStringLiteral("/usr/sbin"), QStringLiteral("/sbin")}).isEmpty();
}

QString SystemTool::readFile(const QString& path) const
{
    QFile f(path);
    if (!f.open(QIODevice::ReadOnly)) {
        return {};
    }
    return QString::fromUtf8(f.read(1 << 20));
}

QVariantList SystemTool::appsFor(const QString& mime) const
{
    QVariantList out;
    QStringList seen;
    const QStringList dirs = QStandardPaths::standardLocations(QStandardPaths::ApplicationsLocation);
    for (const QString& dir : dirs) {
        const QStringList files = QDir(dir).entryList({QStringLiteral("*.desktop")}, QDir::Files);
        for (const QString& file : files) {
            if (seen.contains(file)) {
                continue;
            }
            QSettings ini(dir + QLatin1Char('/') + file, QSettings::IniFormat);
            ini.beginGroup(QStringLiteral("Desktop Entry"));
            const QStringList mimes = ini.value(QStringLiteral("MimeType")).toString().split(QLatin1Char(';'), Qt::SkipEmptyParts);
            if (!mimes.contains(mime) || ini.value(QStringLiteral("NoDisplay")).toString() == QLatin1String("true")) {
                continue;
            }
            seen.append(file);
            out.append(QVariantMap{{QStringLiteral("id"), file},
                                   {QStringLiteral("name"), ini.value(QStringLiteral("Name")).toString()}});
        }
    }
    return out;
}

QString SystemTool::userName() const
{
    return qEnvironmentVariable("USER");
}

QStringList SystemTool::splitTerse(const QString& line)
{
    QStringList fields;
    QString cur;
    for (int i = 0; i < line.size(); ++i) {
        const QChar c = line.at(i);
        if (c == QLatin1Char('\\') && i + 1 < line.size()) {
            cur += line.at(++i);
        } else if (c == QLatin1Char(':')) {
            fields.append(cur);
            cur.clear();
        } else {
            cur += c;
        }
    }
    fields.append(cur);
    return fields;
}

void SystemTool::compositor(const QString& command, const QJSValue& callback) {
    const QString runtime = qEnvironmentVariable("XDG_RUNTIME_DIR");
    const QString display = qEnvironmentVariable("WAYLAND_DISPLAY", QStringLiteral("wayland-0"));
    auto* socket = new QLocalSocket(this);
    auto buffer = std::make_shared<QByteArray>();
    auto done = std::make_shared<bool>(false);
    QJSValue cb = callback;
    auto finish = [this, socket, cb, done](QVariantMap reply) mutable {
        if (*done)
            return;
        *done = true;
        socket->abort();
        socket->deleteLater();
        if (cb.isCallable()) {
            if (QJSEngine* engine = qjsEngine(this))
                cb.call({engine->toScriptValue(reply)});
        }
    };
    auto fail = [finish](const QString& why) mutable {
        finish({{QStringLiteral("ok"), false}, {QStringLiteral("error"), why}});
    };
    connect(socket, &QLocalSocket::connected, socket, [socket, command] {
        socket->write(command.toUtf8() + '\n');
    });
    connect(socket, &QLocalSocket::readyRead, socket, [socket, buffer, finish, fail]() mutable {
        buffer->append(socket->readAll());
        const qsizetype nl = buffer->indexOf('\n');
        if (nl < 0)
            return;
        const QJsonDocument doc = QJsonDocument::fromJson(buffer->left(nl));
        if (!doc.isObject())
            fail(QStringLiteral("unreadable reply from the compositor"));
        else
            finish(doc.object().toVariantMap());
    });
    connect(socket, &QLocalSocket::errorOccurred, socket, [fail](QLocalSocket::LocalSocketError) mutable {
        fail(QStringLiteral("the compositor (skew-compositor) is not reachable"));
    });
    QTimer::singleShot(5000, socket, [fail]() mutable { fail(QStringLiteral("the compositor did not answer")); });
    socket->connectToServer(runtime + QStringLiteral("/skew-") + display + QStringLiteral(".sock"));
}
