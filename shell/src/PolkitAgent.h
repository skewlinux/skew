#pragma once

#include <PolkitQt1/Agent/Listener>
#include <PolkitQt1/Details>
#include <PolkitQt1/Identity>

#include <QList>
#include <QPointer>
#include <QString>

namespace PolkitQt1 {
namespace Agent {
class Session;
}
}

// polkit authentication agent for skew-shell. polkitd asks it for the user's
// password whenever an admin action needs one (PackageKit, NetworkManager,
// pkexec...). The dialog is drawn by qml/shell/PolkitDialog.qml; the shell
// shows it on an exclusive overlay surface only while `active` is true.
//
// One request is handled at a time; later requests wait in a queue. The
// password goes straight from the QML field to polkit's PAM session and is
// not stored or logged here.
class PolkitAgent : public PolkitQt1::Agent::Listener {
    Q_OBJECT
    Q_PROPERTY(bool active READ active NOTIFY stateChanged)
    Q_PROPERTY(QString message READ message NOTIFY stateChanged)
    Q_PROPERTY(QString actionId READ actionId NOTIFY stateChanged)
    Q_PROPERTY(QString identityName READ identityName NOTIFY stateChanged)
    Q_PROPERTY(QString prompt READ prompt NOTIFY stateChanged)
    Q_PROPERTY(bool echo READ echo NOTIFY stateChanged)
    Q_PROPERTY(QString error READ error NOTIFY stateChanged)
    Q_PROPERTY(QString info READ info NOTIFY stateChanged)
    Q_PROPERTY(bool busy READ busy NOTIFY stateChanged)

public:
    // Number of wrong passwords allowed before the request is refused.
    static constexpr int kMaxAttempts = 3;

    explicit PolkitAgent(QObject* parent = nullptr);
    ~PolkitAgent() override;

    // Registers with polkitd. Returns false (and logs) when there is no
    // logind session for this shell; the shell then runs without an agent.
    bool start();

    bool active() const { return m_active; }
    QString message() const { return m_message; }
    QString actionId() const { return m_actionId; }
    QString identityName() const { return m_identityName; }
    QString prompt() const { return m_prompt; }
    bool echo() const { return m_echo; }
    QString error() const { return m_error; }
    QString info() const { return m_info; }
    bool busy() const { return m_busy; }

    // From the dialog. respond() sends the typed password to polkit once;
    // cancel() dismisses the request as refused.
    Q_INVOKABLE void respond(const QString& response);
    Q_INVOKABLE void cancel();

public slots:
    void initiateAuthentication(const QString& actionId,
                                const QString& message,
                                const QString& iconName,
                                const PolkitQt1::Details& details,
                                const QString& cookie,
                                const PolkitQt1::Identity::List& identities,
                                PolkitQt1::Agent::AsyncResult* result) override;
    bool initiateAuthenticationFinish() override;
    void cancelAuthentication() override;

signals:
    void stateChanged();

private:
    struct Request {
        QString actionId;
        QString message;
        QString cookie;
        PolkitQt1::Identity::List identities;
        PolkitQt1::Agent::AsyncResult* result = nullptr;
    };

    void beginRequest(const Request& request);
    void startSession();
    void attemptFailed();
    void finishRequest(bool authorized);
    void dropSession();
    void advanceQueue();
    bool setIdentity(const PolkitQt1::Identity::List& identities);

    // Request state.
    bool m_active = false;
    bool m_busy = false;
    bool m_echo = false;
    QString m_message;
    QString m_actionId;
    QString m_identityName;
    QString m_prompt;
    QString m_error;
    QString m_info;
    QString m_cookie;
    int m_attempts = 0;

    PolkitQt1::Identity m_identity;
    PolkitQt1::Agent::AsyncResult* m_result = nullptr;
    QPointer<PolkitQt1::Agent::Session> m_session;
    QList<Request> m_queue;
};
