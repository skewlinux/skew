#pragma once

// Talks to greetd over $GREETD_SOCK (greetd-ipc(7)): a 32-bit native-endian
// length, then a JSON object, in both directions.
//
// login(user, password): create_session, then answer each auth_message:
// "secret" with the password (once; a second secret prompt means PAM wants
// something this screen cannot ask, such as a new password), "visible" with
// the user name, "info"/"error" with no response (their text is shown).
// On success, start_session runs the Skew session; greetd starts it once this
// process exits, so `started` is the cue to quit. Any error cancels the
// session so the next attempt starts clean.
//
// Without $GREETD_SOCK (a preview outside greetd) it accepts the password
// "skew" and otherwise fails, so the screen can be tried safely.

#include <QByteArray>
#include <QJsonObject>
#include <QLocalSocket>
#include <QObject>
#include <QString>
#include <QStringList>

class GreetdClient : public QObject {
    Q_OBJECT
    Q_PROPERTY(bool busy READ busy NOTIFY busyChanged)
    Q_PROPERTY(bool preview READ preview CONSTANT)

public:
    explicit GreetdClient(QStringList sessionCommand, QObject* parent = nullptr);

    bool busy() const { return m_busy; }
    bool preview() const { return m_socketPath.isEmpty(); }

    Q_INVOKABLE void login(const QString& user, const QString& password);

    // Framing, public for the unit test.
    static QByteArray frame(const QJsonObject& message);
    // Takes one complete message off the front of `buffer`; false if the
    // buffer does not hold a whole one yet.
    static bool takeMessage(QByteArray& buffer, QJsonObject& message);

signals:
    void busyChanged();
    void failed(const QString& message);
    void info(const QString& message);
    void started();

private:
    enum class Stage { Idle, Creating, Answering, Starting, Cancelling };

    void send(const QJsonObject& message);
    void onReadyRead();
    void handle(const QJsonObject& reply);
    void fail(const QString& message);
    void setBusy(bool busy);

    QString m_socketPath;
    QStringList m_sessionCommand;
    QLocalSocket m_socket;
    QByteArray m_buffer;
    Stage m_stage = Stage::Idle;
    QString m_user;
    QString m_password;
    bool m_passwordSent = false;
    QString m_pendingError;
    bool m_busy = false;
};
