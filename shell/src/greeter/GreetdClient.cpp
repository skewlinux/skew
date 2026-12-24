#include "GreetdClient.h"

#include <QJsonArray>
#include <QJsonDocument>
#include <QTimer>
#include <QtEndian>
#include <cstring>

namespace {
// greetd messages are small; anything larger is a broken peer.
constexpr quint32 kMaxMessage = 1 << 20;
} // namespace

GreetdClient::GreetdClient(QStringList sessionCommand, QObject* parent)
    : QObject(parent)
    , m_socketPath(qEnvironmentVariable("GREETD_SOCK"))
    , m_sessionCommand(std::move(sessionCommand))
{
    connect(&m_socket, &QLocalSocket::readyRead, this, &GreetdClient::onReadyRead);
    connect(&m_socket, &QLocalSocket::errorOccurred, this, [this](QLocalSocket::LocalSocketError) {
        if (m_stage != Stage::Idle) {
            fail(tr("Lost the connection to the login service (%1).").arg(m_socket.errorString()));
        }
    });
}

QByteArray GreetdClient::frame(const QJsonObject& message)
{
    const QByteArray json = QJsonDocument(message).toJson(QJsonDocument::Compact);
    const quint32 length = static_cast<quint32>(json.size());
    QByteArray out(sizeof length, Qt::Uninitialized);
    std::memcpy(out.data(), &length, sizeof length); // native byte order
    return out + json;
}

bool GreetdClient::takeMessage(QByteArray& buffer, QJsonObject& message)
{
    quint32 length = 0;
    if (buffer.size() < static_cast<qsizetype>(sizeof length)) {
        return false;
    }
    std::memcpy(&length, buffer.constData(), sizeof length);
    if (length > kMaxMessage) {
        buffer.clear();
        message = QJsonObject{{QStringLiteral("type"), QStringLiteral("error")},
                              {QStringLiteral("description"), QStringLiteral("oversized reply")}};
        return true;
    }
    if (buffer.size() < static_cast<qsizetype>(sizeof length + length)) {
        return false;
    }
    message = QJsonDocument::fromJson(buffer.mid(sizeof length, length)).object();
    buffer.remove(0, sizeof length + length);
    return true;
}

void GreetdClient::setBusy(bool busy)
{
    if (m_busy != busy) {
        m_busy = busy;
        emit busyChanged();
    }
}

void GreetdClient::login(const QString& user, const QString& password)
{
    if (m_busy || user.isEmpty()) {
        return;
    }
    setBusy(true);
    if (preview()) {
        QTimer::singleShot(400, this, [this, password] {
            setBusy(false);
            if (password == QLatin1String("skew")) {
                emit started();
            } else {
                emit failed(tr("Wrong password. (Preview: the password is \"skew\".)"));
            }
        });
        return;
    }
    m_user = user;
    m_password = password;
    m_passwordSent = false;
    m_pendingError.clear();
    m_buffer.clear();
    if (m_socket.state() != QLocalSocket::ConnectedState) {
        m_socket.connectToServer(m_socketPath);
        if (!m_socket.waitForConnected(2000)) {
            fail(tr("Cannot reach the login service: %1").arg(m_socket.errorString()));
            return;
        }
    }
    m_stage = Stage::Creating;
    send({{QStringLiteral("type"), QStringLiteral("create_session")}, {QStringLiteral("username"), user}});
}

void GreetdClient::send(const QJsonObject& message)
{
    m_socket.write(frame(message));
    m_socket.flush();
}

void GreetdClient::onReadyRead()
{
    m_buffer += m_socket.readAll();
    QJsonObject reply;
    while (takeMessage(m_buffer, reply)) {
        handle(reply);
    }
}

void GreetdClient::handle(const QJsonObject& reply)
{
    const QString type = reply.value(QStringLiteral("type")).toString();
    if (m_stage == Stage::Cancelling) {
        // The answer to cancel_session: report what made us cancel.
        m_stage = Stage::Idle;
        m_password.clear();
        setBusy(false);
        emit failed(m_pendingError);
        return;
    }
    if (type == QLatin1String("error")) {
        const bool auth = reply.value(QStringLiteral("error_type")).toString() == QLatin1String("auth_error");
        fail(auth ? tr("Wrong password. Try again.")
                  : reply.value(QStringLiteral("description")).toString());
        return;
    }
    if (type == QLatin1String("auth_message")) {
        m_stage = Stage::Answering;
        const QString kind = reply.value(QStringLiteral("auth_message_type")).toString();
        const QString text = reply.value(QStringLiteral("auth_message")).toString();
        QJsonObject answer{{QStringLiteral("type"), QStringLiteral("post_auth_message_response")}};
        if (kind == QLatin1String("secret")) {
            if (m_passwordSent) {
                // PAM asks for something else (a new password, a token):
                // this screen only knows the password.
                fail(text.isEmpty() ? tr("The system asked for more than a password.") : text);
                return;
            }
            m_passwordSent = true;
            answer.insert(QStringLiteral("response"), m_password);
        } else if (kind == QLatin1String("visible")) {
            answer.insert(QStringLiteral("response"), m_user);
        } else {
            // info / error: shown, answered with no response.
            if (!text.isEmpty()) {
                emit info(text);
            }
        }
        send(answer);
        return;
    }
    if (type == QLatin1String("success")) {
        if (m_stage == Stage::Starting) {
            m_password.clear();
            m_stage = Stage::Idle;
            emit started();
            return;
        }
        m_stage = Stage::Starting;
        send({{QStringLiteral("type"), QStringLiteral("start_session")},
              {QStringLiteral("cmd"), QJsonArray::fromStringList(m_sessionCommand)},
              {QStringLiteral("env"), QJsonArray()}});
        return;
    }
    fail(tr("Unexpected answer from the login service."));
}

void GreetdClient::fail(const QString& message)
{
    m_password.clear();
    if (m_socket.state() == QLocalSocket::ConnectedState && m_stage != Stage::Idle
        && m_stage != Stage::Cancelling) {
        m_pendingError = message;
        m_stage = Stage::Cancelling;
        send({{QStringLiteral("type"), QStringLiteral("cancel_session")}});
        return;
    }
    m_stage = Stage::Idle;
    setBusy(false);
    emit failed(message);
}
